// SPDX-License-Identifier: Apache-2.0
//! The HTTP answers of the edge, each a status, a media type and a body: one written once, or a
//! stream's, sent a frame at a time as each comes ([`Body`]).

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use hyper::body::{Bytes, Frame, SizeHint};
use hyper::header::{
    ALLOW, CACHE_CONTROL, CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER, WWW_AUTHENTICATE,
};
use hyper::{Response, StatusCode};
use serde_json::json;

use crate::refused::{Kind, Refused};

/// The media type of a card, and of JSON-RPC (A2A 1.0, §9.1).
pub(crate) const JSON: &str = "application/json";

/// The media type of HTTP+JSON (A2A 1.0, §11.1).
pub(crate) const A2A_JSON: &str = "application/a2a+json";

/// The media type of a stream of events, on either binding (A2A 1.0, §9.4.2, §11.7).
pub(crate) const EVENTS: &str = "text/event-stream";

/// The body of an answer: a text written once, or the frames of a stream, each sent as it comes.
/// A stream's frames are made as the connection asks for them, so that a caller that leaves drops
/// the stream, and all it holds, with its connection.
pub(crate) enum Body {
    /// A text, until it is sent.
    Whole(Option<Bytes>),
    /// A stream's frames, until it ends.
    Streamed(Option<Frames>),
}

/// The frames of a stream: what gives the next, with the frames after it; none once it ends.
pub(crate) struct Frames(Pin<Box<dyn Future<Output = Next> + Send>>);

/// The next frame of a stream, with the frames after it; none once it ends.
type Next = Option<(String, Frames)>;

impl Frames {
    /// Returns the frames `next` gives, one at a time.
    pub(crate) fn new(next: impl Future<Output = Next> + Send + 'static) -> Self {
        Self(Box::pin(next))
    }
}

impl From<String> for Body {
    fn from(text: String) -> Self {
        Self::Whole(Some(Bytes::from(text)))
    }
}

impl hyper::body::Body for Body {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.get_mut() {
            Self::Whole(whole) => Poll::Ready(whole.take().map(|bytes| Ok(Frame::data(bytes)))),
            Self::Streamed(streamed) => {
                let Some(Frames(next)) = streamed.as_mut() else {
                    return Poll::Ready(None);
                };
                match next.as_mut().poll(context) {
                    Poll::Pending => Poll::Pending,
                    Poll::Ready(None) => {
                        *streamed = None;
                        Poll::Ready(None)
                    }
                    Poll::Ready(Some((frame, rest))) => {
                        *streamed = Some(rest);
                        Poll::Ready(Some(Ok(Frame::data(Bytes::from(frame)))))
                    }
                }
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self, Self::Whole(None) | Self::Streamed(None))
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Whole(whole) => {
                let length = whole.as_ref().map_or(0, Bytes::len);
                SizeHint::with_exact(u64::try_from(length).unwrap_or(u64::MAX))
            }
            Self::Streamed(_) => SizeHint::default(),
        }
    }
}

/// Returns the answer that opens a stream of `frames`.
pub(crate) fn streamed(frames: Frames) -> Response<Body> {
    let mut answer = Response::new(Body::Streamed(Some(frames)));
    for (name, value) in [(CONTENT_TYPE, EVENTS), (CACHE_CONTROL, "no-cache")] {
        if let Ok(value) = HeaderValue::from_str(value) {
            answer.headers_mut().insert(name, value);
        }
    }
    answer
}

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

/// Tells the caller of `answer`, where it refuses a call to be held a place among the held
/// ([`Refused::Unheld`]), when to try again, by `Retry-After`: after a second where the share is
/// full, and once the drain is over where the server drains.
pub(crate) fn paused(answer: &mut Response<String>, refused: &Refused) {
    if let Refused::Unheld(unheld) = refused {
        with(answer, RETRY_AFTER, &unheld.pause().to_string());
    }
}
