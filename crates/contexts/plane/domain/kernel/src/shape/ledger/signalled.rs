// SPDX-License-Identifier: Apache-2.0
//! What the plane keeps of each signal (§1.3): its last value for what it names.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::shape::ledger::{Id, Kept, Signal, Time};
use crate::shape::seats::wakes::Looked;
use crate::shape::seats::{Card, Door, Seat};
use crate::shape::turn::{Head, Turn};

/// What the plane keeps of a signal, one case for each kind of signal it keeps: the signal's last
/// value for what it names (§1.3). Closed: the section that builds a signal adds its case.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signalled {
    /// A heartbeat (§3.2): the hold it names, when it came, and when that hold next falls due.
    Heartbeat {
        /// The hold it names.
        hold: Id,
        /// Its value.
        kept: Kept,
    },
    /// A pull (§4.6): the registration that pulled, and the turn it opened or added to, at its
    /// new value.
    Pull {
        /// The registration that pulled.
        registration: Id,
        /// The turn.
        turn: Box<Turn>,
        /// Its value.
        kept: Kept,
    },
    /// A cursor that names a task (§4.6): the task and the custody it was shown under, and, moved
    /// by none of it, how far its seat was shown; a restore clears it.
    Cursor {
        /// The task.
        task: Id,
        /// The custody it was shown under, by its place among those the task has had.
        custody: u64,
        /// The seat the task is at.
        seat: Seat,
        /// The position shown at that seat, as it stands; none where none was reported there.
        place: Option<Head>,
        /// Its value.
        kept: Kept,
    },
    /// A cursor for what came back (§4.6): the registration that reported it, the seat whose news
    /// was shown, and the position shown at that seat after it: a position alone, as the model
    /// keeps it; a restore clears it.
    News {
        /// The registration that reported it.
        registration: Id,
        /// The seat.
        seat: Seat,
        /// How far the seat's head is passed.
        place: Head,
        /// Its value.
        kept: Kept,
    },
    /// A door opened on a registration (§3.4, §8.4): the door, which names its registration,
    /// and each task it found waiting under its region with when it may first hand it, which
    /// that task falls due at, as a signal moves a fact's due time (rule 2: what waits is handed
    /// once a door serves it again).
    Door {
        /// The door.
        door: Door,
        /// Each task waiting under it, with when it falls due to be handed.
        wakes: Vec<(Id, Time)>,
        /// Each address under its region at which a wake is owed, by what is kept of it: due at
        /// once.
        addresses: Vec<(Id, Looked)>,
        /// When the hands outstanding at it, and what it queues, next fall due, where the opening
        /// moves that: the door has as many hands at once as it says now (rule 4).
        hands: Option<Time>,
        /// Its value.
        kept: Kept,
    },
    /// A registration's card (§8.4, §12).
    Card {
        /// The registration.
        registration: Id,
        /// What the card says.
        card: Card,
        /// Each address under its region at which a wake is owed, where the card now lets it be
        /// woken: due at once.
        addresses: Vec<(Id, Looked)>,
        /// Its value.
        kept: Kept,
    },
}

impl Signalled {
    /// Returns which signal it is.
    #[must_use]
    pub const fn signal(&self) -> Signal {
        match self {
            Self::Heartbeat { hold: _, kept: _ } => Signal::Heartbeat,
            Self::Pull {
                registration: _,
                turn: _,
                kept: _,
            } => Signal::Pull,
            Self::Cursor {
                task: _,
                custody: _,
                seat: _,
                place: _,
                kept: _,
            }
            | Self::News {
                registration: _,
                seat: _,
                place: _,
                kept: _,
            } => Signal::Cursor,
            Self::Door {
                door: _,
                wakes: _,
                addresses: _,
                hands: _,
                kept: _,
            } => Signal::Door,
            Self::Card {
                registration: _,
                card: _,
                addresses: _,
                kept: _,
            } => Signal::Card,
        }
    }

    /// Returns what it names.
    #[must_use]
    pub const fn about(&self) -> &Id {
        match self {
            Self::Heartbeat { hold, kept: _ } => hold,
            Self::Cursor {
                task,
                custody: _,
                seat: _,
                place: _,
                kept: _,
            } => task,
            Self::Pull {
                registration,
                turn: _,
                kept: _,
            }
            | Self::News {
                registration,
                seat: _,
                place: _,
                kept: _,
            }
            | Self::Card {
                registration,
                card: _,
                addresses: _,
                kept: _,
            } => registration,
            Self::Door {
                door,
                wakes: _,
                addresses: _,
                hands: _,
                kept: _,
            } => &door.registration,
        }
    }

    /// Returns its value.
    #[must_use]
    pub const fn kept(&self) -> Kept {
        match self {
            Self::Heartbeat { hold: _, kept }
            | Self::Pull {
                registration: _,
                turn: _,
                kept,
            }
            | Self::Cursor {
                task: _,
                custody: _,
                seat: _,
                place: _,
                kept,
            }
            | Self::News {
                registration: _,
                seat: _,
                place: _,
                kept,
            }
            | Self::Door {
                door: _,
                wakes: _,
                addresses: _,
                hands: _,
                kept,
            }
            | Self::Card {
                registration: _,
                card: _,
                addresses: _,
                kept,
            } => *kept,
        }
    }
}
