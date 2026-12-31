// SPDX-License-Identifier: Apache-2.0
//! What the machine writes of what was reported as shown (§4.6), each a value of the signal
//! `cursor` beside the ledger: the position shown at a seat, under `shown <seat>`, one for the seat
//! whichever registration reported it; and the custody a task was last shown under, by its place
//! among those the task has had, under `shown <task>`. A seat is written `<role>/<point>` and a
//! task's id holds no `/`, so the two never meet; and each key holds a blank, so neither is an id
//! the plane makes.
//!
//! Each value names the generation of the space it was reported in, since a restore puts back what
//! is beside the ledger as the backup holds it, and clears what was shown (§9, clause 4): one of
//! another generation than the head's is read as none.
//!
//! What a mark holds, an item's place on a head, is spelled apart (`speak/reads/mark.rs`), and so
//! is the store's own mark, how new it is ([`super::mark`]).

use kernel::shape::ledger::{Generation, Id};
use kernel::shape::seats::Seat;
use kernel::shape::turn::Head;

use super::spelling::Spelling;
use super::{Unread, one, written};

/// Returns the key the position shown at `seat` is kept under.
#[must_use]
pub fn seat(seat: &Seat) -> Id {
    Id(format!("shown {}", store::kept::keys::seat(seat)))
}

/// Returns the key the custody `task` was last shown under is kept under.
#[must_use]
pub fn task(task: &Id) -> Id {
    Id(format!("shown {}", task.0))
}

/// Returns the bytes of the position `place` shown at a seat, with the generation it was reported
/// in.
#[must_use]
pub fn place(generation: Generation, place: Head) -> Vec<u8> {
    written("place", (generation, place).put())
}

/// Reads a position shown at a seat back from the bytes [`place`] wrote, with the generation it was
/// reported in.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no such position.
pub fn read_place(bytes: &[u8]) -> Result<(Generation, Head), Unread> {
    one(bytes, "place")
}

/// Returns the bytes of the custody `custody`, by its place among those its task has had, that the
/// task was last shown under, with the generation it was reported in.
#[must_use]
pub fn custody(generation: Generation, custody: u64) -> Vec<u8> {
    written("shown", (generation, custody).put())
}

/// Reads a custody a task was shown under back from the bytes [`custody`] wrote, with the
/// generation it was reported in.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no such custody.
pub fn read_custody(bytes: &[u8]) -> Result<(Generation, u64), Unread> {
    one(bytes, "shown")
}
