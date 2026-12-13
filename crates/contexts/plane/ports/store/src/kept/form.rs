// SPDX-License-Identifier: Apache-2.0
//! The form of a step, as every store checks it before it writes it: each number below 2^63, a
//! sum's window included; the rows each fact of a step covers; a space's head as a store keeps
//! it; and the checks of the step's own form, one at a time over the whole step, in the port's
//! order (§9, clauses 2, 3 and 9).
//!
//! A store checks the bound before any statement, and the step's form once the era, the head and
//! the signals are checked: no entry, then each entry next, then no time behind, here; then no id
//! recorded, which a store asks of what it holds and of the step itself, by [`twice`]; and last no
//! fact made twice, which a store asks of the facts it holds.

use std::collections::{BTreeMap, BTreeSet};

use kernel::shape::ledger::{Bookmark, Generation, Revision, Time, Window};

use crate::kept::cover::{self, Cover};
use crate::kept::keys::{self, natural, number};
use crate::{Error, Recorded, Step, Turn};

/// Holds each number a step names below 2^63: its era, the head it expects, each entry's
/// generation, revision and time, each guard's time, each fact's due time and the time it began
/// to count, its work's time and due time, and each turn's numbers ([`turn`]).
///
/// # Errors
///
/// [`Error::TooLarge`] when a number is not below 2^63.
pub fn bounded(step: &Step) -> Result<(), Error> {
    let named = [
        step.era.0,
        step.expected.generation.0,
        step.expected.revision.0,
    ];
    let entries = step
        .entries
        .iter()
        .flat_map(|entry| [entry.at.generation.0, entry.at.revision.0, entry.time.0]);
    let guards = step.signals.iter().map(|guard| guard.at.0);
    let dues = step
        .facts
        .iter()
        .filter_map(|fact| fact.keys.due.map(|due| due.0));
    let counts = step
        .facts
        .iter()
        .flat_map(|fact| fact.keys.counts.iter().map(|counts| counts.since.0));
    let worked = step
        .worked
        .iter()
        .flat_map(|worked| [Some(worked.at.0), worked.due.map(|due| due.0)])
        .flatten();
    for each in named
        .into_iter()
        .chain(entries)
        .chain(guards)
        .chain(dues)
        .chain(counts)
        .chain(worked)
    {
        number(each)?;
    }
    step.turns.iter().try_for_each(|over| turn(&over.turn))
}

/// Holds each number a turn names below 2^63: its incarnation, and each revision it fetched at.
///
/// # Errors
///
/// [`Error::TooLarge`] when a number is not below 2^63.
pub fn turn(turn: &Turn) -> Result<(), Error> {
    let fetched = turn.fetched.iter().map(|fetched| fetched.revision.0);
    for each in [turn.incarnation.0].into_iter().chain(fetched) {
        number(each)?;
    }
    Ok(())
}

/// Holds the time a sum is read at and each time of its window below 2^63.
///
/// # Errors
///
/// [`Error::TooLarge`] when a time is not below 2^63.
pub fn window(window: Window, now: Time) -> Result<(), Error> {
    let times = match window {
        Window::Rolling(length) => [now, length, length],
        Window::Fixed { from, to } => [now, from, to],
    };
    for time in times {
        number(time.0)?;
    }
    Ok(())
}

/// Returns the rows of each region each fact of a step covers or is found within, in the order of
/// the facts: what a read by overlap of regions finds it by. What a fact is within is no region
/// a hold began at, and a store counts only what it covers there.
///
/// # Errors
///
/// [`Error::TooLarge`] when a fact covers an interval whose first or last point is not below
/// 2^63.
pub fn regions(step: &Step) -> Result<Vec<Vec<Cover>>, Error> {
    step.facts
        .iter()
        .map(|fact| {
            let rows: Result<Vec<_>, Error> = (fact.keys.regions.iter())
                .chain(&fact.keys.within)
                .map(cover::cover)
                .collect();
            Ok(rows?.into_iter().flatten().collect())
        })
        .collect()
}

/// Holds a space's head as a store keeps it: its bookmark, and the time of its last entry, none
/// for a space with no entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    /// The bookmark of its last entry, generation 0 and revision 0 for a space with no entry.
    pub at: Bookmark,
    /// The time of its last entry.
    pub time: Option<Time>,
}

/// Returns the head a space's kept generation, revision and time say, the head of a space with
/// no entry where it has none.
///
/// # Errors
///
/// [`Error::Unreadable`] when a kept number is below zero, which no number of the kernel is.
pub fn standing(kept: Option<(i64, i64, i64)>) -> Result<Head, Error> {
    let Some((generation, revision, time)) = kept else {
        let empty = Bookmark {
            generation: Generation(0),
            revision: Revision(0),
        };
        return Ok(Head {
            at: empty,
            time: None,
        });
    };
    Ok(Head {
        at: Bookmark {
            generation: Generation(natural(generation)?),
            revision: Revision(natural(revision)?),
        },
        time: Some(Time(natural(time)?)),
    })
}

/// Checks a step's form after its head, one check at a time over the whole step: an entry, then
/// each entry next, then no time behind; and returns its last entry. Whether an id is recorded is
/// checked after these, by the store.
///
/// # Errors
///
/// [`Error::EmptyStep`], [`Error::NotNext`] and [`Error::TimeBehind`], the first that holds.
pub fn checked<'a>(step: &'a Step, now: &Head) -> Result<&'a Recorded, Error> {
    let Some(last) = step.entries.last() else {
        return Err(Error::EmptyStep);
    };
    let mut before = now.at;
    for entry in &step.entries {
        if !follows(before, entry.at) {
            return Err(Error::NotNext);
        }
        before = entry.at;
    }
    let mut time = now.time;
    for entry in &step.entries {
        if time.is_some_and(|latest| entry.time < latest) {
            return Err(Error::TimeBehind);
        }
        time = Some(entry.time);
    }
    Ok(last)
}

/// Says whether an entry at `at` follows one at `before`: in the same generation at the next
/// revision, or at a later generation and any later revision (§1.1).
#[must_use]
pub fn follows(before: Bookmark, at: Bookmark) -> bool {
    let next = before.revision.0.checked_add(1) == Some(at.revision.0);
    (at.generation == before.generation && next)
        || (at.generation > before.generation && at.revision > before.revision)
}

/// Returns each entry's place among the entries a step holds under its author and id, from 0, in
/// the step's order: the entries of one step under one author and id are one act's (§9, clause 3).
#[must_use]
pub fn places(entries: &[Recorded]) -> Vec<usize> {
    let mut seen: BTreeMap<(String, &str), usize> = BTreeMap::new();
    entries
        .iter()
        .map(|entry| {
            let held = seen
                .entry((keys::author(&entry.author), entry.id.0.as_str()))
                .or_default();
            let place = *held;
            *held = place.saturating_add(1);
            place
        })
        .collect()
}

/// Says whether an author holds one id twice among a step's entries (§9, clause 3).
#[must_use]
pub fn twice(entries: &[Recorded]) -> bool {
    let mut seen = BTreeSet::new();
    entries
        .iter()
        .any(|entry| !seen.insert((keys::author(&entry.author), entry.id.0.as_str())))
}
