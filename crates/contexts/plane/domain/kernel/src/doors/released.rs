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
use crate::shape::seats::{Hold, Holder, Live, Seat};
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
    let waiting = round.need::<kind::Under>(live.region.clone())?.clone();
    let mut moved = Vec::new();
    for mut found in waiting {
        if returned
            .iter()
            .any(|back| task::id(back) == task::id(&found))
        {
            continue;
        }
        let key = task::to(&found).clone();
        let next = elsewhere(&key, &live.id, now, round)?;
        if task::history(&found).hands.next != next {
            task::parts_mut(&mut found).1.hands.next = next;
            moved.push(found);
        }
    }
    Ok(moved)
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
    let holders = round.need::<kind::Holders>(key.clone())?;
    for hold in holders {
        let live = match hold {
            Hold::Live(live) => live,
            Hold::Ended(_) => continue,
        };
        if live.id == *gone || !registrant(&live.holder) {
            continue;
        }
        if let Some(other) = round.need::<kind::Door>(live.id.clone())?.clone() {
            let hands = round.need::<kind::Hands>(live.id.clone())?.clone();
            let last = round.need::<kind::Keyed>((live.id.clone(), key.clone()))?;
            return Ok(door::when(&other, &hands, key, last.as_ref(), now));
        }
    }
    Ok(None)
}

/// Whether `holder` is a principal: the hold is a registration, which alone has a door (§3.4).
const fn registrant(holder: &Holder) -> bool {
    match holder {
        Holder::Principal(_) => true,
        Holder::Seat(_) => false,
    }
}
