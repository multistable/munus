// SPDX-License-Identifier: Apache-2.0
//! Endings (§4.5): a task ends exactly once, the party it is owed to is told which way, and the
//! custody it was under ends with it. What the ending moves of a budget is the ledger's
//! (`ledger::budget::ended`), on each meter on which the task carries one.

use alloc::vec::Vec;

use crate::shape::ask::Fault;
use crate::shape::ledger::{Meter, Name, Time};
use crate::shape::parties::Party;
use crate::shape::task::{
    Changed, Closed, Ending, Former, Gated, Reason, Taken, Task, Waiting, Working,
};
use crate::shape::turn::{Item, Served};

use crate::saying::task;

/// Returns the task closed at `now` with `ending`, the custody it was under ended with it (§4.4,
/// §4.5).
///
/// # Errors
///
/// A [`Fault`] for a task that has already ended: a task ends exactly once (§4.5).
pub fn closed(task: Task, ending: Ending, now: Time) -> Result<Task, Fault> {
    let (id, envelope, message, to, custody, mut history) = match task {
        Task::Gated(Gated {
            id,
            envelope,
            message,
            to,
            history,
        }) => (id, envelope, message, to, None, history),
        Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on: _,
            aside,
            history,
        }) => {
            return Ok(Task::Closed(Closed {
                id,
                envelope,
                message,
                to,
                ended: now,
                ending,
                aside,
                history,
            }));
        }
        Task::Taken(Taken {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on: _,
            history,
        })
        | Task::Working(Working {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on: _,
            history,
        }) => (id, envelope, message, to, Some(custody), history),
        Task::Closed(_) => return Err(Fault("an ending of a task that has ended")),
    };
    if let Some(custody) = custody {
        history.formers.push(Former {
            custody,
            ended: now,
            changed: Changed::Ended,
        });
    }
    Ok(Task::Closed(Closed {
        id,
        envelope,
        message,
        to,
        ended: now,
        ending,
        aside: None,
        history,
    }))
}

/// Returns what an ending serves to a seat's head (§4.6): an `ending` to the task's sender, the
/// party it is owed to; none where its sender is no seat, and none for a copy under a line, which
/// is owed to the plane: its ending is served to its set's tally (`saying::set::told`, §4.7).
#[must_use]
pub fn served(found: &Task) -> Option<Served> {
    if task::history(found).set.is_some() {
        return None;
    }
    match task::sender(task::envelope(found)) {
        Some(Party::Seat(seat)) => Some(Served {
            seat: seat.clone(),
            word: Item::Ending,
            fact: task::id(found).clone(),
        }),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => None,
    }
}

/// Returns the meters on which a task carries a budget, in the order given: an ending moves what
/// is kept on each (§1.5).
#[must_use]
pub fn budgeted(found: &Task) -> Vec<Meter> {
    task::envelope(found)
        .declared
        .budgets
        .iter()
        .map(|budget| budget.meter.clone())
        .collect()
}

/// Returns an ending's word, as an entry that ends a task states it (§4.5).
#[must_use]
pub const fn word(ending: Ending) -> &'static str {
    match ending {
        Ending::Completed(_) => "completed",
        Ending::Refused(_) => "refused",
        Ending::Canceled(_) => "canceled",
        Ending::Expired => "expired",
    }
}

/// Returns the class of a refusal's reason, `declined` where none is given; none for a reason of
/// none of the three classes, which is refused `reason_class` (§4.5).
#[must_use]
pub fn reason(given: Option<&Name>) -> Option<Reason> {
    match given.map(|name| name.0.as_str()) {
        None | Some("declined") => Some(Reason::Declined),
        Some("failed") => Some(Reason::Failed),
        Some("gone") => Some(Reason::Gone),
        Some(_) => None,
    }
}
