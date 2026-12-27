// SPDX-License-Identifier: Apache-2.0
//! Where a task was made (§1.1): the place of the entry that opened it, by which what waits at a
//! door is ordered (§8.2; §8.4, rule 4). The entry is on the ledger ([`made`]), or is one the step
//! that asks records itself, as a message about a task whose deadline has passed opens another at
//! the key where it ends that one ([`within`]).

use crate::acts::{is_recorded_under, keyed};
use crate::saying::task;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Entry, Id};
use crate::shape::task::Task;

/// Returns where `found` was made: the place of the entry under its source's act whose effects
/// name it, and its place among those effects (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the entries are not known; [`Stop::Fault`] where none names it.
pub(crate) fn made(found: &Task, round: &mut Round<'_>) -> Result<(Bookmark, usize), Stop> {
    let id = task::id(found);
    let entries = round.need::<kind::Entries>(task::envelope(found).source.act.clone())?;
    (entries.iter().find_map(|entry| place(entry, id))).ok_or(Stop::Fault(Fault(
        "a task that no entry under its source's act made",
    )))
}

/// Returns where `found` was made, as [`made`], by one of `own`, the entries of the step that asks,
/// where the step opens it: the one recorded under its source's act, by its author and its id, for
/// another author's entry may have the same id (§9, clause 3).
///
/// # Errors
///
/// As [`made`].
pub(crate) fn within(
    own: &[Entry],
    found: &Task,
    round: &mut Round<'_>,
) -> Result<(Bookmark, usize), Stop> {
    let source = &task::envelope(found).source;
    let opened = keyed(&source.author, &source.act).and_then(|key| {
        (own.iter().filter(|entry| is_recorded_under(entry, &key)))
            .find_map(|entry| place(entry, task::id(found)))
    });
    match opened {
        Some(place) => Ok(place),
        None => made(found, round),
    }
}

/// Returns the place of `entry` and that of `id` among its effects, where it names it.
fn place(entry: &Entry, id: &Id) -> Option<(Bookmark, usize)> {
    let effect = entry.effects.iter().position(|effect| effect.fact == *id)?;
    let at = Bookmark {
        generation: entry.generation,
        revision: entry.revision,
    };
    Some((at, effect))
}
