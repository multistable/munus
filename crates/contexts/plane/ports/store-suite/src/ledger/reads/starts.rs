// SPDX-License-Identifier: Apache-2.0
//! The edges of a read by a party and the start of an id, beside the clause of reads by party: an
//! id whose next character sorts high, the same party and start in another space, and a party of
//! many facts on both sides of the range's end.

use kernel::shape::ledger::Space;
use kernel::shape::parties::{Author, Party};
use store::{By, Era, Fact, Keys, Ledger};

use crate::calls::{commit, found, read};
use crate::fixture::{EMPTY, at, entry, fact, space, step};
use crate::judge;

/// How many facts of the party sort on each side of the range's end.
const EACH_SIDE: usize = 600;

/// Returns the fact `name`, its bytes its name, named by `party`.
fn named(name: &str, party: &Party) -> Fact {
    let keys = Keys {
        parties: vec![party.clone()],
        ..Keys::default()
    };
    fact(name, name.as_bytes(), keys)
}

/// Holds the edges of a read of `party` by a start, in the space `s` at its head `on`, its third
/// step landed by `author`: a fact `m\u{10FFFF}` and one `m\u{7F}z`, whose characters after the start sort
/// high, are found by `m`; [`EACH_SIDE`] facts `m0000…` and as many `n0000…` and `l0000…`, of
/// which `m` finds exactly its own, in the order of their ids; and the same party with facts `m…`
/// in the space `other`, which a read of `s` never finds, nor one of `other` those of `s`.
pub(super) async fn edges<L: Ledger>(
    store: &L,
    (s, era, author): (&Space, Era, &Author),
    party: &Party,
) -> Result<(), String> {
    let mut facts = vec![named("m\u{10FFFF}", party), named("m\u{7F}z", party)];
    for place in 0..EACH_SIDE {
        for start in ["l", "m", "n"] {
            facts.push(named(&format!("{start}{place:04}"), party));
        }
    }
    let made = vec![entry(at(1, 3), 1, author, "c", b"c")];
    judge::landed(
        &commit(store, step(s, era, at(1, 2), made, facts)).await,
        at(1, 3),
    )?;
    let other = space("other");
    let there = vec![named("m-there", party)];
    let first = vec![entry(at(1, 1), 1, author, "a", b"a")];
    judge::landed(
        &commit(store, step(&other, era, EMPTY, first, there)).await,
        at(1, 1),
    )?;
    let by = |start: &str| By::PartyBegins {
        party: party.clone(),
        start: start.to_owned(),
    };
    let mut due: Vec<String> = (0..EACH_SIDE).map(|place| format!("m{place:04}")).collect();
    due.extend(["m\u{7F}z".to_owned(), "m\u{10FFFF}".to_owned()]);
    let ids = |read: &store::Read| -> Vec<String> {
        read.rows.iter().map(|row| row.id.0.clone()).collect()
    };
    judge::equal(
        "the facts of a party by a start, across the range's end and past a high character",
        &ids(&read(store, s, by("m")).await?),
        &due,
    )?;
    found(store, &other, by("m"), &[("m-there", b"m-there")]).await?;
    Ok(())
}
