// SPDX-License-Identifier: Apache-2.0
//! Step 4 of a pass (§8.2): the deadlines of tasks, after the ends of holds, in the order of the
//! revisions that made them, as an act records a task's end at its deadline on its way
//! (`admit::task::fallen::expire`). A task is made by the entry under its source's act whose
//! effects name it, and two that one entry made follow the order of its effects (§1.1, §1.2). A
//! task a hold's end returned in the same pass expires as that end left it.

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::task::fallen::expire;
use crate::saying::joined::{self, Clock};
use crate::saying::{ending, task};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Time};
use crate::shape::task::Task;

/// The words of a gated act whose expiry has come, which a pass has not built.
pub const EXPIRY: &str = "the expiry of a gated act (§5; §8.2, step 2)";

/// The words of a set whose deadline has come, which a pass has not built.
pub const SETS: &str =
    "the deadline of a set, and the end of a copy under it (§4.7; §8.2, steps 5 and 6)";

/// The words of a question whose time to reply has come, which a pass has not built.
const QUESTION: &str = "a question whose time to reply has come: `unanswered` served to the \
                        task's address, and its clock run again from that time (§5; §8.2, step 3)";

/// The words of a task gated at a cap, which a pass has not built.
const GATED: &str = "the start of a task gated at a cap, wherever a place is free (§6.7; §8.2, \
                     step 7)";

/// Names the reads that the end of `found` at its deadline rests on: the entries under the act
/// that made it, which order it, and the budget it carries on each meter.
pub fn reads(found: &Task, round: &mut Round<'_>) {
    round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    for meter in ending::budgeted(found) {
        round.read::<kind::Budget>((task::id(found).clone(), meter));
    }
}

/// Stops a pass over the due tasks `owed` that would record what it has not built: a task gated
/// at a cap, which starts at step 7; a question whose time to reply has come (step 3); and a copy
/// under a line, whose deadline is its set's (steps 5 and 6).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for the first of those among `owed`.
pub fn stops(owed: &[&Task], now: Time) -> Result<(), Stop> {
    for found in owed {
        match found {
            Task::Gated(_) => return Err(not_built(GATED)),
            Task::Waiting(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {}
        }
        match joined::clock(found, now) {
            Clock::RanOut(_) => return Err(not_built(QUESTION)),
            Clock::Runs | Clock::Stopped => {}
        }
        if task::history(found).set.is_some() {
            return Err(not_built(SETS));
        }
    }
    Ok(())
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

/// The stop of a pass at what it has not built, in `words`.
pub(super) const fn not_built(words: &'static str) -> Stop {
    Stop::NotBuilt(NotBuilt(words))
}
