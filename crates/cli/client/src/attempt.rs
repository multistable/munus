// SPDX-License-Identifier: Apache-2.0
//! One attempt of a call: its request, the exchange on a connection of its own, and the answer read into the call's shape or into one class of failure.
//!
//! A status of 200 carries the call's shape; 401 says the token was not
//! taken, and nothing more; any other status from 400 to 599 carries a
//! problem, RFC 9457's form of a refusal. Anything else is not the call's
//! shape. The status of the answer's own line decides which shape is read, so
//! that a problem is never read as an answer, nor an answer as a refusal; and
//! a problem that says another status than the line it came under is not the
//! shape, since one of the two is wrong and neither says which.

use std::io::{self, ErrorKind};
use std::time::Duration;

use hyper::body::{Body as _, Incoming};
use hyper::header::{
    ACCEPT, AUTHORIZATION, CONTENT_TYPE, HOST, HeaderName, HeaderValue, RETRY_AFTER,
};
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use serde::de::DeserializeOwned;
use tokio::net::TcpStream;
use wire::Problem;

use crate::failure::{Class, Transport};
use crate::server::Server;

/// The header that states the principal a call is made by, which the server believes in development alone.
pub(crate) const PRINCIPAL: &str = "munus-principal";

/// What a call answers in, as its `accept` header states: its shape, or a problem.
const ACCEPTED: &str = "application/json, application/problem+json";

/// What a call sends: one of the wire's shapes, as JSON.
const SENT: &str = "application/json";

/// What every attempt of a client's calls states in its headers.
#[derive(Clone, Debug)]
pub(crate) struct Stated {
    /// The server, whose host and port the `host` header names.
    pub(crate) server: Server,
    /// `Bearer` and the token, marked sensitive so that no log shows it.
    pub(crate) authorization: HeaderValue,
    /// The principal the calls are made by, where the client states one: none where its token
    /// names it.
    pub(crate) principal: Option<HeaderValue>,
}

impl Stated {
    /// Returns the request of a call to `path`, carrying `body`.
    ///
    /// # Errors
    ///
    /// [`Transport::Unsent`] when the path or the server's host is no part of a request.
    pub(crate) fn request(&self, path: &str, body: String) -> Result<Request<String>, Class> {
        let host = HeaderValue::try_from(self.server.authority()).map_err(unsent)?;
        let mut request = Request::new(body);
        *request.method_mut() = Method::POST;
        *request.uri_mut() = path.parse().map_err(unsent)?;
        let headers = request.headers_mut();
        headers.insert(HOST, host);
        headers.insert(AUTHORIZATION, self.authorization.clone());
        if let Some(principal) = &self.principal {
            headers.insert(HeaderName::from_static(PRINCIPAL), principal.clone());
        }
        headers.insert(CONTENT_TYPE, HeaderValue::from_static(SENT));
        headers.insert(ACCEPT, HeaderValue::from_static(ACCEPTED));
        Ok(request)
    }
}

/// Returns the failure of a call whose request could not be made.
fn unsent<E>(_: E) -> Class {
    Class::Transport(Transport::Unsent)
}

/// What the system's resolver says, as std's error of a lookup carries it, of a name that has no
/// address: `EAI_NONAME` and `EAI_NODATA` in the words of macOS and the BSDs, of glibc and of musl,
/// in lower case. No error of a lookup carries its code, so its words tell it; a name server's
/// "try again", `EAI_AGAIN`, is none of them, and a lookup that fails in words not here is tried
/// again, as every lookup was.
const NO_ADDRESS: [&str; 5] = [
    "nodename nor servname provided, or not known",
    "no address associated with nodename",
    "name or service not known",
    "no address associated with hostname",
    "name does not resolve",
];

/// Returns the status, the pause its `Retry-After` asks for before the next attempt, in whole seconds, where it asks one, and the whole body of the answer to `request`, sent to `server` on a connection of its own, made to each address its host resolves to until one is, within `connect`; the answer is awaited for `answer` once the connection is made.
///
/// # Errors
///
/// [`Transport::Unconnected`] when no connection is made within `connect`, and the class
/// [`unconnected`] gives when an attempt to connect fails; [`Transport::Late`] when the whole
/// answer does not come within `answer`, and [`Transport::Dropped`] when the connection closes
/// before it came.
pub(crate) async fn exchange(
    server: &Server,
    request: Request<String>,
    (connect, answer): (Duration, Duration),
) -> Result<(StatusCode, Option<Duration>, Vec<u8>), Class> {
    let stream = tokio::time::timeout(connect, TcpStream::connect(server.authority()))
        .await
        .map_err(|_| Class::Transport(Transport::Unconnected))?
        .map_err(|error| Class::Transport(unconnected(&error)))?;
    let answered = async {
        let dropped = |_| Class::Transport(Transport::Dropped);
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(dropped)?;
        // The connection moves the bytes while the answer is awaited; it ends with
        // the call's runtime, so it is never awaited itself.
        drop(tokio::spawn(connection));
        let answer = sender.send_request(request).await.map_err(dropped)?;
        let status = answer.status();
        let asked = (answer.headers().get(RETRY_AFTER))
            .and_then(|value| value.to_str().ok())
            .and_then(|seconds| seconds.parse().ok())
            .map(Duration::from_secs);
        let body = whole(answer.into_body()).await.map_err(dropped)?;
        Ok((status, asked, body))
    };
    (tokio::time::timeout(answer, answered).await).map_err(|_| Class::Transport(Transport::Late))?
}

/// Returns how an attempt to connect that failed with `error` failed: [`Transport::Refused`] where
/// the address refused it; [`Transport::Nowhere`] where no route leads to the host, or its name
/// has no address; and [`Transport::Unreached`] for any other cause, a name server's "try again"
/// among them.
pub(crate) fn unconnected(error: &io::Error) -> Transport {
    let kind = error.kind();
    let said = error.to_string().to_lowercase();
    if kind == ErrorKind::ConnectionRefused {
        Transport::Refused
    } else if matches!(
        kind,
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable
    ) || NO_ADDRESS.iter().any(|words| said.contains(words))
    {
        Transport::Nowhere
    } else {
        Transport::Unreached
    }
}

/// Returns every byte of `body`, its trailers left out.
async fn whole(body: Incoming) -> Result<Vec<u8>, hyper::Error> {
    let mut body = std::pin::pin!(body);
    let mut bytes = Vec::new();
    while let Some(frame) = std::future::poll_fn(|context| body.as_mut().poll_frame(context)).await
    {
        if let Ok(data) = frame?.into_data() {
            bytes.extend_from_slice(&data);
        }
    }
    Ok(bytes)
}

/// Returns the answer of status `status` and body `body`, read into the call's shape `T`.
///
/// # Errors
///
/// [`Class::Unauthenticated`] for 401; [`Class::Refused`] for a problem of a
/// status from 400 to 599, which says that status too;
/// [`Class::NotTheShape`] for any other answer.
pub(crate) fn answered<T: DeserializeOwned>(status: StatusCode, body: &[u8]) -> Result<T, Class> {
    let not_the_shape = |said: String| Class::NotTheShape {
        status: status.as_u16(),
        said,
    };
    if status == StatusCode::OK {
        serde_json::from_slice(body).map_err(|said| not_the_shape(said.to_string()))
    } else if status == StatusCode::UNAUTHORIZED {
        Err(Class::Unauthenticated)
    } else if status.is_client_error() || status.is_server_error() {
        match serde_json::from_slice::<Problem>(body) {
            Ok(problem) if problem.status() == status.as_u16() => {
                Err(Class::Refused(Box::new(problem)))
            }
            Ok(problem) => Err(not_the_shape(format!(
                "its problem says the status {}",
                problem.status()
            ))),
            Err(said) => Err(not_the_shape(format!("a problem was expected: {said}"))),
        }
    } else {
        Err(not_the_shape(
            "the API answers 200, or a problem from 400 to 599".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};

    use super::unconnected;
    use crate::failure::Transport;

    /// An attempt to connect that failed says why: refused, nowhere to reach, or unreached for now.
    ///
    /// Scenario: the errors the system gives an attempt to connect: a refusal; no route to the
    /// host, and none to its network; a lookup of a name that has no address, in the words of
    /// macOS, glibc and musl; a name server's "try again", in those of glibc and musl; and a time
    /// out.
    ///
    /// Expected behavior:
    /// - the refusal is `Refused`;
    /// - no route, and a name with no address, in each system's words, are `Nowhere`;
    /// - "try again" and the time out are `Unreached`, which is tried again.
    #[test]
    fn an_attempt_to_connect_that_failed_says_why() {
        let lookup =
            |said: &str| Error::other(format!("failed to lookup address information: {said}"));
        let cases = [
            (
                Error::from(ErrorKind::ConnectionRefused),
                Transport::Refused,
            ),
            (Error::from(ErrorKind::HostUnreachable), Transport::Nowhere),
            (
                Error::from(ErrorKind::NetworkUnreachable),
                Transport::Nowhere,
            ),
            (
                lookup("nodename nor servname provided, or not known"),
                Transport::Nowhere,
            ),
            (lookup("Name or service not known"), Transport::Nowhere),
            (lookup("Name does not resolve"), Transport::Nowhere),
            (
                lookup("Temporary failure in name resolution"),
                Transport::Unreached,
            ),
            (lookup("Try again"), Transport::Unreached),
            (Error::from(ErrorKind::TimedOut), Transport::Unreached),
        ];

        for (error, transport) in cases {
            assert_eq!(unconnected(&error), transport, "{error}");
        }
    }
}
