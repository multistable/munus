// SPDX-License-Identifier: Apache-2.0
//! Step 9 of a pass (§8.2): a task taken at a door and never fetched. A holder that took a task at
//! a door, as the door's `taken`, holds it until a turn of its registration fetches it; where none
//! has by the line on staying unfetched, the plane takes it back, in the order of the takes, and the
//! task is back with the plane at its seat, to be handed again (§4.4, §6.7). A bell carried no
//! content, so the take back is the door's: it counts towards neither of the task's lines.

use alloc::vec::Vec;

use crate::admit::entry::repeated;
use crate::react::doors::Rung;
use crate::saying::{custody, task};
use crate::seats::door::UNFETCHED;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::envelope::Declared;
use crate::shape::ledger::{Bookmark, Fact, Outcome, Time};
use crate::shape::machine::Reaction;
use crate::shape::task::{Changed, Custodian, Custody, Task};
use crate::shape::turn::Turn;

/// Names the reads step 9 rests on: the turns that fetched each due task a holder took at a door.
pub fn reads(due: &[Fact], round: &mut Round<'_>) {
    for found in (due.iter())
        .filter_map(task::of)
        .filter(|found| door_custody(found).is_some())
    {
        round.read::<kind::Shown>(task::id(found).clone());
    }
}

/// Returns `rung` with step 9 at its time recorded after what it holds: for each of `owed` that a holder took at a door, as the steps before left it, whose
/// line on staying unfetched has come and that no turn of its holder's registration fetched, in the
/// order of the takes, the plane's `take back`, due at the line; and the task back with the plane
/// at its seat, due to be handed again.
///
/// # Errors
///
/// [`Stop::Ask`] where the turns that fetched a task are not known; [`Stop::Fault`] where a task
/// cannot be given back.
pub fn taken_back(
    owed: &[(Task, usize)],
    mut rung: Rung,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let now = rung.now();
    let mut lapsed: Vec<(Option<Bookmark>, usize, Time, Task)> = Vec::new();
    for (found, place) in owed {
        let Some(handed) = door_custody(found).and_then(|custody| custody.milestones.handed) else {
            continue;
        };
        if come(found, now) && !fetched(found, round)? {
            let taken = task::history(found).hands.taken;
            lapsed.push((taken, *place, handed, found.clone()));
        }
    }
    lapsed.sort_by_key(|(taken, place, _, _)| (*taken, *place));
    for (_, _, handed, found) in lapsed {
        let count = (task::history(&found).formers.iter())
            .filter(|former| former.changed == Changed::TakenBack)
            .count();
        rung.record(|at, now| {
            let mut entry = repeated(
                Reaction::TakeBack,
                Declared::default(),
                (at, now),
                &[task::id(&found)],
                u32::try_from(count).unwrap_or(u32::MAX).saturating_add(1),
            );
            entry.outcome = Outcome::Applied {
                due: Time(handed.0.saturating_add(UNFETCHED.0)),
            };
            entry
        });
        rung.moved(custody::back(found, Changed::TakenBack, now).map_err(Stop::Fault)?);
    }
    Ok(rung)
}

/// Returns whether the line on staying unfetched of `found` has come by `now`, where a holder took
/// it at a door.
pub(super) fn come(found: &Task, now: Time) -> bool {
    (door_custody(found).and_then(|custody| custody.milestones.handed))
        .is_some_and(|handed| handed.0.saturating_add(UNFETCHED.0) <= now.0)
}

/// Returns the custody of `found` where a holder has it that took it at a door.
fn door_custody(found: &Task) -> Option<&Custody> {
    let custody = match found {
        Task::Taken(taken) => &taken.custody,
        Task::Working(working) => &working.custody,
        Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => return None,
    };
    custody.milestones.handed.map(|_| custody)
}

/// Returns whether a turn of the registration under which `found`'s holder took it, at the
/// incarnation it took it at, fetched it (§4.6).
///
/// # Errors
///
/// [`Stop::Ask`] where the turns that fetched it are not known.
fn fetched(found: &Task, round: &mut Round<'_>) -> Result<bool, Stop> {
    let Some(custody) = door_custody(found) else {
        return Ok(false);
    };
    let Custodian::Runtime(runtime) = &custody.custodian else {
        return Ok(false);
    };
    let shown = round.need::<kind::Shown>(task::id(found).clone())?;
    Ok(shown.iter().any(|turn| {
        let (registration, incarnation) = match turn {
            Turn::Open(open) => (&open.registration, open.incarnation),
            Turn::Ended(ended) => (&ended.registration, ended.incarnation),
        };
        *registration == custody.source && incarnation == runtime.incarnation
    }))
}
