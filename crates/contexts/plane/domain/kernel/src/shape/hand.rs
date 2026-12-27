// SPDX-License-Identifier: Apache-2.0
//! The hand (§8.4): the plane's call at a door, which offers a task, in its position; and what
//! the plane keeps of a door between its calls, its hands outstanding and the last that ended at
//! each key. Neither is a fact: no entry's effects name them, and the plane keeps them beside the
//! ledger, moved only by the steps that record a hand, its end and a door's status. And a wake's
//! call at a door ([`Call`]), which the plane records, then makes, as it does a hand's, and keeps
//! nothing of beside the wake its task owes (rule 7).

use alloc::vec::Vec;

use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::seats::{Door, Seat};

/// A wake's call at a door (§8.4, rule 7): recorded, then made, as a hand is. It names the wake,
/// by what arrived and owed it, the address, the attempt and the time by which an answer counts,
/// and carries nothing that was said.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Call {
    /// The call's id: its entry's.
    pub id: Id,
    /// What arrived and owed the wake, which names it: the task a send opened, or the message that
    /// joined one.
    pub of: Id,
    /// The address it wakes: the seat what owed it came to.
    pub key: Seat,
    /// The door it is made at.
    pub door: Door,
    /// The attempt it is: the wake's calls, this one counted (rule 9).
    pub attempt: u32,
    /// The time by which an answer counts: the door's wait after the call.
    pub counts_until: Time,
}

/// **hand**: the plane's call at a door that offers a task, in its position: outstanding from
/// its call until it ends (§8.4, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hand {
    /// Recorded, then called, and not yet ended.
    Outstanding(Outstanding),
    /// Ended, with its reply or when its wait ran out.
    Ended(Ended),
}

/// A hand that is outstanding (§8.4, rules 1 and 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Outstanding {
    /// The hand's id: its entry's.
    pub id: Id,
    /// The place of its entry, which orders the hands whose wait ran out (§8.2, step 8).
    pub at: Bookmark,
    /// The task it hands.
    pub task: Id,
    /// The key it names: the task's seat (§8.4, rule 1).
    pub key: Seat,
    /// The door it was called at, with how many hands the door open now has at once
    /// (`seats::door::reopened`).
    pub door: Door,
    /// The attempt it belongs to, counted at its key (§8.4, rule 9).
    pub attempt: u32,
    /// Whether it carries the task's content.
    pub carries: Carries,
    /// The time by which a reply counts.
    pub counts_until: Time,
}

/// A hand that has ended (§8.4, rule 2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The hand's id.
    pub id: Id,
    /// The task it handed.
    pub task: Id,
    /// The key it named.
    pub key: Seat,
    /// The door it was called at.
    pub door: Door,
    /// The attempt it belonged to.
    pub attempt: u32,
    /// Whether it carried the task's content.
    pub carries: Carries,
    /// When it ended: when its reply came, or the time by which one counted, where none did.
    pub ended: Time,
    /// The door's reply; none where its wait ran out, and the outcome is `unknown`.
    pub reply: Option<Reply>,
}

/// What a hand carries (§8.4, rules 1 and 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Carries {
    /// A bell: no content, only the hand, the task, its address and the attempt.
    Bell,
    /// A push: the task's content.
    Push,
}

/// A door's reply to a hand (§8.4, rule 2). Any other reply is no reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reply {
    /// The runtime has the task in hand: custody moves to it.
    Taken,
    /// The task ends as refused, with the reason `declined`.
    Refused,
    /// The agent is retired at that door, at the key the hand named.
    Gone,
}

/// What the plane keeps of a door's hands (§8.4, rules 4 and 8): those outstanding, in the order
/// they were made, at most one at each key; whether the door is unreached, which an unanswered
/// hand makes it and any reply ends; how often its status changed, which counts the plane's
/// `change status` entries on it; and its queue, the tasks it may hand next, one at each key.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hands {
    /// The hands outstanding, in the order they were made.
    pub outstanding: Vec<Outstanding>,
    /// Whether the door is unreached.
    pub unreached: bool,
    /// How often its status changed.
    pub changes: u32,
    /// The door's queue: the task first at each key whose next attempt is due and which no hand
    /// holds, held back only by how many hands the door has at once, oldest first, by the place of
    /// the entry that made it. A task in it is due at no time of its own: the door is, at once,
    /// while it has room (`seats::door::due`). It is scheduling alone, which no reading shows.
    pub queue: Vec<Queued>,
}

/// A task in a door's queue: the task, its key, the place of the entry that made it and its place
/// among that entry's effects, which order the queue as the courier orders what it hands, and
/// since when it waits there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Queued {
    /// The task.
    pub task: Id,
    /// The key it waits at.
    pub key: Seat,
    /// The place of the entry that made it.
    pub made: Bookmark,
    /// Its place among that entry's effects.
    pub effect: u32,
    /// When it joined the queue.
    pub since: Time,
}
