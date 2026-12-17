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

use std::io::ErrorKind;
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

/// Returns the status, the pause its `Retry-After` asks for before the next attempt, in whole seconds, where it asks one, and the whole body of the answer to `request`, sent to `server` on a connection of its own, made to each address its host resolves to until one is.
///
/// # Errors
///
/// [`Transport::Refused`] when the server's address refused the connection,
/// [`Transport::Unreached`] when no connection is made for another cause, and
/// [`Transport::Dropped`] when it closes before the whole answer came.
pub(crate) async fn exchange(
    server: &Server,
    request: Request<String>,
) -> Result<(StatusCode, Option<Duration>, Vec<u8>), Class> {
    let dropped = |_| Class::Transport(Transport::Dropped);
    let stream = TcpStream::connect(server.authority())
        .await
        .map_err(|error| {
            if error.kind() == ErrorKind::ConnectionRefused {
                Class::Transport(Transport::Refused)
            } else {
                Class::Transport(Transport::Unreached)
            }
        })?;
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
