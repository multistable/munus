// SPDX-License-Identifier: Apache-2.0
//! The adapter driven while a read of keys is in flight: a call answered within a second or not,
//! calls asked at once, and the runtime driven until what the test waits on holds, each at most
//! [`LONGEST`], as is a call the fixture asks, so that a read that hangs fails a test and never
//! holds it.

use std::time::Duration;

use identity::{Identified, Identity as _, Unidentified};
use tokio::task::JoinHandle;

use crate::fixture::{Adapter, bearer, unlasting};

/// The longest a test drives the adapter while it waits on what the adapter does.
pub const LONGEST: Duration = Duration::from_secs(2);

/// A call asked of the adapter as a task of its own, and what it answers.
pub type Call = JoinHandle<Result<Identified, Unidentified>>;

impl Adapter {
    /// Returns what it answers `token`, carried as `Bearer`, within a second; none where it has
    /// not answered by then.
    pub fn promptly(&self, token: &str) -> Option<Result<Identified, Unidentified>> {
        let presented = bearer(token);
        let call = self.oidc.identify(&presented);
        let answered = self.runtime.block_on(within(Duration::from_secs(1), call));
        answered.map(|identified| identified.map(unlasting))
    }

    /// Returns each of `tokens` asked at once, as `Bearer`, each a call of its own that runs while
    /// the test drives the runtime.
    pub fn spawned(&self, tokens: &[String]) -> Vec<Call> {
        let call = |token: &String| {
            let (oidc, presented) = (self.oidc.clone(), bearer(token));
            async move { oidc.identify(&presented).await.map(unlasting) }
        };
        tokens
            .iter()
            .map(|token| self.runtime.spawn(call(token)))
            .collect()
    }

    /// Returns what each of `calls` answers, driving the runtime for each at most [`LONGEST`]; none
    /// for a call that has not answered by then.
    pub fn answers(&self, calls: Vec<Call>) -> Vec<Option<Result<Identified, Unidentified>>> {
        let answers = calls
            .into_iter()
            .map(|call| self.runtime.block_on(within(LONGEST, call)));
        answers.map(|joined| joined.map(Result::unwrap)).collect()
    }

    /// Drives the runtime until `done` holds, at most [`LONGEST`]; returns whether it holds.
    pub fn until(&self, done: impl Fn() -> bool) -> bool {
        let driven = async {
            while !done() {
                tokio::task::yield_now().await;
            }
        };
        self.runtime.block_on(within(LONGEST, driven)).is_some()
    }

    /// Drives the runtime until every read of keys the adapter began has ended; returns whether
    /// each has, within [`LONGEST`].
    pub fn settled(&self) -> bool {
        self.until(|| self.runtime.metrics().num_alive_tasks() == 0)
    }
}

/// Returns what `future` gives within `longest`, none where it has not by then; awaited on the
/// runtime, whose clock times it.
pub async fn within<F: Future>(longest: Duration, future: F) -> Option<F::Output> {
    tokio::time::timeout(longest, future).await.ok()
}
