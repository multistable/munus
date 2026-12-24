// SPDX-License-Identifier: Apache-2.0
//! What the server answers, and the headers every answer carries: `munus-mode`, the mode it runs
//! in; then a call's shape as JSON with 200, health with an empty 200, the operator's metrics as
//! the text collectors read with 200, or a refusal as a problem,
//! RFC 9457's form, whose status is its line's. A refused call that lacked the token, or whose
//! token the identity seam did not take, is answered with `www-authenticate: Bearer`; one of a method its route
//! does not take names the method it takes in `Allow`; and a wait refused `busy` is told a pause in
//! `Retry-After`: a second where the waits' share is full, and what is left of the drain where the
//! server drains.

use hyper::header::{ALLOW, CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER, WWW_AUTHENTICATE};
use hyper::{Response, StatusCode};
use wire::Problem;

use crate::refused::Refused;

/// The header that states the mode a server runs in, on every answer.
pub(crate) const MODE: &str = "munus-mode";

/// The media type of a call's shape.
const JSON: &str = "application/json";

/// The mode a server runs in, which every answer states in its `munus-mode` header.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_api_http::Mode::Development.word(), "development");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Development: the server serves the loopback address alone, and a call names it by one of
    /// the loopback's names.
    Development,
    /// Production: the server serves the address its host gives it, and a call names any host.
    Production,
}

impl Mode {
    /// Returns the mode's word, as `munus-mode` writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }
}

/// Returns the answer of 200 that carries `shape`, a call's shape written as JSON.
pub(crate) fn shaped(mode: Mode, shape: String) -> Response<String> {
    let mut answer = stated(mode, StatusCode::OK, shape);
    answer
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON));
    answer
}

/// Returns the answer of 200 that carries `page`, the operator's metrics in the text form
/// collectors read.
pub(crate) fn page(mode: Mode, page: String) -> Response<String> {
    let mut answer = stated(mode, StatusCode::OK, page);
    answer.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(crate::metrics::MEDIA_TYPE),
    );
    answer
}

/// Returns the answer of 200 to a call on health, which carries nothing but its mode.
pub(crate) fn healthy(mode: Mode) -> Response<String> {
    stated(mode, StatusCode::OK, String::new())
}

/// Returns the answer that refuses a call for `refused`: its status, and the problem that carries
/// its refusal at that same status; a status line alone, were the problem unwritable.
pub(crate) fn refused(mode: Mode, refused: Refused) -> Response<String> {
    let status = refused.status();
    let allowed = match &refused {
        Refused::WrongMethod { allowed, .. } => Some(*allowed),
        Refused::ForeignHost
        | Refused::Unauthenticated
        | Refused::Token(_)
        | Refused::Keys(_)
        | Refused::UnknownRoute(_)
        | Refused::TooLarge(_)
        | Refused::Malformed(_)
        | Refused::UnknownSpace(_)
        | Refused::NotBuilt(_)
        | Refused::Unavailable
        | Refused::Busy(_)
        | Refused::Fault
        | Refused::Plane { .. } => None,
    };
    let unauthenticated = refused.status() == StatusCode::UNAUTHORIZED;
    let paused = if let Refused::Busy(unheld) = &refused {
        Some(unheld.pause())
    } else {
        None
    };
    let (refusal, rule) = refused.refusal();
    let written = Problem::new(refusal, status.as_u16(), rule)
        .ok()
        .and_then(|problem| serde_json::to_string(&problem).ok());
    let Some(problem) = written else {
        return stated(mode, StatusCode::INTERNAL_SERVER_ERROR, String::new());
    };
    let mut answer = stated(mode, status, problem);
    let headers = answer.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(Problem::MEDIA_TYPE));
    if let Some(allowed) = allowed {
        headers.insert(ALLOW, HeaderValue::from_static(allowed));
    }
    if unauthenticated {
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    if let Some(seconds) = paused {
        headers.insert(RETRY_AFTER, HeaderValue::from(seconds));
    }
    answer
}

/// Returns the answer of `status` that carries `body`, stating `mode`.
fn stated(mode: Mode, status: StatusCode, body: String) -> Response<String> {
    let mut answer = Response::new(body);
    *answer.status_mut() = status;
    answer.headers_mut().insert(
        HeaderName::from_static(MODE),
        HeaderValue::from_static(mode.word()),
    );
    answer
}
