// SPDX-License-Identifier: Apache-2.0
//! What the clauses judge, apart from the calls that fetch it: pure functions over what a store
//! answered, each giving what was wrong in words that a person can act on.
//!
//! A clause makes its calls and hands the answers here, so that each judgment is tested over
//! answers built by hand, with no store, and over what the fixture writes. Each judgment says
//! which read or which step it judged, and never prints more than the start of what was written.

use std::fmt::Debug;

use kernel::shape::ledger::{Bookmark, Id, Signal, Time};
use store::{Commit, Error, Moved, Read, Recorded};

use crate::fixture::{EMPTY, at, head_after, next, size};

mod due;
mod feed;
mod held;
mod kills;
mod regions;
mod words;

pub(crate) use due::due;
pub(crate) use feed::{ended, fed, page, too_old};
pub(crate) use held::{Held, heads, held, refused as refused_heads};
pub(crate) use kills::{enough, in_order, inside, kept, last_said, not_stopped};
pub(crate) use regions::overlapping;
pub(crate) use words::{about, bytes, few, first_difference, shown};

/// Holds what a commit answered, with the step it answered, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answered {
    /// What the commit answered.
    pub(crate) answer: Result<Commit, Error>,
    /// The step it answered: its space, its era, the head it expected and its entries.
    pub(crate) step: String,
}

/// Returns what a commit answered, in words.
pub(crate) fn described(answer: &Result<Commit, Error>) -> String {
    match answer {
        Ok(Commit::Landed(at)) => format!("`Landed` at {}", shown(*at)),
        Ok(Commit::Moved(Moved::Head { now })) => {
            format!("`Moved` with the head at {}", shown(*now))
        }
        Ok(Commit::Moved(Moved::Signal { changed })) => {
            format!("`Moved` on the signals {changed:?}")
        }
        Ok(Commit::Moved(Moved::Turn { changed })) => {
            format!("`Moved` on the turns {changed:?}")
        }
        Err(error) => format!("`{}`", error.code()),
    }
}

/// Holds that a commit answered what was due, and says the step and both answers where not.
fn answered(answered: &Answered, due: &Result<Commit, Error>) -> Result<(), String> {
    if answered.answer == *due {
        Ok(())
    } else {
        Err(format!(
            "{} was answered {}, where {} was due",
            answered.step,
            described(&answered.answer),
            described(due)
        ))
    }
}

/// Holds that a commit landed, at the head given.
pub(crate) fn landed(answer: &Answered, at: Bookmark) -> Result<(), String> {
    answered(answer, &Ok(Commit::Landed(at)))
}

/// Holds that a commit found the head moved, and gave it as it is now.
pub(crate) fn moved_head(answer: &Answered, now: Bookmark) -> Result<(), String> {
    answered(answer, &Ok(Commit::Moved(Moved::Head { now })))
}

/// Holds that a commit found these signals changed, and no other, in this order.
pub(crate) fn moved_signals(answer: &Answered, changed: Vec<(Signal, Id)>) -> Result<(), String> {
    answered(answer, &Ok(Commit::Moved(Moved::Signal { changed })))
}

/// Holds that a commit found these turns moved, and no other, in this order.
pub(crate) fn moved_turns(
    answer: &Answered,
    changed: Vec<(
        Id,
        kernel::shape::ledger::Generation,
        kernel::shape::ledger::Name,
    )>,
) -> Result<(), String> {
    answered(answer, &Ok(Commit::Moved(Moved::Turn { changed })))
}

/// Holds that a commit was refused with the error given.
pub(crate) fn refused(answer: &Answered, error: Error) -> Result<(), String> {
    answered(answer, &Err(error))
}

/// Holds that two values are one, and says what they are of and both where they are not.
pub(crate) fn equal<T: PartialEq + Debug>(what: &str, found: &T, due: &T) -> Result<(), String> {
    if found == due {
        Ok(())
    } else {
        Err(format!("{what} is {found:?}, where {due:?} was due"))
    }
}

/// Holds that a read was made at the head given; `what` says which read.
pub(crate) fn head(what: &str, read: &Read, due: Bookmark) -> Result<(), String> {
    if read.head == due {
        Ok(())
    } else {
        Err(format!(
            "{what} gave the head at {}, where {} was due",
            shown(read.head),
            shown(due)
        ))
    }
}

/// Returns rows in words: each id and the start of its bytes.
fn listed(rows: &[(String, Vec<u8>)]) -> String {
    let each: Vec<String> = rows
        .iter()
        .map(|(id, written)| format!("`{id}` ({})", bytes(written)))
        .collect();
    format!("[{}]", few(&each))
}

/// Holds that a read found exactly these rows, each once, in any order; `what` says which read.
pub(crate) fn rows(what: &str, read: &Read, due: &[(&str, &[u8])]) -> Result<(), String> {
    let mut found: Vec<(String, Vec<u8>)> = read
        .rows
        .iter()
        .map(|row| (row.id.0.clone(), row.written.clone()))
        .collect();
    let mut wanted: Vec<(String, Vec<u8>)> = due
        .iter()
        .map(|(id, written)| ((*id).to_owned(), written.to_vec()))
        .collect();
    found.sort();
    wanted.sort();
    if found == wanted {
        return Ok(());
    }
    let place = found
        .iter()
        .zip(&wanted)
        .position(|(one, other)| one != other)
        .unwrap_or_else(|| found.len().min(wanted.len()));
    let within = match (found.get(place), wanted.get(place)) {
        (Some((id, one)), Some((due_id, other))) if id == due_id => first_difference(one, other)
            .map_or_else(String::new, |byte| format!(", at byte {byte} of `{id}`")),
        (Some(_) | None, Some(_) | None) => String::new(),
    };
    Err(format!(
        "{what} found {} rows {}, where {} rows {} were due; they first differ at row {place}{within}",
        found.len(),
        listed(&found),
        wanted.len(),
        listed(&wanted)
    ))
}

/// Holds that writers that raced on one head saw exactly one land at the revision after it,
/// and every other find the head moved to where that one landed; returns the head after.
pub(crate) fn one_landed(
    answers: &[Result<Commit, Error>],
    expected: Bookmark,
) -> Result<Bookmark, String> {
    let after = next(expected);
    let landed = answers
        .iter()
        .filter(|answer| **answer == Ok(Commit::Landed(after)))
        .count();
    let moved = answers
        .iter()
        .filter(|answer| **answer == Ok(Commit::Moved(Moved::Head { now: after })))
        .count();
    if landed == 1 && landed + moved == answers.len() {
        Ok(after)
    } else {
        let all: Vec<String> = answers.iter().map(described).collect();
        Err(format!(
            "writers that raced on the head at {} answered {all:?}, where one `Landed` at {} and \
             each other `Moved` with the head there was due",
            shown(expected),
            shown(after)
        ))
    }
}

/// Returns the number a row's bytes write, where they write one.
fn number(written: &[u8]) -> Option<u64> {
    std::str::from_utf8(written).ok()?.parse().ok()
}

/// Holds that a read by the workload's party saw a step whole: the facts `steps` and `size` at
/// one step, and the head at that step's end; returns the step, 0 before the first.
pub(crate) fn step_whole(read: &Read) -> Result<u64, String> {
    let fact = |name: &str| read.rows.iter().find(|row| row.id.0 == name);
    let (steps, sizes) = match (fact("steps"), fact("size"), read.rows.len()) {
        (None, None, 0) if read.head == EMPTY => return Ok(0),
        (Some(steps), Some(sizes), 2) => (number(&steps.written), number(&sizes.written)),
        (None | Some(_), None | Some(_), _) => (None, None),
    };
    match (steps, sizes) {
        (Some(k), Some(seen)) if seen == size(k) && read.head == head_after(k) => Ok(k),
        (Some(_) | None, Some(_) | None) => {
            let found: Vec<String> = read
                .rows
                .iter()
                .map(|row| format!("`{}` ({})", row.id.0, bytes(&row.written)))
                .collect();
            Err(format!(
                "a read of the workload's facts by party saw {} rows [{}] at the head at {}, which \
                 is no whole step",
                found.len(),
                few(&found),
                shown(read.head)
            ))
        }
    }
}

/// Holds that a read by the id of the first entry of workload step `k` saw it only once the
/// head stood at the end of step `k`, and not before step `k - 1` ended.
pub(crate) fn entry_seen_whole(read: &Read, k: u64) -> Result<(), String> {
    let start = head_after(k.saturating_sub(1)).revision.0;
    let end = head_after(k).revision.0;
    let at = read.head.revision.0;
    let whole = if read.rows.is_empty() {
        at <= start
    } else {
        at >= end
    };
    if whole {
        Ok(())
    } else {
        Err(format!(
            "a read by the id `s{k}e0` at the head at {} found {} rows of the first entry of step \
             {k}, which runs from revision {} to {end}",
            shown(read.head),
            read.rows.len(),
            start + 1
        ))
    }
}

/// Holds that one read found every one of `facts` rows at one value, the step it was read at,
/// and its head at that step; returns the step, 0 before the first.
pub(crate) fn one_revision(read: &Read, facts: usize) -> Result<u64, String> {
    let values: Vec<Option<u64>> = read.rows.iter().map(|row| number(&row.written)).collect();
    match values.first() {
        None if read.head == EMPTY => Ok(0),
        Some(Some(k))
            if values.len() == facts
                && values.iter().all(|value| *value == Some(*k))
                && read.head == at(1, *k) =>
        {
            Ok(*k)
        }
        None | Some(Some(_) | None) => Err(spread(read, &values, facts)),
    }
}

/// Returns what one read at one revision found in words that do not grow with what it found:
/// how many rows against how many were due, how many values from which to which, and the first
/// row off the value of the head's step.
fn spread(read: &Read, values: &[Option<u64>], facts: usize) -> String {
    let due = read.head.revision.0;
    let mut numbers: Vec<u64> = values.iter().flatten().copied().collect();
    numbers.sort_unstable();
    numbers.dedup();
    let range = match (numbers.first(), numbers.last()) {
        (Some(low), Some(high)) => format!(" from {low} to {high}"),
        (Some(_) | None, Some(_) | None) => String::new(),
    };
    let unread = values.iter().filter(|value| value.is_none()).count();
    let off = read
        .rows
        .iter()
        .zip(values)
        .find(|(_, value)| **value != Some(due))
        .map_or_else(
            || "no row is off it".to_owned(),
            |(row, value)| {
                let value = value.map_or_else(|| "no number".to_owned(), |k| k.to_string());
                format!("the first row off it is `{}` at {value}", row.id.0)
            },
        );
    format!(
        "one read of the wide facts at the head at {} found {} rows, where {facts} rows \
         at {due}, the step of that head, were due; they hold {} values{range} and {unread} rows \
         that write no number, and {off}",
        shown(read.head),
        values.len(),
        numbers.len()
    )
}

/// Holds that a chain read back whole: each entry's bytes as committed, in the order
/// committed, each naming the entry before it.
pub(crate) fn chained(committed: &[Recorded], read: &[Vec<u8>]) -> Result<(), String> {
    if committed.len() != read.len() {
        return Err(format!(
            "{} entries of the chain read back, of the {} committed",
            read.len(),
            committed.len()
        ));
    }
    let mut previous = "none".to_owned();
    for (place, (entry, written)) in committed.iter().zip(read).enumerate() {
        let name = &entry.id.0;
        if *written != entry.written {
            let byte = first_difference(written, &entry.written).unwrap_or_default();
            return Err(format!(
                "entry {place} of the chain, `{name}`, reads back as {}, where {} was committed; \
                 they first differ at byte {byte}",
                bytes(written),
                bytes(&entry.written)
            ));
        }
        let text = String::from_utf8_lossy(written);
        let link = text
            .strip_prefix("entry ")
            .and_then(|rest| rest.split_once(" after "));
        match link {
            Some((id, after)) if after == previous => id.clone_into(&mut previous),
            Some((_, after)) => {
                return Err(format!(
                    "entry {place} of the chain, `{name}`, names `{after}` as the entry before it, \
                     where `{previous}` was due"
                ));
            }
            None => {
                return Err(format!(
                    "entry {place} of the chain, `{name}`, names no entry before it: it reads {}",
                    bytes(written)
                ));
            }
        }
    }
    Ok(())
}

/// Holds that a time did not run back; `what` says where the later one was read.
pub(crate) fn never_back(what: &str, earlier: Time, later: Time) -> Result<(), String> {
    if later >= earlier {
        Ok(())
    } else {
        Err(format!(
            "the store's time ran back from {} to {} {what}",
            earlier.0, later.0
        ))
    }
}

/// Returns what a writer found of a reader beside it that made no read after a commit, however
/// long it was given: which reader, after which commit, and how many looks.
pub(crate) fn unread(reader: usize, commit: u64, looks: u64) -> String {
    format!(
        "reader {reader} beside the writer made no read after commit {commit}, in {looks} looks \
         of the writer giving way: its read did not return; if the store is right and slow, \
         raise `Factory::patience`"
    )
}

/// Returns what a writer found of a copy beside it that did not begin, however long it was
/// given: after which commit, and how many looks.
pub(crate) fn unbegun(commit: u64, looks: u64) -> String {
    format!(
        "the copy beside the writer did not begin after commit {commit}, in {looks} looks of the \
         writer giving way; if the store is right and slow, raise `Factory::patience`"
    )
}

#[cfg(test)]
mod tests;
