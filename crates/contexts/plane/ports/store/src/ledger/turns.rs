// SPDX-License-Identifier: Apache-2.0
//! The turns a step and a pull keep, as the port carries them, and their reads by one of their
//! three keys (§4.6, §10).

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision};

use crate::Era;

/// Names one of the three keys a turn is read by (§4.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnBy {
    /// Its own key: the registration that pulled it, that registration's incarnation, and its
    /// name.
    Key(Id, Generation, Name),
    /// A task it fetched: the turns that showed the task.
    Fetched(Id),
    /// The registration that pulled it: its turns open as they were last kept.
    Open(Id),
}

/// Names a task a turn fetched, with the revision the pull that fetched it saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// The task.
    pub task: Id,
    /// The revision the pull saw.
    pub revision: Revision,
}

/// Holds a turn as a step or a pull gives it, with what it is found by (§4.6, §10). A turn is no
/// fact: it takes no revision of its own, and what it is found by is its caller's to state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The registration that pulled it.
    pub registration: Id,
    /// That registration's incarnation.
    pub incarnation: Generation,
    /// Its name.
    pub name: Name,
    /// Whether it is open as written: ended by nothing yet.
    pub open: bool,
    /// Each task it fetched, with the revision the pull that fetched it saw.
    pub fetched: Vec<Fetched>,
    /// The bytes the plane wrote of it.
    pub written: Vec<u8>,
}

/// Holds the turns one read found, with the era and the head it was read at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turns {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// Each turn found, once, in the read's order.
    pub turns: Vec<Turn>,
}
