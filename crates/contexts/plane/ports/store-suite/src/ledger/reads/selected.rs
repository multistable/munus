// SPDX-License-Identifier: Apache-2.0
//! A read by a selection of many seats, beside the clause of reads by party: the party a send to
//! a list names is kept whole, whatever its size, and found by itself alone.

use kernel::shape::ledger::{Digest, Space};
use kernel::shape::parties::{Author, Party, Selection};
use store::{By, Era, Keys, Ledger};

use crate::calls::{commit, found};
use crate::fixture::{at, entry, fact, seat, step};
use crate::judge;

/// How many seats the selection names: a send to a list of a thousand addresses.
const SEATS: u64 = 1_000;

/// Returns a selection of [`SEATS`] seats under `deals/`, each at a point that no other repeats
/// and that no store can shorten much, as the addresses of real records are, drawn from `seed`;
/// frozen by the digest whose text is `digest` after its algorithm's name, 64 times.
fn selection(seed: u64, digest: char) -> Party {
    let mut state = seed;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let seats = (0..SEATS)
        .map(|_| seat(&format!("deals/{:016x}{:016x}", next(), next())))
        .collect();
    Party::Selection(Selection {
        seats,
        digest: Digest(format!("sha256:{}", digest.to_string().repeat(64))),
    })
}

/// Holds that a fact whose envelope names a selection of [`SEATS`] seats lands in the space `s`,
/// as its fourth step by `author`, and that a read by that selection finds it, and a read by
/// another selection of as many seats, under another digest, finds nothing.
pub(super) async fn many_seats<L: Ledger>(
    store: &L,
    (s, era, author): (&Space, Era, &Author),
) -> Result<(), String> {
    let listed = selection(0x9e37_79b9_7f4a_7c15, 'a');
    let other = selection(0x2545_f491_4f6c_dd1d, 'b');
    let keys = Keys {
        parties: vec![listed.clone()],
        ..Keys::default()
    };
    let made = vec![entry(at(1, 4), 1, author, "d", b"d")];
    let named = vec![fact("listed", b"listed", keys)];
    judge::landed(
        &commit(store, step(s, era, at(1, 3), made, named)).await,
        at(1, 4),
    )?;
    found(store, s, By::Party(listed), &[("listed", b"listed")]).await?;
    found(store, s, By::Party(other), &[]).await?;
    Ok(())
}
