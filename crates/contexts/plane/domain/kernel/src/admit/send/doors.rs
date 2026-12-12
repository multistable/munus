// SPDX-License-Identifier: Apache-2.0
//! The doors at a send's addresses (§8.4): a task a send opens at a seat that a live door serves
//! is due to be handed at once, which the courier does at its next pass (§8.2, step 10); a door
//! that said `gone` at that key serves it no more (rule 2). A card at the address that says what
//! runs at its registration may be woken stops the send as not built: a wake is not.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::door::{self, Next};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::seats::{Hold, Seat, Waking};
use crate::shape::task::Task;

/// Names the reads the doors at `to`, whose holders are `holders`, rest on: for each registration
/// among them, its door, its card and the last hand ended at the key `to`.
pub fn reads(to: &Seat, holders: &[Hold], round: &mut Round<'_>) {
    for registration in holders.iter().filter_map(super::registration) {
        round.read::<kind::Door>(registration.clone());
        round.read::<kind::Card>(registration.clone());
        round.read::<kind::Keyed>((registration.clone(), to.clone()));
    }
}

/// Returns each of `addresses` that a live door serves.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] where a card at a
/// door there says what runs at it may be woken.
pub fn served(addresses: &[Seat], round: &mut Round<'_>) -> Result<Vec<Seat>, Stop> {
    let mut served = Vec::new();
    for to in addresses {
        let holders = round.need::<kind::Holders>(to.clone())?;
        for registration in holders.iter().filter_map(super::registration) {
            let card = round.need::<kind::Card>(registration.clone())?;
            if card.is_some_and(|card| card.waking != Waking::Not) {
                return Err(Stop::NotBuilt(NotBuilt(
                    "a wake, where a registration's card at the address says it may be woken",
                )));
            }
            if round.need::<kind::Door>(registration.clone())?.is_none() {
                continue;
            }
            let last = round.need::<kind::Keyed>((registration.clone(), to.clone()))?;
            if door::next(last.as_ref()) != Next::Never && !served.contains(to) {
                served.push(to.clone());
            }
        }
    }
    Ok(served)
}

/// Returns `verdict` with each task it opens waiting at a seat of `served` due to be handed at
/// `now`.
#[must_use]
pub fn handed(mut verdict: Verdict, served: &[Seat], now: Time) -> Verdict {
    for fact in &mut verdict.facts {
        if let Fact::Task(found @ Task::Waiting(_)) = fact
            && served.contains(task::to(found))
        {
            task::parts_mut(found).1.hands.next = Some(now);
        }
    }
    verdict
}
