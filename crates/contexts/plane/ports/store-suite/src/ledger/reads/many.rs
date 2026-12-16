// SPDX-License-Identifier: Apache-2.0
//! A read by more ids than one statement of a database binds, beside the clause of reads by id.

use kernel::shape::ledger::Space;
use store::{By, Ledger};

use crate::calls::read;
use crate::fixture::id;
use crate::judge;

/// How many ids of nothing a read by ids names beside those that find something: more than one
/// statement binds in SQLite (32,766) or Postgres (65,535).
const MANY: usize = 70_000;

/// Holds that a read of [`MANY`] ids of nothing, with the five that find something among them in
/// reverse and each twice, finds the facts and the entries `due` gives, in their orders.
pub(super) async fn many_at_once<L: Ledger>(
    store: &L,
    s: &Space,
    (facts_due, entries_due): (&[Vec<u8>], &[Vec<u8>]),
) -> Result<(), String> {
    let many: Vec<_> = (0..MANY)
        .map(|n| id(&format!("nothing {n}")))
        .chain(["x", "m", "g", "f", "e"].map(id))
        .chain(["e", "f", "g", "m", "x"].map(id))
        .collect();
    let written = |read: &store::Read| -> Vec<Vec<u8>> {
        read.rows.iter().map(|row| row.written.clone()).collect()
    };
    let facts = read(store, s, By::Facts(many.clone())).await?;
    let entries = read(store, s, By::Entries(many)).await?;
    judge::equal(
        "the facts a read of more ids than one statement binds finds, in order",
        &written(&facts),
        &facts_due.to_vec(),
    )?;
    judge::equal(
        "the entries a read of more ids than one statement binds finds, in order",
        &written(&entries),
        &entries_due.to_vec(),
    )
}
