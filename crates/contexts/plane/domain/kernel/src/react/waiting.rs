// SPDX-License-Identifier: Apache-2.0
//! What waits under a door (§8.2, step 10; §8.4): once a pass has moved a door's hands, or looked to
//! hand at it, the first task waiting at each key under its registration's region, in the order of
//! the key's head, falls due when that door may next hand it, as `seats::door::when` says; each
//! behind it at its key falls due at its own clock alone, until it is first there (§8.4, rule 4:
//! a key's tasks are handed one at a time, in the order of its head). The first at a key with a
//! hand outstanding falls due at that hand's run-out, a reply ending it sooner; one blocked by the
//! door's hands at once, at the first of their run-outs; one at a key that waits to be tried again,
//! at its next attempt; and one at a key where the door said `gone`, at its own clock alone. So no
//! blocked task falls due before what can unblock it, and a hand moves only the first task of the
//! keys it frees or fills, not every task that waits behind it. The tasks are found by one read for each door, by overlap of regions, and
//! each read is asked of every door at once, a round for each kind of read: the doors and their
//! registrations, then their hands and what waits under them, then the last hand at each key; so a
//! pass's rounds do not grow with the doors it touches.

use alloc::vec::Vec;

use crate::doors::reply::{firsts, heads};
use crate::react::doors::Rung;
use crate::saying::task;
use crate::seats::door;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::seats::Hold;
use crate::shape::task::Task;

/// Returns `rung` with each task waiting under each door it touched due when that door may next
/// hand it, where that has changed, as the steps before left it.
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its registration, what waits under it, its hands or the last hand
/// at a key is not known.
pub fn rekeyed(mut rung: Rung, round: &mut Round<'_>) -> Result<Rung, Stop> {
    let now = rung.now();
    let touched = rung.touched();
    for registration in &touched {
        round.read::<kind::Door>(registration.clone());
        round.read::<kind::Hold>(registration.clone());
    }
    let mut served = Vec::new();
    for registration in touched {
        let Some(door) = round.need::<kind::Door>(registration.clone())?.clone() else {
            continue;
        };
        match round.need::<kind::Hold>(registration.clone())? {
            Some(Hold::Live(live)) => served.push((registration, door, live.region.clone())),
            Some(Hold::Ended(_)) | None => {}
        }
    }
    for (registration, _, region) in &served {
        rung.read_hands(registration, round);
        round.read::<kind::Under>(region.clone());
    }
    let mut keyed = Vec::new();
    for (registration, door, region) in served {
        let hands = rung.hands_of(&registration, round)?;
        let waiting: Vec<Task> = (round.need::<kind::Under>(region)?.iter())
            .map(|found| rung.task(task::id(found)).unwrap_or(found).clone())
            .filter(|found| task::position(found) == task::Position::Waiting)
            .collect();
        for found in &waiting {
            round.read::<kind::Keyed>((registration.clone(), task::to(found).clone()));
        }
        heads(&waiting, round);
        keyed.push((registration, door, hands, waiting));
    }
    for (registration, door, hands, waiting) in keyed {
        let firsts = firsts(&waiting, round)?;
        for mut found in waiting {
            let key = task::to(&found).clone();
            let when = if firsts.contains(task::id(&found)) {
                let last = rung.last(&registration, &key, round)?;
                door::when(&door, &hands, &key, last.as_ref(), now)
            } else {
                None
            };
            if task::history(&found).hands.next != when {
                task::parts_mut(&mut found).1.hands.next = when;
                rung.moved(found);
            }
        }
    }
    Ok(rung)
}
