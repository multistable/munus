// SPDX-License-Identifier: Apache-2.0
//! What the machine's own unit tests share: a clock that stands at 0, and a future polled to its
//! end, as the embedded store's in memory end at once.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::Time;
use store_embedded::Clock;

/// A clock that stands at 0.
pub(crate) struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(0)
    }
}

/// Returns what `future` gives, polled until it is ready, as the embedded store's are at once.
pub(crate) fn ready<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}
