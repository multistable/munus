// SPDX-License-Identifier: Apache-2.0
//! What is owed of wakes at an address (§8.4, rule 7), kept once for it: each request for a wake that
//! stands there, the last call made there, and when the plane looks at the address next.

use alloc::vec::Vec;

use crate::shape::ledger::{Id, Revision, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::Seat;

/// What is owed of wakes at one address: each request that stands, the last call, until a door answers
/// it, and the one time the plane looks at the address next.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wakes {
    /// The id it is kept under (`rules::wakes::key`).
    pub id: Id,
    /// The address.
    pub to: Seat,
    /// Each request for a wake there, in the order they came.
    pub requests: Vec<Request>,
    /// The last call made there, where no door has answered one since.
    pub called: Option<Called>,
    /// When the plane looks at it next, as of its last step ([`Looked`]): never later than a day after
    /// its newest request was asked, and `seats::door::AWAITED` where there is none.
    pub next: Time,
    /// The place of the act of that step.
    pub moved: Revision,
}

/// What the plane keeps, beside the ledger, of an address where a wake is owed: what no act moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Looked {
    /// How many times a door that covers it was opened, or a card there said that it may be woken. It
    /// tells a pass that puts the address off that what it read there is no longer so, and no more.
    pub brought: u32,
    /// The place of the last act that moved what is owed there ([`Wakes::moved`]), as this was kept:
    /// one an act moved since is looked at when that act said.
    pub over: Revision,
    /// When it is looked at next.
    pub next: Time,
}

/// A request for a wake at an address, which stands until it is met, until a door answered a call made
/// for it, or until a day has passed since it was asked.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Request {
    /// What arrived, which names its wake: the task a send opened, or the message that joined one.
    pub of: Id,
    /// The task.
    pub task: Id,
    /// When it was asked.
    pub asked: Time,
    /// The place of the act that asked, or of its task's start where that waited at a cap; none
    /// while it waits there. A call is made for each that came before it.
    pub came: Option<Revision>,
    /// Whom it counts as.
    pub by: Option<Principal>,
}

/// The last call made at an address.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Called {
    /// The call, by the id of its entry.
    pub id: Id,
    /// What it named.
    pub of: Id,
    /// The task that was about.
    pub task: Id,
    /// Which call it was at the address since its schedule of retries last started, from 1.
    pub calls: u32,
    /// The time by which a reply to it counts: it is outstanding through that second, whatever becomes
    /// of its registration.
    pub until: Time,
    /// When another call is made for what it was made for, where no door answers.
    pub again: Time,
    /// The last request it was made for, by its place: it was made for each that came no later.
    pub through: Revision,
    /// Whom an `ok` to it is counted to: who asked first among those the guard allowed as it began.
    pub charged: Option<Principal>,
}
