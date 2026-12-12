// SPDX-License-Identifier: Apache-2.0
//! The doors at a send's addresses (§8.4): a task a send opens at a seat that a live door serves
//! falls due when that door may first hand it, which the courier does at that pass (§8.2, step
//! 10): at once where the door is free; later where its key or the door is busy, or its key waits
//! to be tried again; and at its own clock alone where the door said `gone` at that key (rule 2). A card at the address that says what
//! runs at its registration may be woken stops the send as not built: a wake is not.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::door;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::seats::{Hold, Seat, Waking};
use crate::shape::task::Task;

/// Names the reads the doors at `to`, whose holders are `holders`, rest on: for each registration
/// among them, its door, its card and the last hand ended at the key `to`, and, where it has a
/// door, its hands.
pub fn reads(to: &Seat, holders: &[Hold], round: &mut Round<'_>) {
    for registration in holders.iter().filter_map(super::registration) {
        let door = round.read::<kind::Door>(registration.clone());
        round.read::<kind::Card>(registration.clone());
        round.read::<kind::Keyed>((registration.clone(), to.clone()));
        if let Some(Some(_)) = door {
            round.read::<kind::Hands>(registration.clone());
        }
    }
}

/// Returns each of `addresses` that a live door serves, with when a task opened there may first be
/// handed: the earliest of its doors (`door::when`), none at a key where each said `gone`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] where a card at a
/// door there says what runs at it may be woken.
pub fn served(
    addresses: &[Seat],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<(Seat, Option<Time>)>, Stop> {
    let mut served: Vec<(Seat, Option<Time>)> = Vec::new();
    for to in addresses {
        let holders = round.need::<kind::Holders>(to.clone())?;
        for registration in holders.iter().filter_map(super::registration) {
            let card = round.need::<kind::Card>(registration.clone())?;
            if card.is_some_and(|card| card.waking != Waking::Not) {
                return Err(Stop::NotBuilt(NotBuilt(
                    "a wake, where a registration's card at the address says it may be woken",
                )));
            }
            let Some(opened) = round.need::<kind::Door>(registration.clone())?.clone() else {
                continue;
            };
            let hands = round.need::<kind::Hands>(registration.clone())?;
            let last = round.need::<kind::Keyed>((registration.clone(), to.clone()))?;
            let when = door::when(&opened, hands, to, last.as_ref(), now);
            match served.iter_mut().find(|(seat, _)| seat == to) {
                Some((_, was)) => *was = [*was, when].into_iter().flatten().min(),
                None => served.push((to.clone(), when)),
            }
        }
    }
    Ok(served)
}

/// Returns `verdict` with each task it opens waiting at a seat of `served` due to be handed when
/// its door may first hand it.
#[must_use]
pub fn handed(mut verdict: Verdict, served: &[(Seat, Option<Time>)]) -> Verdict {
    for fact in &mut verdict.facts {
        if let Fact::Task(found @ Task::Waiting(_)) = fact
            && let Some((_, when)) = served.iter().find(|(seat, _)| seat == task::to(found))
        {
            task::parts_mut(found).1.hands.next = *when;
        }
    }
    verdict
}
