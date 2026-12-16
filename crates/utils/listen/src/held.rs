// SPDX-License-Identifier: Apache-2.0
//! Calls held open: a wait of the HTTP API, a send over A2A held until its task ends or asks, and
//! A2A's streams. They take one share of a listener's connections together ([`share`]), and each a
//! place in it while it is held ([`Held`]); one that finds no place is refused at once, as busy, its
//! caller told to try again after [`PAUSE`] seconds. So calls that hold can never keep a call
//! answered at once from being answered. Once the listener no longer serves, none is held: what it
//! held when its drain began was answered then, and a call held after it would be answered at once,
//! again and again, for as long as the drain lasts; so it is refused, its caller told to try again
//! once the drain is over ([`Unheld`]).

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::accept::Phases;

/// How long a call refused for want of a place is told to pause before it tries again, in
/// seconds, as `Retry-After` gives it: a held call holds its connection for minutes, and one of
/// them ends at least as often as a second.
pub const PAUSE: u64 = 1;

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
/// use munus_listen::{Held, Phases, Unheld};
///
/// let (held, phases) = (Held::new(1), Phases::new());
/// let first = held.take(&phases);
/// assert!(first.is_ok());
/// assert_eq!(held.take(&phases).err(), Some(Unheld::Full));
/// drop(first);
/// assert!(held.take(&phases).is_ok());
/// ```
#[derive(Clone, Debug)]
pub struct Held {
    /// The places the share holds.
    places: usize,
    /// The places not taken.
    free: Arc<Semaphore>,
}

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
        Self {
            places,
            free: Arc::new(Semaphore::new(places)),
        }
    }

    /// Returns a place for one call while it is held, where the listener whose `phases` they are
    /// serves.
    ///
    /// # Errors
    ///
    /// [`Unheld::Draining`], with what is left of its drain, once the listener no longer serves;
    /// and [`Unheld::Full`] where every place is taken.
    pub fn take(&self, phases: &Phases) -> Result<Holding, Unheld> {
        if let Some(left) = phases.left() {
            return Err(Unheld::Draining(left));
        }
        (Arc::clone(&self.free).try_acquire_owned())
            .map(|place| Holding { _place: place })
            .map_err(|_| Unheld::Full)
    }

    /// Returns how many places of the share are taken now, by calls it holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_listen::{Held, Phases};
    ///
    /// let (held, phases) = (Held::new(2), Phases::new());
    /// assert_eq!(held.taken(), 0);
    /// let first = held.take(&phases);
    /// assert_eq!(held.taken(), 1);
    /// drop(first);
    /// assert_eq!(held.taken(), 0);
    /// ```
    #[must_use]
    pub fn taken(&self) -> usize {
        self.places.saturating_sub(self.free.available_permits())
    }
}

/// Why a call that would be held is refused a place, which says when its caller tries again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheld {
    /// Every place is taken.
    Full,
    /// The listener no longer serves, and this much is left of its drain.
    Draining(Duration),
}

impl Unheld {
    /// Returns the whole seconds its caller is told to pause before it tries again, as
    /// `Retry-After` gives them: [`PAUSE`] where every place is taken, and what is left of the
    /// drain, rounded up, and at least that, where the listener drains.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use munus_listen::Unheld;
    ///
    /// assert_eq!(Unheld::Full.pause(), 1);
    /// assert_eq!(Unheld::Draining(Duration::from_millis(4_200)).pause(), 5);
    /// assert_eq!(Unheld::Draining(Duration::ZERO).pause(), 1);
    /// ```
    #[must_use]
    pub fn pause(self) -> u64 {
        match self {
            Self::Full => PAUSE,
            Self::Draining(left) => {
                let whole = left.as_secs();
                let more = u64::from(left.subsec_nanos() > 0);
                whole.saturating_add(more).max(PAUSE)
            }
        }
    }
}
