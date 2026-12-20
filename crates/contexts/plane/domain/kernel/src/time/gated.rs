// SPDX-License-Identifier: Apache-2.0
//! A gated act in its positions (§5): it waits at its gate, then passes and takes effect, or ends
//! without passing. Each transition takes the act that waits by value and names every field of it,
//! so an act that passed or ended can neither pass nor end again: it takes effect at most once,
//! and never after it expires (P5).
//!
//! What a gated send opens at its pass is what its admission fixed: the parent its turn gave it and
//! the budget it gave stand, its task's deadline is counted from its admission, and the turn it
//! stated is recorded (§5, §1.5, §10).

use alloc::vec::Vec;

use crate::saying::parent::Said;
use crate::saying::send::{self, Addressed, Send};
use crate::shape::act::{self, Ended, Ending, Gated, Opens, Passed, Turned, Waiting};
use crate::shape::ledger::{Budget, Id, Time};
use crate::shape::parties::Author;
use crate::shape::seats::Seat;
use crate::shape::task::Stamp;

/// Returns the id the plane made for a gated act, in any position (§9, clause 3).
#[must_use]
pub const fn id(gated: &Gated) -> &Id {
    match gated {
        Gated::Waiting(waiting) => &waiting.id,
        Gated::Passed(passed) => &passed.id,
        Gated::Ended(ended) => &ended.id,
    }
}

/// Returns a gated act's author, in any position (§1.1).
#[must_use]
pub const fn author(gated: &Gated) -> &Author {
    match gated {
        Gated::Waiting(waiting) => &waiting.author,
        Gated::Passed(passed) => &passed.author,
        Gated::Ended(ended) => &ended.author,
    }
}

/// Returns `waiting` passed at `at`: it took effect then (§5).
#[must_use]
pub fn passed(waiting: Waiting, at: Time) -> Passed {
    let Waiting {
        id,
        act,
        author,
        digest,
        waits,
        expires,
        admitted,
        opens,
    } = waiting;
    Passed {
        id,
        act,
        author,
        digest,
        waits,
        expires,
        admitted,
        opens,
        passed: at,
    }
}

/// Returns `waiting` ended at `at` without passing, by `ending`; its author is told (§5).
#[must_use]
pub fn ended(waiting: Waiting, at: Time, ending: Ending) -> Ended {
    let Waiting {
        id,
        act,
        author,
        digest,
        waits,
        expires,
        admitted,
        opens,
    } = waiting;
    Ended {
        id,
        act,
        author,
        digest,
        waits,
        expires,
        admitted,
        opens,
        ended: at,
        ending,
    }
}

/// Returns the word an entry states for how a gated act ended without passing (§1.1): its
/// refusal's code where a check failed at its pass.
#[must_use]
pub fn word(ending: &Ending) -> &str {
    match ending {
        Ending::CapacityGone => "capacity_gone",
        Ending::Refused(refusal) => &refusal.code.0,
        Ending::Expired => "expired",
        Ending::Revoke => "revoked",
        Ending::Stop => "stop",
    }
}

/// Returns what `send` to the seat `to`, admitted at `admitted` and gated, opens at its pass, as its
/// admission fixes it (§5): its task's deadline, the one its author stated or else counted from its
/// admission (§4.2); `parent`, the task its turn gave it; `stamp`, what its task is stamped with;
/// the turn it stated; `budgets`, the budget it gives its task on each meter, held while it waits
/// (§1.5); and whether it asked for a wake, owed at its pass (§8.4, rule 7). A gated send to a
/// selection is not built.
#[must_use]
pub fn opens(
    send: &Send,
    to: &Seat,
    admitted: Time,
    parent: Option<Id>,
    stamp: Stamp,
    budgets: Vec<Budget>,
) -> Opens {
    Opens::Send(act::Send {
        to: to.clone(),
        content: send.content.clone(),
        deadline: send
            .deadline
            .unwrap_or(Time(admitted.0.saturating_add(send::DEADLINE.0))),
        parent,
        stamp,
        turn: send.turn.as_ref().map(|said| match said {
            Said::Turn(name) => Turned::Turn(name.clone()),
            Said::None => Turned::None,
        }),
        budgets,
        wake: send.wake,
    })
}

/// Returns the send that a gated act's pass makes in its author's name, as `opens` holds it from
/// its admission (§5): to its address, with its content, the deadline its admission fixed, the
/// turn it stated, the parent its turn gave it and the budget it gives; about nothing, since a
/// gated send about a fact is not built, and of one copy under no line, since a gated send of
/// several is not built either.
#[must_use]
pub fn sent(opens: &Opens) -> Send {
    match opens {
        Opens::Send(made) => Send {
            to: Addressed::Seat(made.to.clone()),
            content: made.content.clone(),
            deadline: Some(made.deadline),
            expires: None,
            budget: made
                .budgets
                .iter()
                .map(|given| (given.meter.clone(), given.amount))
                .collect(),
            turn: made.turn.as_ref().map(|turned| match turned {
                Turned::Turn(name) => Said::Turn(name.clone()),
                Turned::None => Said::None,
            }),
            parent: made.parent.clone(),
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: made.wake,
            plan: false,
        },
    }
}
