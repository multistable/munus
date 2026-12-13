// SPDX-License-Identifier: Apache-2.0
//! What waits under a door (§8.2, step 10; §8.4): once a pass has moved a door's hands, or looked to
//! hand at it, each task waiting under its registration's region falls due when that door may next
//! hand it, as `seats::door::when` says. A task blocked at a key with a hand outstanding falls due
//! at that hand's run-out, a reply ending it sooner; one blocked by the door's hands at once, at the
//! first of their run-outs; one at a key that waits to be tried again, at its next attempt; and one
//! at a key where the door said `gone`, at its own clock alone. So no blocked task falls due before
//! what can unblock it. The tasks are found by one read for each door, by overlap of regions.

use alloc::vec::Vec;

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
    for registration in rung.touched() {
        let Some(door) = round.need::<kind::Door>(registration.clone())?.clone() else {
            continue;
        };
        let live = match round.need::<kind::Hold>(registration.clone())? {
            Some(Hold::Live(live)) => live.clone(),
            Some(Hold::Ended(_)) | None => continue,
        };
        let hands = rung.hands_of(&registration, round)?;
        let waiting: Vec<Task> = (round.need::<kind::Under>(live.region.clone())?.iter())
            .map(|found| rung.task(task::id(found)).unwrap_or(found).clone())
            .filter(|found| task::position(found) == task::Position::Waiting)
            .collect();
        for found in &waiting {
            round.read::<kind::Keyed>((registration.clone(), task::to(found).clone()));
        }
        for mut found in waiting {
            let key = task::to(&found).clone();
            let last = rung.last(&registration, &key, round)?;
            let when = door::when(&door, &hands, &key, last.as_ref(), now);
            if task::history(&found).hands.next != when {
                task::parts_mut(&mut found).1.hands.next = when;
                rung.moved(found);
            }
        }
    }
    Ok(rung)
}
