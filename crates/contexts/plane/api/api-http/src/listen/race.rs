// SPDX-License-Identifier: Apache-2.0
//! A race of a stop and the work it stops: which came first, and what it gave. A listener's run
//! races its stop against each accept, and its user may race a held call against the close.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;

/// What came first of a stop and the work it stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raced<S, T> {
    /// The stop, and what it gave.
    Stopped(S),
    /// The work, and what it gave.
    Done(T),
}

/// Returns what `work` gives, or what `stop` gives where it is ready first.
pub async fn raced<S, T>(
    mut stop: Pin<&mut impl Future<Output = S>>,
    work: impl Future<Output = T>,
) -> Raced<S, T> {
    let mut work = pin!(work);
    poll_fn(|context| {
        if let Poll::Ready(stopped) = stop.as_mut().poll(context) {
            return Poll::Ready(Raced::Stopped(stopped));
        }
        work.as_mut().poll(context).map(Raced::Done)
    })
    .await
}
