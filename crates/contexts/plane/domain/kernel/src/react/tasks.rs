// SPDX-License-Identifier: Apache-2.0
//! Step 4 of a pass (§8.2): the deadlines of tasks, after the ends of holds, in the order of the
//! revisions that made them, as an act records a task's end at its deadline on its way
//! (`admit::task::fallen::expire`). A task is made by the entry under its source's act whose
//! effects name it, and two that one entry made follow the order of its effects (§1.1, §1.2). A
//! task a hold's end returned in the same pass expires as that end left it, and each step after
//! reads a task as these steps left it (`stepped`).

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::task::fallen::expire;
use crate::saying::joined::{self, Clock};
use crate::saying::{ending, task};
use crate::shape::ask::{Fault, Held, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::task::Task;

/// The words of a gated act whose expiry has come, which a pass has not built.
pub const EXPIRY: &str = "the expiry of a gated act (§5; §8.2, step 2)";

/// The words of a set whose deadline has come, which a pass has not built.
pub const SETS: &str =
    "the deadline of a set, and the end of a copy under it (§4.7; §8.2, steps 5 and 6)";

/// The words of a question whose time to reply has come, which a pass has not built.
const QUESTION: &str = "a question whose time to reply has come: `unanswered` served to the \
                        task's address, and its clock run again from that time (§5; §8.2, step 3)";

/// Names the reads that the end of `found` at its deadline rests on: the entries under the act
/// that made it, which order it, and the budget it carries on each meter.
pub fn reads(found: &Task, round: &mut Round<'_>) {
    round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    for meter in ending::budgeted(found) {
        round.read::<kind::Budget>((task::id(found).clone(), meter));
    }
}

/// Returns the due tasks among `owed` whose reactions a pass has built, and holds each other in
/// `held`, in the order given: a task whose question's time to reply has come (step 3), and a copy
/// under a line, whose deadline is its set's (steps 5 and 6).
pub fn built<'t>(owed: Vec<&'t Task>, now: Time, held: &mut Vec<Held>) -> Vec<&'t Task> {
    owed.into_iter()
        .filter(|found| {
            let words = match joined::clock(found, now) {
                Clock::RanOut(_) => Some(QUESTION),
                Clock::Runs | Clock::Stopped => task::history(found).set.is_some().then_some(SETS),
            };
            words.inspect(|words| {
                held.push(Held {
                    fact: task::id(found).clone(),
                    words,
                });
            });
            words.is_none()
        })
        .collect()
}

/// Returns what fell due after `fallen` on the due tasks `owed`: each task's end at its deadline,
/// where it has come by `now`, in the order of the revisions that made them, its entries taking
/// the places after what fell due before it (§8.2, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where the entries that made a task, or what its end moves, are not known; as
/// `expire`; and [`Stop::Fault`] for a task that no entry under its source's act made.
pub fn expired(
    owed: &[&Task],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let mut placed = Vec::with_capacity(owed.len());
    for found in owed {
        placed.push((made(found, round)?, *found));
    }
    placed.sort_by_key(|(place, _)| *place);
    for (_, found) in placed {
        let found = fallen.task(task::id(found)).unwrap_or(found).clone();
        (_, fallen) = expire(found, fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns where `found` was made: the place of the entry under its source's act whose effects
/// name it, and its place among those effects (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the entries are not known; [`Stop::Fault`] where none names it.
pub fn made(found: &Task, round: &mut Round<'_>) -> Result<(Bookmark, usize), Stop> {
    let id = task::id(found);
    let entries = round.need::<kind::Entries>(task::envelope(found).source.act.clone())?;
    entries
        .iter()
        .find_map(|entry| {
            let place = entry.effects.iter().position(|effect| effect.fact == *id)?;
            Some((
                Bookmark {
                    generation: entry.generation,
                    revision: entry.revision,
                },
                place,
            ))
        })
        .ok_or(Stop::Fault(Fault(
            "a task that no entry under its source's act made",
        )))
}

/// Returns the task `id` as the steps before this one left it, where they moved it: a hold's end
/// returned it, or its deadline closed it.
pub(super) fn stepped<'f>(fallen: &'f Fallen, id: &Id) -> Option<&'f Task> {
    let expired = (fallen.expired.iter())
        .rev()
        .filter_map(task::of)
        .find(|found| task::id(found) == id);
    expired.or_else(|| fallen.task(id))
}
