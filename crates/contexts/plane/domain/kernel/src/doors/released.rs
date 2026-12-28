// SPDX-License-Identifier: Apache-2.0
//! A door whose registration ends (§8.4): what waits under its region is handed there no more. A
//! task due to be handed at it falls due when another live door that serves its seat may hand it,
//! where one does, and else at its own clock alone, so that nothing waits due at a time already
//! past behind a door that has gone (§8.2, step 10). The tasks are found by one read, by overlap of
//! regions; a task the ending returns to its seat is the returning step's own. The door's queue
//! goes with it ([`emptied`]), so that a door that hands no more falls due no more.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::door;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::hand::Hands;
use crate::shape::ledger::{Id, Time};
use crate::shape::seats::{Door, Hold, Holder, Live, Seat};
use crate::shape::task::Task;

/// Names the reads that the end of `live` rests on, where it is a registration: its door, and
/// what waits under its region and the door's hands.
pub fn reads(live: &Live, round: &mut Round<'_>) {
    if !registrant(&live.holder) {
        return;
    }
    if let Some(Some(_)) = round.read::<kind::Door>(live.id.clone()) {
        round.read::<kind::Under>(live.region.clone());
        round.read::<kind::Hands>(live.id.clone());
    }
}

/// Returns the hands of the door of `live`, a registration whose end the step records, with its
/// queue emptied, where it queued a task: a door that hands no more keeps no queue, and falls due
/// no more but where a hand it made is outstanding.
///
/// # Errors
///
/// [`Stop::Ask`] where the door or its hands are not known.
pub fn emptied(live: &Live, round: &mut Round<'_>) -> Result<Option<(Id, Hands)>, Stop> {
    if !registrant(&live.holder) || round.need::<kind::Door>(live.id.clone())?.is_none() {
        return Ok(None);
    }
    let mut hands = round.need::<kind::Hands>(live.id.clone())?.clone();
    if hands.queue.is_empty() {
        return Ok(None);
    }
    hands.queue.clear();
    Ok(Some((live.id.clone(), hands)))
}

/// Returns each task waiting under the region of `live`, a registration whose end the step
/// records, that falls due otherwise now that its door has gone, at its new value; none where the
/// registration had no door. `returned` are the tasks the step returns to their seats, its own.
///
/// # Errors
///
/// [`Stop::Ask`] where the door, what waits under it, or another door that serves a seat, its
/// hands or the last hand ended at a key there, is not known.
pub fn moved(
    live: &Live,
    returned: &[Task],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<Task>, Stop> {
    if !registrant(&live.holder) || round.need::<kind::Door>(live.id.clone())?.is_none() {
        return Ok(Vec::new());
    }
    let behind: Vec<&Task> = (round.need::<kind::Under>(live.region.clone())?.iter())
        .filter(|found| !(returned.iter()).any(|back| task::id(back) == task::id(found)))
        .collect();
    named(&behind, &live.id, round)?;
    let mut moved = Vec::new();
    for found in behind {
        let next = elsewhere(task::to(found), &live.id, now, round)?;
        if task::history(found).hands.next != next {
            let mut found = found.clone();
            task::parts_mut(&mut found).1.hands.next = next;
            moved.push(found);
        }
    }
    Ok(moved)
}

/// Names what [`elsewhere`] reads for every task of `behind`, each kind of read for all of them
/// before the next kind rests on it, so that the rounds a door's end takes never grow with the keys
/// that wait behind it.
///
/// # Errors
///
/// As [`moved`].
fn named(behind: &[&Task], gone: &Id, round: &mut Round<'_>) -> Result<(), Stop> {
    for found in behind {
        round.read::<kind::Holders>(task::to(found).clone());
    }
    for found in behind {
        for live in others(round.need::<kind::Holders>(task::to(found).clone())?, gone) {
            round.read::<kind::Door>(live.id.clone());
        }
    }
    for found in behind {
        let key = task::to(found);
        if let Some((live, _)) = serving(key, gone, round)? {
            round.read::<kind::Hands>(live.id.clone());
            round.read::<kind::Keyed>((live.id.clone(), key.clone()));
        }
    }
    Ok(())
}

/// Returns when a live door at `key` other than the one of `gone` may next hand a task there,
/// where one serves it.
///
/// # Errors
///
/// As [`moved`].
fn elsewhere(
    key: &Seat,
    gone: &Id,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Time>, Stop> {
    let Some((live, other)) = serving(key, gone, round)? else {
        return Ok(None);
    };
    let hands = round.need::<kind::Hands>(live.id.clone())?;
    let last = round.need::<kind::Keyed>((live.id.clone(), key.clone()))?;
    Ok(Some(door::when(other, hands, key, last.as_ref(), now)))
}

/// Returns the first registration among `key`'s holders, but `gone`, that has a door, with it,
/// where one does.
///
/// # Errors
///
/// As [`moved`].
fn serving<'r>(
    key: &Seat,
    gone: &Id,
    round: &mut Round<'r>,
) -> Result<Option<(&'r Live, &'r Door)>, Stop> {
    for live in others(round.need::<kind::Holders>(key.clone())?, gone) {
        if let Some(door) = round.need::<kind::Door>(live.id.clone())? {
            return Ok(Some((live, door)));
        }
    }
    Ok(None)
}

/// Returns the live registrations among `holders`, but `gone`.
fn others<'r>(holders: &'r [Hold], gone: &Id) -> impl Iterator<Item = &'r Live> {
    holders.iter().filter_map(move |hold| match hold {
        Hold::Live(live) if live.id != *gone && registrant(&live.holder) => Some(live),
        Hold::Live(_) | Hold::Ended(_) => None,
    })
}

/// Whether `holder` is a principal: the hold is a registration, which alone has a door (§3.4).
const fn registrant(holder: &Holder) -> bool {
    match holder {
        Holder::Principal(_) => true,
        Holder::Seat(_) => false,
    }
}
