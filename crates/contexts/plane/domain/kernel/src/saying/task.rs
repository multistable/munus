// SPDX-License-Identifier: Apache-2.0
//! What a task reads as (§4.5, §6.7): its position, whether it is unattended, its sender and its
//! deadline, its address, its custody and its history.

use crate::shape::envelope::{End, Envelope, Label};
use crate::shape::ledger::{Fact, Id, Time};
use crate::shape::parties::Party;
use crate::shape::seats::Seat;
use crate::shape::task::{Custody, History, Task};

/// Returns the task a fact is, where it is one.
#[must_use]
pub const fn of(fact: &Fact) -> Option<&Task> {
    match fact {
        Fact::Task(found) => Some(found),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::Attribute(_) => None,
    }
}

/// A task's position, a view (§4.5): its own position, or one of the two that are read off
/// other facts in place of `waiting`, `taken` or `working`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Position {
    /// It waits at a cap of its address.
    Gated,
    /// The plane has it.
    Waiting,
    /// A holder has it in hand, and nothing is owed yet.
    Taken,
    /// A holder has it, and the seat has taken it on.
    Working,
    /// A question on it is open.
    InputRequired,
    /// The plane took it back at one of its two lines.
    SetAside,
    /// It has ended.
    Closed,
}

/// Returns the position a task reads as (§4.5): `set aside` in place of `waiting` while the plane
/// holds it at one of its lines; else `input-required` in place of `waiting`, `taken` or
/// `working` while a question on it is open (§4.3); and else its own position.
#[must_use]
pub fn position(task: &Task) -> Position {
    let asked = |history: &History, own: Position| match history.pause.reply {
        Some(_) => Position::InputRequired,
        None => own,
    };
    match task {
        Task::Gated(_) => Position::Gated,
        Task::Waiting(waiting) => match waiting.aside {
            Some(_) => Position::SetAside,
            None => asked(&waiting.history, Position::Waiting),
        },
        Task::Taken(taken) => asked(&taken.history, Position::Taken),
        Task::Working(working) => asked(&working.history, Position::Working),
        Task::Closed(_) => Position::Closed,
    }
}

/// Returns whether a task is unattended (§6.7): open and started, no turn has shown it and run
/// to its end, and the seat has not taken it on, under this custody or an earlier one.
#[must_use]
pub const fn unattended(task: &Task) -> bool {
    match task {
        Task::Waiting(waiting) => waiting.taken_on.is_none(),
        Task::Taken(taken) => taken.taken_on.is_none(),
        Task::Gated(_) | Task::Working(_) | Task::Closed(_) => false,
    }
}

/// Returns a task's id.
#[must_use]
pub const fn id(task: &Task) -> &Id {
    match task {
        Task::Gated(gated) => &gated.id,
        Task::Waiting(waiting) => &waiting.id,
        Task::Taken(taken) => &taken.id,
        Task::Working(working) => &working.id,
        Task::Closed(closed) => &closed.id,
    }
}

/// Returns a task's envelope.
#[must_use]
pub const fn envelope(task: &Task) -> &Envelope {
    match task {
        Task::Gated(gated) => &gated.envelope,
        Task::Waiting(waiting) => &waiting.envelope,
        Task::Taken(taken) => &taken.envelope,
        Task::Working(working) => &working.envelope,
        Task::Closed(closed) => &closed.envelope,
    }
}

/// Returns the message a task is the copy of.
#[must_use]
pub const fn message(task: &Task) -> &Id {
    match task {
        Task::Gated(gated) => &gated.message,
        Task::Waiting(waiting) => &waiting.message,
        Task::Taken(taken) => &taken.message,
        Task::Working(working) => &working.message,
        Task::Closed(closed) => &closed.message,
    }
}

/// Returns the address a task is owed to (§4.2).
#[must_use]
pub const fn to(task: &Task) -> &Seat {
    match task {
        Task::Gated(gated) => &gated.to,
        Task::Waiting(waiting) => &waiting.to,
        Task::Taken(taken) => &taken.to,
        Task::Working(working) => &working.to,
        Task::Closed(closed) => &closed.to,
    }
}

/// Returns what a task holds whatever its position.
#[must_use]
pub fn history(task: &Task) -> &History {
    match task {
        Task::Gated(gated) => &gated.history,
        Task::Waiting(waiting) => &waiting.history,
        Task::Taken(taken) => &taken.history,
        Task::Working(working) => &working.history,
        Task::Closed(closed) => &closed.history,
    }
}

/// Returns a task's envelope and what it holds whatever its position, to change in place: a
/// change that leaves its position as it is.
pub fn parts_mut(task: &mut Task) -> (&mut Envelope, &mut History) {
    match task {
        Task::Gated(gated) => (&mut gated.envelope, &mut gated.history),
        Task::Waiting(waiting) => (&mut waiting.envelope, &mut waiting.history),
        Task::Taken(taken) => (&mut taken.envelope, &mut taken.history),
        Task::Working(working) => (&mut working.envelope, &mut working.history),
        Task::Closed(closed) => (&mut closed.envelope, &mut closed.history),
    }
}

/// Returns a task's custody, where a holder has it (§4.4).
#[must_use]
pub const fn custody(task: &Task) -> Option<&Custody> {
    match task {
        Task::Taken(taken) => Some(&taken.custody),
        Task::Working(working) => Some(&working.custody),
        Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => None,
    }
}

/// Returns whether a task is open: it has not ended (§4.5).
#[must_use]
pub const fn open(task: &Task) -> bool {
    match task {
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => true,
        Task::Closed(_) => false,
    }
}

/// Returns the party an envelope names as owed: a task's sender (§4.2).
#[must_use]
pub fn sender(envelope: &Envelope) -> Option<&Party> {
    envelope
        .parties
        .iter()
        .find(|(label, _)| *label == Label::Creditor)
        .map(|(_, party)| party)
}

/// Returns the first deadline among an envelope's ends (§5).
#[must_use]
pub fn deadline(envelope: &Envelope) -> Option<Time> {
    envelope.lifetime.ends.iter().find_map(|end| match end {
        End::Deadline(time) => Some(*time),
        End::Lease(_) | End::Term(_) | End::Source(_) | End::Condition(_) => None,
    })
}
