// SPDX-License-Identifier: Apache-2.0
//! A seat's news (§4.6): what its head was served past the position shown at the seat, but the work
//! there, its tasks, an ask and a judged gate, which a seat's own read gives. Each item is found by
//! its place on the head, which its mark holds with the space's generation.

use alloc::vec::Vec;

use crate::shape::parties::Credential;
use crate::shape::seats::Seat;
use crate::shape::turn::{Cursor, Head, Item, Served};

/// A cursor for what came back, as its runtime sends it (§4.6): with its credential, made as the
/// agent's seat whose news was shown, and the cursor that the mark it gives back holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Through {
    /// The credential it is sent with.
    pub credential: Credential,
    /// The agent's seat it is made as.
    pub seat: Seat,
    /// What its mark holds: a generation of the space and a place on that seat's head; none for a
    /// text that is no mark of that seat's.
    pub mark: Option<Cursor>,
}

/// Returns whether what is served under `word` is work to be done, and so no news: a task, an ask
/// and a judged gate (§4.6).
#[must_use]
pub const fn work(word: Item) -> bool {
    match word {
        Item::Task | Item::Ask | Item::JudgedGate => true,
        Item::Joined
        | Item::Ending
        | Item::Crossing
        | Item::Aside
        | Item::Unreached
        | Item::Unanswered
        | Item::RecordBelowFloor
        | Item::Notice => false,
    }
}

/// Returns the news of a seat whose head was served `head` and that was shown it through `place`:
/// each item past it that is not work, in the order served, with its place, the first being 1; the
/// whole head's where nothing was shown there (§4.6).
#[must_use]
pub fn past(head: &[Served], place: Option<Head>) -> Vec<(Head, &Served)> {
    let passed = place.unwrap_or_default();
    ((1..).map(Head).zip(head))
        .filter(|(at, served)| *at > passed && !work(served.word))
        .collect()
}
