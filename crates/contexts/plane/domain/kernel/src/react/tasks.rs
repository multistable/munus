// SPDX-License-Identifier: Apache-2.0
//! Steps 3 and 4 of a pass (§8.2), each as an act records it on its way: the clocks of questions
//! whose time to reply ran out, after the ends of holds, in the order the questions were asked
//! (`admit::task::fallen::unanswered`); and then the deadlines of tasks, in the order of the
//! revisions that made them (`admit::task::fallen::expire`). A task is made by the entry under its
//! source's act whose effects name it, and two that one entry made follow the order of its effects
//! (§1.1, §1.2). A task a hold's end returned, or whose clock runs again, in the same pass expires
//! as that left it, and each step after reads a task as these steps left it (`stepped`).

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::task::fallen::{expire, unanswered};
use crate::saying::joined::{self, Clock};
use crate::saying::{ending, task};
use crate::shape::ask::{Held, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::task::Task;

/// The words of a set whose deadline has come, which a pass has not built.
pub const SETS: &str =
    "the deadline of a set, and the end of a copy under it (§4.7; §8.2, steps 5 and 6)";

/// Names the reads that the end of `found` at its deadline rests on: the entries under the act
/// that made it, which order it, and the budget it carries on each meter.
pub fn reads(found: &Task, round: &mut Round<'_>) {
    round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    for meter in ending::budgeted(found) {
        round.read::<kind::Budget>((task::id(found).clone(), meter));
    }
}

/// Returns the due tasks among `owed` whose reactions a pass has built, and holds each other in
/// `held`, in the order given: a copy under a line, whose deadline is its set's (steps 5 and 6),
/// but for one whose question's time to reply has come, whose clock the pass runs again (step 3).
pub fn built<'t>(owed: Vec<&'t Task>, now: Time, held: &mut Vec<Held>) -> Vec<&'t Task> {
    owed.into_iter()
        .filter(|found| {
            let built = match joined::clock(found, now) {
                Clock::RanOut(_) => true,
                Clock::Runs | Clock::Stopped => task::history(found).set.is_none(),
            };
            if !built {
                held.push(Held {
                    fact: task::id(found).clone(),
                    words: SETS,
                });
            }
            built
        })
        .collect()
}

/// Returns what fell due after `fallen` on the due tasks `owed`: the clock of each question whose
/// time to reply has come by `now`, in the order they were asked (§8.2, step 3); and then each
/// task's end at its deadline, where it has come, in the order of the revisions that made them
/// (step 4), each entry taking the place after what fell due before it. A copy under a line ends at
/// its set's deadline alone, which is no step here. It names, together, the entries that made each
/// task a hold's end returned as well, which the later steps order it by.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries that made a task, or what its end moves, are not known; as
/// `expire`; and [`Stop::Fault`] for a task that no entry under its source's act made.
pub fn expired(
    owed: &[&Task],
    fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let due: Vec<Task> = (owed.iter())
        .map(|found| fallen.task(task::id(found)).unwrap_or(found).clone())
        .collect();
    for found in &fallen.returned {
        round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    }
    let mut fallen = unanswered(due.iter(), fallen, at, now);
    let mut placed = Vec::with_capacity(owed.len());
    for found in (owed.iter()).filter(|found| task::history(found).set.is_none()) {
        placed.push((made(found, round)?, *found));
    }
    placed.sort_by_key(|(place, _)| *place);
    for (_, found) in placed {
        let found = stepped(&fallen, task::id(found)).unwrap_or(found).clone();
        (_, fallen) = expire(found, fallen, at, now, round)?;
    }
    Ok(fallen)
}

pub(crate) use crate::doors::queue::made;

/// Returns the task `id` as the steps before this one left it, where they moved it: a hold's end
/// returned it, its question gone unanswered ran its clock again, or its deadline closed it.
pub(super) fn stepped<'f>(fallen: &'f Fallen, id: &Id) -> Option<&'f Task> {
    let expired = (fallen.expired.iter())
        .rev()
        .filter_map(task::of)
        .find(|found| task::id(found) == id);
    expired
        .or_else(|| fallen.running(id))
        .or_else(|| fallen.task(id))
}
