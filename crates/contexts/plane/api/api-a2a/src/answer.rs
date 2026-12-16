// SPDX-License-Identifier: Apache-2.0
//! The HTTP answers of the edge, each a status, a media type and a body written once.

use hyper::header::{ALLOW, CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER, WWW_AUTHENTICATE};
use hyper::{Response, StatusCode};
use serde_json::json;

use crate::refused::{Kind, Refused};

/// The media type of a card, and of JSON-RPC (A2A 1.0, §9.1).
pub(crate) const JSON: &str = "application/json";

/// The media type of HTTP+JSON (A2A 1.0, §11.1).
pub(crate) const A2A_JSON: &str = "application/a2a+json";

/// Returns the answer of `status` that carries `body`, of the media type `of`.
pub(crate) fn written(status: StatusCode, of: &'static str, body: String) -> Response<String> {
    let mut answer = Response::new(body);
    *answer.status_mut() = status;
    with(&mut answer, CONTENT_TYPE, of);
    answer
}

/// Sets the header `name` of `answer` to `value`; leaves it out where `value` is none a header
/// holds.
pub(crate) fn with(answer: &mut Response<String>, name: HeaderName, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        answer.headers_mut().insert(name, value);
    }
}

/// Returns the answer that refuses a call for `refused` in the form of HTTP+JSON (A2A 1.0, §11.6),
/// which is also how either binding refuses a call before it reads it: its status, and the same
/// status in its body.
pub(crate) fn refused(refused: &Refused) -> Response<String> {
    let error = refused.error();
    let (_, http, status, _) = error.kind.written();
    let body = json!({ "error": {
        "code": http.as_u16(),
        "status": status,
        "message": error.message,
        "details": error.details
    }});
    let mut answer = written(http, A2A_JSON, body.to_string());
    if error.kind == Kind::Unauthenticated {
        with(&mut answer, WWW_AUTHENTICATE, "Bearer");
    }
    if let Refused::WrongMethod(taken) = refused {
        with(&mut answer, ALLOW, taken);
    }
    paused(&mut answer, refused);
    answer
}

/// Tells the caller of `answer`, where it refuses a held call for want of a place among the held
/// (`Refused::Munus` of `busy`), to try again after `listen::PAUSE` seconds, by `Retry-After`.
pub(crate) fn paused(answer: &mut Response<String>, refused: &Refused) {
    if let Refused::Munus(wire::Reason::Busy, _) = refused {
        with(answer, RETRY_AFTER, listen::PAUSE);
    }
}
