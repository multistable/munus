// SPDX-License-Identifier: Apache-2.0
//! What waits at a key when a task there moves (§8.4, rule 4): a door hands a key's tasks one at a
//! time, in the order of its head, and only the first at a key holds a due time of its own (the
//! time the door may hand there: at once, at its next attempt, or at its hand's run-out). So an act
//! that takes a task waiting at a key a door serves out of its key's queue, by an ending of any
//! kind, a take, or setting it aside at the line of releases (a task set aside stays with the plane
//! but is handed no more), makes what waits there due again in its own step: the next first at that key takes the
//! key's due time, and one behind it none, as the door would after a hand. Without it, a key whose
//! first task ended while the key waited for its next attempt held every task behind with no due
//! time, and the door never handed them. A task that comes back to its seat is due as it comes
//! back, and the courier's pass that looks to hand it moves the key as a hand does.

use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id, Time};
use crate::shape::seats::{Hold, Holder, Seat};
use crate::shape::task::Task;

/// Returns `verdict` with what waits at each key from which its act took a task that waited there
/// with a due time at a door, the first there, closing it, taking it or setting it aside, due again
/// at each door that serves the key (`reply::due_again`): the tasks the act moved as it left them.
/// A door whose hands the act moved already, a hand of a task it took ended there (`taken`), was
/// keyed again with them, and is left as that left it. A task with no
/// such due time waited behind another, or at a seat no door serves, and moves nothing there.
///
/// # Errors
///
/// [`Stop::Ask`] where a task as it stood, the holders of a key, a door, its hands, or what
/// `reply::due_again` rests on is not known.
pub fn moved(mut verdict: Verdict, now: Time, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    if verdict.act.is_err() || verdict.retried {
        return Ok(verdict);
    }
    let stepped: Vec<Task> = (verdict.facts.iter().filter_map(task::of))
        .cloned()
        .collect();
    let left: Vec<&Task> = (stepped.iter())
        .filter(|found| {
            matches!(
                task::position(found),
                task::Position::Taken
                    | task::Position::Working
                    | task::Position::Closed
                    | task::Position::SetAside
            )
        })
        .collect();
    for found in &left {
        round.read::<kind::Task>(task::id(found).clone());
    }
    let mut keys: Vec<Seat> = Vec::new();
    for found in left {
        let Some(was) = round.need::<kind::Task>(task::id(found).clone())? else {
            continue;
        };
        let first = task::history(was).hands.next.is_some();
        if task::position(was) == task::Position::Waiting
            && first
            && !keys.contains(task::to(found))
        {
            keys.push(task::to(found).clone());
        }
    }
    let mut doors = serving(&keys, round)?;
    doors.retain(|registration| !verdict.doors.iter().any(|(door, _)| door == registration));
    for registration in &doors {
        round.read::<kind::Hands>(registration.clone());
    }
    for registration in doors {
        let hands = round.need::<kind::Hands>(registration.clone())?.clone();
        let moved = super::reply::due_again(&registration, (&hands, None), &stepped, now, round)?;
        for waiting in moved {
            if !(stepped.iter()).any(|was| task::id(was) == task::id(&waiting)) {
                verdict.facts.push(Fact::Task(waiting));
            }
        }
    }
    Ok(verdict)
}

/// Returns each registration whose door may serve one of `keys`, once: a live hold among a key's
/// holders, held by a principal, whose door is open. The holders of every key are asked together,
/// then every such registration's door, so that the rounds do not grow with the keys.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of a key or a door is not known.
pub(crate) fn serving(keys: &[Seat], round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    for key in keys {
        round.read::<kind::Holders>(key.clone());
    }
    let mut registrations: Vec<Id> = Vec::new();
    for key in keys {
        for hold in round.need::<kind::Holders>(key.clone())? {
            if let Hold::Live(live) = hold
                && let Holder::Principal(_) = &live.holder
                && !registrations.contains(&live.id)
            {
                registrations.push(live.id.clone());
            }
        }
    }
    for id in &registrations {
        round.read::<kind::Door>(id.clone());
    }
    let mut serving = Vec::new();
    for id in registrations {
        if round.need::<kind::Door>(id.clone())?.is_some() {
            serving.push(id);
        }
    }
    Ok(serving)
}
