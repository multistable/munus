// SPDX-License-Identifier: Apache-2.0
//! The form each of the kernel's keys is kept in, as text in a column: a space, an author, a
//! party, a seat, a region, a region's role, the word an item is served under, a signal, a
//! refusal's rule and a measure's group; the
//! numbers of the kernel, as a store's integer holds them, each below 2^63; and the counts of
//! refusals read back, summed by code.
//!
//! Each text is written as its length in bytes, a colon and the text, so that no text can run
//! into the next; a member of a sum is its word with its fields in brackets; a list is its count,
//! a star and its members. So two keys are kept alike only where they are one key. A store on a
//! file keeps these forms, and a change of one is a change of what the file holds, so the tests
//! below hold each to a literal.
//!
//! An author is kept as the principal and the seat it named, the scope's owner as its principal,
//! or the plane: the same principal at the same seat in another capacity, or under another chain
//! of holds, is the same author of an id (§9, clause 3). A selection is kept as how many seats it
//! holds and its digest, which freezes the seats (§2, §4.7), and not as the seats themselves.

use std::collections::BTreeMap;

use crate::Error;
use kernel::shape::ledger::{Grouped, Name, Signal, Space};
use kernel::shape::parties::{Author, Party};
use kernel::shape::rules::Scope;
use kernel::shape::seats::{Region, Seat};
use kernel::shape::turn::Item;

/// Returns the form a space is kept in: its name.
#[must_use]
pub fn space(space: &Space) -> &str {
    &space.0.0
}

/// Returns the form an author is kept in: the principal and the seat it named, the scope's
/// owner as its principal, or the plane.
#[must_use]
pub fn author(author: &Author) -> String {
    match author {
        Author::Principal {
            principal,
            seat: at,
            capacity: _,
            chain: _,
        } => format!("principal({}{})", text(&principal.0.0), seat(at)),
        Author::Owner(principal) => format!("owner({})", text(&principal.0.0)),
        Author::Plane(_) => "plane()".to_owned(),
    }
}

/// Returns the form an entry's author is kept in beside its id, with the entry's place among the
/// entries of its act that its step holds, from 0 (§9, clause 3): the author's form alone at the
/// first, as an act of one entry has always been kept, and the place after it at each later one,
/// which no author's form ends with. So an author and id is held once for each place of one act.
#[must_use]
pub fn entry_author(author: &Author, place: usize) -> String {
    match place {
        0 => self::author(author),
        later => format!("{}{later}", self::author(author)),
    }
}

/// Returns the form a party is kept in: a selection's is short at any size, and is never read
/// back into a party.
#[must_use]
pub fn party(party: &Party) -> String {
    match party {
        Party::Seat(one) => format!("seat({})", seat(one)),
        Party::Selection(selection) => format!(
            "selection({}{})",
            text(&selection.seats.len().to_string()),
            text(&selection.digest.0)
        ),
        Party::Scope(scope) => format!("scope({})", self::scope(scope)),
        Party::Plane(_) => "plane()".to_owned(),
    }
}

/// Returns the form a seat is kept in: its space, its role and its point.
#[must_use]
pub fn seat(seat: &Seat) -> String {
    format!(
        "{}{}{}",
        text(&seat.space.0.0),
        text(&seat.role.0),
        text(&seat.point.0)
    )
}

/// Returns the form a region is kept in, exactly: a seat, a prefix, an interval or every seat of
/// a role, each with its fields, so that a prefix and a seat inside it are two keys.
#[must_use]
pub fn region(region: &Region) -> String {
    match region {
        Region::Seat(one) => format!("seat({})", seat(one)),
        Region::Prefix {
            space,
            role,
            prefix,
        } => format!(
            "prefix({}{}{})",
            text(&space.0.0),
            text(&role.0),
            text(&prefix.0)
        ),
        Region::Interval {
            space,
            role,
            within,
            from,
            to,
        } => format!(
            "interval({}{}{}{}{})",
            text(&space.0.0),
            text(&role.0),
            text(&within.0),
            text(&from.to_string()),
            text(&to.to_string())
        ),
        Region::All { space, role } => format!("all({}{})", text(&space.0.0), text(&role.0)),
    }
}

/// Writes the word each item is kept under and the list of every item from one list, so that an
/// item the list lacks stops the build in both.
macro_rules! items {
    ($($item:ident => $word:literal,)*) => {
        /// Every item, in the order §4.6 lists their words.
        const ITEMS: &[Item] = &[$(Item::$item,)*];

        /// Returns the form the word of a served item is kept in: its word in §4.6.
        #[must_use]
        pub const fn item(item: Item) -> &'static str {
            match item {
                $(Item::$item => $word,)*
            }
        }
    };
}

items! {
    Task => "task",
    Joined => "joined",
    Ending => "ending",
    Crossing => "crossing",
    Aside => "aside",
    Unreached => "unreached",
    Ask => "ask",
    JudgedGate => "judged-gate",
    Unanswered => "unanswered",
    RecordBelowFloor => "record-below-floor",
    Notice => "notice",
}

/// Returns the item whose kept word is `kept`.
///
/// # Errors
///
/// [`Error::Unreadable`] when `kept` is the word of no item.
pub fn item_of(kept: &str) -> Result<Item, Error> {
    ITEMS
        .iter()
        .find(|each| item(**each) == kept)
        .copied()
        .ok_or(Error::Unreadable)
}

/// Returns the form a measure's group is kept in: its values, in their order, each a party, a
/// content's digest, what a message is about, or none, or a principal.
#[must_use]
pub fn group(values: &[Grouped]) -> String {
    let mut kept = format!("{}*", values.len());
    for value in values {
        kept.push_str(&grouped(value));
    }
    kept
}

/// Returns the form one value of a measure's group is kept in.
fn grouped(value: &Grouped) -> String {
    match value {
        Grouped::Party(one) => format!("party({})", party(one)),
        Grouped::Digest(digest) => format!("digest({})", text(&digest.0)),
        Grouped::About(Some(about)) => format!("about({})", text(&about.0)),
        Grouped::About(None) => "about()".to_owned(),
        Grouped::Principal(principal) => format!("principal({})", text(&principal.0.0)),
    }
}

/// Returns the form a signal is kept in: its word.
#[must_use]
pub const fn signal(signal: Signal) -> &'static str {
    match signal {
        Signal::Heartbeat => "heartbeat",
        Signal::Progress => "progress",
        Signal::Cursor => "cursor",
        Signal::Pull => "pull",
        Signal::Wait => "wait",
        Signal::Door => "door",
        Signal::Card => "card",
    }
}

/// Returns the form a refusal's rule is kept in: `rule(…)`, or `none()` for a refusal under no
/// rule.
#[must_use]
pub fn rule(rule: Option<&Name>) -> String {
    rule.map_or_else(
        || "none()".to_owned(),
        |named| format!("rule({})", text(&named.0)),
    )
}

/// Returns a number of the kernel as a store's integer holds it.
///
/// # Errors
///
/// [`Error::TooLarge`] when the number is not below 2^63, past what the integer holds.
pub fn number(number: u64) -> Result<i64, Error> {
    i64::try_from(number).map_err(|_| Error::TooLarge)
}

/// Returns a number of the kernel from a store's integer.
///
/// # Errors
///
/// [`Error::Unreadable`] when the integer is below zero, which no number of the kernel is.
pub fn natural(kept: i64) -> Result<u64, Error> {
    u64::try_from(kept).map_err(|_| Error::Unreadable)
}

/// Returns the counts of refusals `counts` holds, each a code with its count by one rule and one
/// author, summed by code as [`crate::Beside::refusals`] answers them, in the order of the codes' bytes; a sum past what a `u64` holds is held
/// at its most.
#[must_use]
pub fn summed(counts: impl IntoIterator<Item = (String, u64)>) -> Vec<(Name, u64)> {
    let mut by_code = BTreeMap::new();
    for (code, count) in counts {
        let sum: &mut u64 = by_code.entry(code).or_default();
        *sum = sum.saturating_add(count);
    }
    by_code
        .into_iter()
        .map(|(code, sum)| (Name(code), sum))
        .collect()
}

/// Returns the form a scope is kept in.
fn scope(scope: &Scope) -> String {
    match scope {
        Scope::Installation(installation) => format!("installation({})", text(&installation.0.0)),
        Scope::Space(space) => format!("space({})", text(&space.0.0)),
        Scope::Compartment(compartment) => format!(
            "compartment({}{})",
            text(&compartment.space.0.0),
            text(&compartment.name.0)
        ),
        Scope::Enactment(enactment) => format!(
            "enactment({}{}{})",
            text(&enactment.space.0.0),
            text(&enactment.protocol.0),
            text(&enactment.key.0)
        ),
    }
}

/// Returns the form a role is kept in, in the index by overlap: its space and its name.
#[must_use]
pub fn role(space: &Space, role: &Name) -> String {
    format!("{}{}", text(&space.0.0), text(&role.0))
}

/// Returns a text as its length in bytes, a colon and the text.
fn text(text: &str) -> String {
    format!("{}:{text}", text.len())
}

#[cfg(test)]
mod tests;
