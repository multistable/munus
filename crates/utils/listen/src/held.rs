// SPDX-License-Identifier: Apache-2.0
//! Calls held open: a wait of the HTTP API, a send over A2A held until its task ends or asks, and,
//! to come, A2A's streams. They take one share of a listener's connections together ([`share`]),
//! and each a place in it while it is held ([`Held`]); one that finds no place is refused at once,
//! as busy, its caller told to try again after [`PAUSE`] seconds. So calls that hold can never keep
//! a call answered at once from being answered.

use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How long a call refused for want of a place is told to pause before it tries again, in
/// seconds, as `Retry-After` gives it: a held call holds its connection for minutes, and one of
/// them ends at least as often as a second.
pub const PAUSE: &str = "1";

/// Returns the share of `connections` that calls held open may take together: three quarters, so
/// that a quarter stay for the calls answered at once. A connection is taken before its call is
/// read, so the share is one of the connections, not a bound of its own beside them.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_listen::share(128), 96);
/// assert_eq!(munus_listen::share(64), 48);
/// ```
#[must_use]
pub const fn share(connections: usize) -> usize {
    connections - connections / 4
}

/// The places of a share of held calls, one taken by each call while it is held.
///
/// # Examples
///
/// ```
/// let held = munus_listen::Held::new(1);
/// let first = held.take();
/// assert!(first.is_some());
/// assert!(held.take().is_none());
/// drop(first);
/// assert!(held.take().is_some());
/// ```
#[derive(Clone, Debug)]
pub struct Held(Arc<Semaphore>);

/// A place taken in a share of held calls, given back when it is dropped. It is owned, so that a
/// call whose answer goes on after its handler returns, as a stream's does, carries it with that
/// answer for as long as it runs.
#[derive(Debug)]
pub struct Holding {
    /// The place, given back when it drops.
    _place: OwnedSemaphorePermit,
}

impl Held {
    /// Returns the places of a share of `places` held calls.
    #[must_use]
    pub fn new(places: usize) -> Self {
        Self(Arc::new(Semaphore::new(places)))
    }

    /// Returns a place for one call while it is held; none where every place is taken.
    #[must_use]
    pub fn take(&self) -> Option<Holding> {
        (Arc::clone(&self.0).try_acquire_owned().ok()).map(|place| Holding { _place: place })
    }
}
