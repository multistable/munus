// SPDX-License-Identifier: Apache-2.0
//! A space's one follower in this process: the waits it holds, each on the facts whose entries
//! wake it, or on a seat, and until its deadline, and the last entry it read through, in memory
//! alone. A wait is
//! held while its [`Listening`] stands, and let go when it is dropped, so that a call its caller
//! gave up leaves nothing behind.
//!
//! While the follower waits for a nudge or a time, it keeps that time; a wait held meanwhile whose
//! deadline comes before it wakes the follower ([`Follower::sooner`]), which then waits for that
//! deadline instead, so that no wait is answered a whole interval past its deadline.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Bookmark, Id, Time};
use kernel::shape::seats::Seat;

/// The waits a space's follower holds, and where it has read through.
#[derive(Debug, Default)]
pub(crate) struct Follower {
    /// What it holds, behind one lock.
    state: Mutex<Following>,
}

/// What a follower holds.
#[derive(Debug, Default)]
struct Following {
    /// The last entry read through; none before its first read, and after a failure.
    through: Option<Bookmark>,
    /// Each wait held, by its number.
    listeners: BTreeMap<u64, Listener>,
    /// The number the next wait is held under.
    next: u64,
    /// The time the follower waits for, while it waits; none while it reads.
    waiting: Option<Time>,
    /// Whether a wait was held, while the follower waits, whose deadline comes before that time.
    sooner: bool,
    /// What wakes the follower, where it waits.
    waker: Option<Waker>,
}

/// What wakes a wait the follower holds, beside its deadline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum On {
    /// An entry that names one of these facts.
    Facts(Vec<Id>),
    /// An entry after which a task it names waits within this seat's region to be handed
    /// ([`Follower::seated`]), or one that names one of these facts: the holds its waiter reads
    /// the seat by, whose end ends its sight of the seat. No other entry wakes it, so that a wait
    /// on a seat costs nothing for what is done at another.
    Seat(Seat, Vec<Id>),
}

impl On {
    /// Returns whether an entry that names the facts `named` wakes it.
    fn names(&self, named: &[&Id]) -> bool {
        let (Self::Facts(on) | Self::Seat(_, on)) = self;
        on.iter().any(|id| named.contains(&id))
    }
}

/// One wait held.
#[derive(Debug)]
struct Listener {
    /// What wakes it.
    on: On,
    /// Its deadline, by the store's time.
    deadline: Time,
    /// Whether it was woken since it last looked.
    woken: bool,
    /// What wakes the call that holds it.
    waker: Option<Waker>,
}

impl Follower {
    /// Returns a follower that holds no wait and has read nothing.
    pub(crate) const fn new() -> Self {
        Self {
            state: Mutex::new(Following {
                through: None,
                listeners: BTreeMap::new(),
                next: 0,
                waiting: None,
                sooner: false,
                waker: None,
            }),
        }
    }

    /// Holds a wait on the facts `on` until `deadline`, until what it returns is dropped; and
    /// wakes the follower where it waits for a later time.
    pub(crate) fn listen(&self, on: On, deadline: Time) -> Listening<'_> {
        let mut state = self.state();
        let number = state.next;
        state.next = number.saturating_add(1);
        state.listeners.insert(
            number,
            Listener {
                on,
                deadline,
                woken: false,
                waker: None,
            },
        );
        let sooner = state.waiting.is_some_and(|by| deadline < by);
        let waker = if sooner {
            state.sooner = true;
            state.waker.take()
        } else {
            None
        };
        drop(state);
        waker.into_iter().for_each(Waker::wake);
        Listening {
            follower: self,
            number,
        }
    }

    /// Returns the earlier of `at` and the earliest deadline of a wait held that is still to come
    /// after `now`, and keeps it as the time the follower waits for, until [`Self::waited`]. Its
    /// caller has woken the waits whose deadline came by `now` ([`Self::reached`]), so no deadline
    /// is left out, and the time returned is never one that has passed.
    pub(crate) fn waiting(&self, now: Time, at: Time) -> Time {
        let mut state = self.state();
        let by = (state.listeners.values())
            .map(|listener| listener.deadline)
            .filter(|deadline| *deadline > now)
            .fold(at, Time::min);
        state.waiting = Some(by);
        state.sooner = false;
        by
    }

    /// Returns what is ready once a wait is held whose deadline comes before the time the follower
    /// waits for ([`Self::waiting`]).
    pub(crate) const fn sooner(&self) -> Sooner<'_> {
        Sooner { follower: self }
    }

    /// Notes that the follower waits no longer.
    pub(crate) fn waited(&self) {
        let mut state = self.state();
        state.waiting = None;
        state.sooner = false;
        state.waker = None;
    }

    /// Returns the last entry read through, where it has read one.
    pub(crate) fn through(&self) -> Option<Bookmark> {
        self.state().through
    }

    /// Notes that it has read through `at`.
    pub(crate) fn read_through(&self, at: Bookmark) {
        self.state().through = Some(at);
    }

    /// Forgets where it has read through, so that its next read starts at the head, and wakes
    /// every wait held, each to read again.
    pub(crate) fn forget(&self) {
        self.state().through = None;
        self.wake_all();
    }

    /// Starts at `head`, and wakes every wait held, each to read once again.
    pub(crate) fn started(&self, head: Bookmark) {
        self.state().through = Some(head);
        self.wake_all();
    }

    /// Wakes every wait held.
    fn wake_all(&self) {
        let woken = wake(self.state().listeners.values_mut());
        woken.into_iter().for_each(Waker::wake);
    }

    /// Wakes the waits on any of the facts `named`, which one entry names.
    pub(crate) fn named(&self, named: &[&Id]) {
        let mut state = self.state();
        let woken =
            wake((state.listeners.values_mut()).filter(|listener| listener.on.names(named)));
        drop(state);
        woken.into_iter().for_each(Waker::wake);
    }

    /// Returns each seat a wait held waits on, once, in their order.
    pub(crate) fn seats(&self) -> Vec<Seat> {
        let mut seats: Vec<Seat> = (self.state().listeners.values())
            .filter_map(|listener| match &listener.on {
                On::Seat(seat, _) => Some(seat.clone()),
                On::Facts(_) => None,
            })
            .collect();
        seats.sort();
        seats.dedup();
        seats
    }

    /// Wakes the waits on any of `seats`, within whose regions a task now waits.
    pub(crate) fn seated(&self, seats: &[Seat]) {
        let mut state = self.state();
        let woken =
            wake((state.listeners.values_mut()).filter(
                |listener| matches!(&listener.on, On::Seat(seat, _) if seats.contains(seat)),
            ));
        drop(state);
        woken.into_iter().for_each(Waker::wake);
    }

    /// Wakes the waits whose deadline has come by `now`.
    pub(crate) fn reached(&self, now: Time) {
        let mut state = self.state();
        let woken =
            wake((state.listeners.values_mut()).filter(|listener| listener.deadline <= now));
        drop(state);
        woken.into_iter().for_each(Waker::wake);
    }

    /// What it holds, locked; a lock a panic left is taken as it stands, since every change
    /// under it is whole.
    fn state(&self) -> MutexGuard<'_, Following> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Marks each of `listeners` woken, and returns what wakes the calls among them that wait.
fn wake<'a>(listeners: impl Iterator<Item = &'a mut Listener>) -> Vec<Waker> {
    listeners
        .filter_map(|listener| {
            listener.woken = true;
            listener.waker.take()
        })
        .collect()
}

/// What the follower waits on beside its seam: ready once a wait is held whose deadline comes
/// before the time it waits for.
#[derive(Debug)]
pub(crate) struct Sooner<'a> {
    /// The follower that waits.
    follower: &'a Follower,
}

impl Future for Sooner<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut state = self.follower.state();
        if state.sooner {
            Poll::Ready(())
        } else {
            state.waker = Some(context.waker().clone());
            Poll::Pending
        }
    }
}

/// A wait held by its follower: it is ready each time the follower wakes it, and lets the wait go
/// when dropped.
#[derive(Debug)]
pub(crate) struct Listening<'a> {
    /// The follower that holds it.
    follower: &'a Follower,
    /// Its number there.
    number: u64,
}

impl Future for Listening<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut state = self.follower.state();
        match state.listeners.get_mut(&self.number) {
            Some(listener) if listener.woken => {
                listener.woken = false;
                Poll::Ready(())
            }
            Some(listener) => {
                listener.waker = Some(context.waker().clone());
                Poll::Pending
            }
            None => Poll::Ready(()),
        }
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.follower.state().listeners.remove(&self.number);
    }
}
