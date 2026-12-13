// SPDX-License-Identifier: Apache-2.0
//! Step 4 at doors (§8.2, step 4; §8.4, rules 2 and 4): a task's deadline can close it while the
//! door it was handed at is still answering. The pass ends that hand in its own step, before any
//! hand's run-out at step 8: the hand is no longer outstanding, and what waits under its door falls
//! due again, so that step 10 hands the next task in the same pass. The door is charged nothing:
//! the hand neither ran out nor was answered, so the door is not made unreached, and the key's
//! last hand stays the one before it. A reply that comes after finds no hand, and decides nothing.
//!
//! The door is the one that serves the task's seat: a live registration among the seat's holders,
//! with a door open, whose hands hold one of the task. Only a task that waited at its seat, and was
//! handed before, can have one: a take ends a hand, by the reply `taken` or by an act
//! (`doors::taken`).

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::react::doors::Rung;
use crate::saying::task;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::hand::Hands;
use crate::shape::ledger::{Id, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::{Hold, Holder, Seat};
use crate::shape::task::Task;

/// Names, for a due task `found` that waits at its seat, was handed there, and whose deadline has
/// come at `now`, what the end of its hand rests on: the holders of its seat, and each
/// registration's door and hands.
pub fn reads(found: &Task, now: Time, round: &mut Round<'_>) {
    if !handed(found) || crate::time::deadline::come(found, now).is_none() {
        return;
    }
    let Some(holders) = round.read::<kind::Holders>(task::to(found).clone()) else {
        return;
    };
    for (id, _) in holders.iter().filter_map(registration) {
        round.read::<kind::Door>(id.clone());
        round.read::<kind::Hands>(id.clone());
    }
}

/// Returns `rung` with each of `owed` that `fallen` closed by its deadline as the pass left it, so
/// that no later step at a door reads it as waiting at its seat, as the store still holds it; and,
/// for each that waited at its seat and was handed there, its hand outstanding at the door that
/// serves its seat ended: no longer outstanding, and the door touched, so that what waits under it
/// falls due again.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of a seat, a door or its hands is not known.
pub fn ended(
    mut rung: Rung,
    owed: &[&Task],
    fallen: &Fallen,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    for found in owed {
        let id = task::id(found);
        let Some(after) = super::tasks::stepped(fallen, id)
            .filter(|after| task::position(after) == task::Position::Closed)
        else {
            continue;
        };
        rung.moved(after.clone());
        if !handed(found) {
            continue;
        }
        for door in serving(task::to(found), round)? {
            let mut hands = rung.hands_of(&door, round)?;
            if without(&mut hands, id) {
                rung.put(&door, hands);
            }
        }
    }
    Ok(rung)
}

/// Returns whether `found` waits at its seat and was handed at a door, so that a hand of it may be
/// outstanding.
fn handed(found: &Task) -> bool {
    task::position(found) == task::Position::Waiting
        && !task::history(found).hands.counts.is_empty()
}

/// Returns whether `hands` held a hand of the task `id`, and leaves it no longer outstanding.
fn without(hands: &mut Hands, id: &Id) -> bool {
    let before = hands.outstanding.len();
    hands.outstanding.retain(|hand| hand.task != *id);
    hands.outstanding.len() != before
}

/// Returns each registration that may hold a hand of a task waiting at `seat`: a live hold among
/// the seat's holders, held by a principal, whose door is open.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of the seat or a door is not known.
fn serving(seat: &Seat, round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    let registrations: Vec<Id> = (round.need::<kind::Holders>(seat.clone())?.iter())
        .filter_map(registration)
        .map(|(id, _)| id.clone())
        .collect();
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

/// Returns a registration among a seat's holders, with its registrant: a live hold whose holder
/// is a principal (§3.4).
pub(super) fn registration(hold: &Hold) -> Option<(&Id, &Principal)> {
    match hold {
        Hold::Live(live) => match &live.holder {
            Holder::Principal(principal) => Some((&live.id, principal)),
            Holder::Seat(_) => None,
        },
        Hold::Ended(_) => None,
    }
}
