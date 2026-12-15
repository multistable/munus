// SPDX-License-Identifier: Apache-2.0
//! A call's body, read whole within its bounds: no more bytes than `Bounds::body`, and in no more
//! time than `Bounds::body_time` from its head; and the body of a call refused before it was read,
//! read off before the refusal is answered.
//!
//! A body is read to its end, to twice its bound at most, before anything is answered: one past
//! its bound is known to be over once read ([`Came::Over`]), and the body of a call refused for what
//! its head says is read off and thrown away ([`read_off`]). So the caller has sent what it meant
//! to, and the listener closes a connection with nothing of it left unread, before the caller reads
//! the answer: a connection closed with bytes unread is reset, and a caller that reads a reset in
//! place of a refusal cannot tell whether its call was taken, as nginx's lingering close also holds.
//! A body that declares more than twice its bound is not read: it is over at once, and its caller
//! may then read a reset. One that does not come whole in its time, or whose caller leaves, is cut
//! off: its connection is closed with no answer.

use std::fmt;
use std::future::poll_fn;
use std::pin::pin;

use hyper::body::{Body as _, Incoming};
use hyper::header::CONTENT_LENGTH;
use hyper::http::request::Parts;

use super::bounds::Bounds;

/// A call cut off with no answer: its body did not come whole in its time, or its caller left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut;

impl fmt::Display for Cut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the call's body did not come whole in its time")
    }
}

impl std::error::Error for Cut {}

/// What a body came to: its bytes, where it kept within its bound, or past it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    /// The whole body, within its bound.
    Whole(Vec<u8>),
    /// More than its bound, read off to twice it at most, or declared past twice it.
    Over,
}

/// Returns what the body `body` of the call whose head is `head` came to, read within `bounds`: its
/// bytes, or that it is over its bound, once it is read off.
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within [`Bounds::body_time`], or its caller leaves.
pub async fn whole(head: &Parts, body: Incoming, bounds: &Bounds) -> Result<Came, Cut> {
    within(head, body, bounds, bounds.body).await
}

/// Reads off the body `body` of the call whose head is `head`, refused before it was read, and
/// throws it away, within `bounds`, so that the refusal is answered on a connection with nothing
/// left unread.
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within [`Bounds::body_time`], or its caller leaves.
pub async fn read_off(head: &Parts, body: Incoming, bounds: &Bounds) -> Result<(), Cut> {
    within(head, body, bounds, 0).await.map(|_| ())
}

/// Reads `body` to its end within `bounds`, keeping its first `keep` bytes, and past twice the
/// bound on a body reads no more; a body that declares more than that is not read.
async fn within(head: &Parts, body: Incoming, bounds: &Bounds, keep: usize) -> Result<Came, Cut> {
    let most = bounds.body.saturating_mul(2);
    let declared = (head.headers.get(CONTENT_LENGTH))
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > u64::try_from(most).unwrap_or(u64::MAX)) {
        return Ok(Came::Over);
    }
    tokio::time::timeout(bounds.body_time, read(body, keep, most))
        .await
        .map_err(|_| Cut)?
}

/// Reads `body` to its end, keeping at most `keep` bytes, and past `most` reads no more.
async fn read(body: Incoming, keep: usize, most: usize) -> Result<Came, Cut> {
    let mut body = pin!(body);
    let mut bytes = Vec::new();
    let mut came = 0_usize;
    while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
        let Ok(data) = frame.map_err(|_| Cut)?.into_data() else {
            continue;
        };
        came = came.saturating_add(data.len());
        if came <= keep {
            bytes.extend_from_slice(&data);
        } else if came > most {
            break;
        }
    }
    Ok(if came > keep {
        Came::Over
    } else {
        Came::Whole(bytes)
    })
}
