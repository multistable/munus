// SPDX-License-Identifier: Apache-2.0
//! One call on a connection made to the address checked: the URL read into what the call needs of
//! it, the request, a `POST` of a body or a `GET`, sent with the URL's host in `Host`, and the
//! answer read whole within the cap on its body, over the connection as it is or over TLS.

use hyper::body::{Body as _, Incoming};
use hyper::header::{CONNECTION, CONTENT_LENGTH, HOST};
use hyper::{Method, Request, Uri};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::task::JoinHandle;

use crate::{Answer, Unanswered};

/// The schemes a URL may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scheme {
    /// `http`, called as it is.
    Http,
    /// `https`, called over TLS, where the egress was secured.
    Https,
}

/// What a call needs of its URL: its scheme, the host it resolves, the port it connects to, the
/// authority it names in `Host`, and the path it asks.
pub(crate) struct Target {
    /// The scheme.
    pub(crate) scheme: Scheme,
    /// The host, an IPv6 address without its brackets.
    pub(crate) host: String,
    /// The port: the URL's, else 80 for `http` and 443 for `https`.
    pub(crate) port: u16,
    /// The URL's authority, as `Host` gives it.
    pub(crate) authority: String,
    /// The path and the query, `/` where the URL names none.
    pub(crate) path: String,
}

impl Target {
    /// Returns what a call to `url` needs of it.
    ///
    /// # Errors
    ///
    /// [`Unanswered::Address`] where it is no URL, names no host, or names a user or a password;
    /// [`Unanswered::Scheme`] where its scheme is neither `http` nor `https`.
    pub(crate) fn read(url: &str) -> Result<Self, Unanswered> {
        let address = |why: &str| Unanswered::Address(why.to_owned());
        let uri: Uri = url.parse().map_err(|_| address("no URL"))?;
        let scheme = match uri.scheme_str() {
            Some("http") => Scheme::Http,
            Some("https") => Scheme::Https,
            Some(other) => return Err(Unanswered::Scheme(other.to_owned())),
            None => return Err(address("no scheme")),
        };
        let authority = uri.authority().ok_or_else(|| address("no host"))?;
        if authority.as_str().contains('@') {
            return Err(address("a user or a password"));
        }
        let host = authority.host();
        let host = (host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']')))
        .unwrap_or(host);
        if host.is_empty() {
            return Err(address("no host"));
        }
        let known = match scheme {
            Scheme::Http => 80,
            Scheme::Https => 443,
        };
        Ok(Self {
            scheme,
            host: host.to_owned(),
            port: authority.port_u16().unwrap_or(known),
            authority: authority.as_str().to_owned(),
            path: (uri.path_and_query()).map_or_else(|| "/".to_owned(), ToString::to_string),
        })
    }
}

/// The task that moves a connection's bytes, ended when the call is: a call that runs out of time
/// leaves no connection behind.
struct Driving(JoinHandle<Result<(), hyper::Error>>);

impl Drop for Driving {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Sends `method` to `target` with `headers` and `body` on `stream`, and returns the answer, its
/// body read whole up to `largest` bytes.
///
/// # Errors
///
/// [`Unanswered::Header`] for a header HTTP does not carry; [`Unanswered::TooLarge`] for a body
/// past `largest`; [`Unanswered::Broken`] where the connection breaks or the answer is no HTTP.
pub(crate) async fn exchange<S>(
    stream: S,
    target: &Target,
    (method, headers, body): (Method, &[(&str, &str)], String),
    largest: usize,
) -> Result<Answer, Unanswered>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|_| Unanswered::Broken)?;
    let _driving = Driving(tokio::spawn(connection));
    let mut request = Request::builder()
        .method(method)
        .uri(target.path.as_str())
        .header(HOST, target.authority.as_str())
        .header(CONNECTION, "close");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(body).map_err(|_| {
        let names: Vec<&str> = headers.iter().map(|(name, _)| *name).collect();
        Unanswered::Header(names.join(", "))
    })?;
    let answer = (sender.send_request(request).await).map_err(|_| Unanswered::Broken)?;
    let status = answer.status().as_u16();
    let declared = (answer.headers().get(CONTENT_LENGTH))
        .and_then(|length| length.to_str().ok())
        .and_then(|length| length.parse::<usize>().ok());
    if declared.is_some_and(|length| length > largest) {
        return Err(Unanswered::TooLarge);
    }
    let body = capped(answer.into_body(), largest).await?;
    Ok(Answer { status, body })
}

/// Returns every byte of `body` up to `largest`, its trailers left out.
///
/// # Errors
///
/// [`Unanswered::TooLarge`] past `largest`; [`Unanswered::Broken`] where it breaks.
async fn capped(body: Incoming, largest: usize) -> Result<Vec<u8>, Unanswered> {
    let mut body = std::pin::pin!(body);
    let mut read = Vec::new();
    loop {
        let next = std::future::poll_fn(|context| body.as_mut().poll_frame(context)).await;
        let Some(frame) = next else {
            return Ok(read);
        };
        match frame.map_err(|_| Unanswered::Broken)?.into_data() {
            Ok(data) if read.len().saturating_add(data.len()) > largest => {
                return Err(Unanswered::TooLarge);
            }
            Ok(data) => read.extend_from_slice(&data),
            Err(_trailers) => {}
        }
    }
}
