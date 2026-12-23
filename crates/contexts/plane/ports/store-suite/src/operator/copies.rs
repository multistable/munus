// SPDX-License-Identifier: Apache-2.0
//! The calls a clause of the operator makes to copy a store and put a copy back, each saying what
//! the store answered in place of what it gives, and a copy taken beside a writer.

use std::sync::Arc;

use kernel::shape::ledger::{Bookmark, Space};
use store::{Era, Ledger, Operator, Sink};

use super::bytes::{Given, Kept, Overlap};
use crate::Factory;
use crate::calls::steps;
use crate::factory::answered;
use crate::judge;

/// Returns the heads a backup gave, or what the store answered in place of them.
pub(crate) async fn backup<S: Operator, K: Sink + Send>(
    store: &S,
    into: &mut K,
) -> Result<Vec<(Space, Bookmark)>, String> {
    answered("backup", store.backup(into).await)
}

/// Returns the heads a restore gave, or what the store answered in place of them.
pub(crate) async fn restore<S: Operator>(
    store: &S,
    from: &mut Given,
    era: Era,
) -> Result<Vec<(Space, Bookmark)>, String> {
    put(store, Taken::Backup, from, era).await
}

/// Returns the heads a restore of a backup, or an import of an export, gave, or what the store
/// answered in place of them, saying how the bytes were cut.
async fn put<S: Operator>(
    store: &S,
    taken: Taken,
    from: &mut Given,
    era: Era,
) -> Result<Vec<(Space, Bookmark)>, String> {
    let how = from.how();
    let (call, answer) = match taken {
        Taken::Backup => ("restore", store.restore(from, era).await),
        Taken::Export => ("import", store.import(from, era).await),
    };
    answer.map_err(|error| format!("`{call}` of bytes {how} answered `{}`", error.code()))
}

/// Returns the heads an export gave, or what the store answered in place of them.
pub(crate) async fn export<S: Operator, K: Sink + Send>(
    store: &S,
    into: &mut K,
) -> Result<Vec<(Space, Bookmark)>, String> {
    answered("export", store.export(into).await)
}

/// Returns the heads an import gave, or what the store answered in place of them.
pub(crate) async fn import<S: Operator>(
    store: &S,
    from: &mut Given,
    era: Era,
) -> Result<Vec<(Space, Bookmark)>, String> {
    put(store, Taken::Export, from, era).await
}

/// Names what a clause takes of a store beside a writer: a backup or an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// A backup.
    Backup,
    /// An export.
    Export,
}

/// Commits sixty workload steps on `writer`, through [`Factory::apart`], and takes a backup or
/// an export on `other` that overlaps at least one of its commits: once ten have landed, the
/// writer waits until the copy has begun, and the copy's first chunk waits until the writer has
/// committed once more. Each wait is bounded by the factory's patience. Returns the heads the
/// copy gave and its bytes, once the writer has ended.
pub(crate) async fn taken_beside_a_writer<F: Factory>(
    factory: &F,
    (writer, other): (F::Opened, &F::Opened),
    (a, era): (&Space, Era),
    taken: Taken,
) -> Result<(Vec<(Space, Bookmark)>, Kept), String>
where
    F::Opened: Ledger + Operator,
{
    const STEPS: u64 = 60;
    const BEGIN: u64 = 10;
    let (overlap, patience) = (Arc::new(Overlap::default()), factory.patience());
    let (writing, written) = (Arc::clone(&overlap), a.clone());
    let wrote = factory.apart(async move {
        let mut wrote = Ok(());
        for k in 1..=STEPS {
            wrote = steps(&writer, &written, era, k, k).await.map(drop);
            if wrote.is_err() {
                break;
            }
            writing.committed();
            if k == BEGIN && !writing.begun_within(patience).await {
                wrote = Err(judge::unbegun(BEGIN, patience));
                break;
            }
        }
        writing.end();
        wrote
    });
    overlap.committed_within(BEGIN, patience).await;
    overlap.begin();
    let mut kept = Kept::holding(Arc::clone(&overlap), patience);
    let heads = match taken {
        Taken::Backup => backup(other, &mut kept).await,
        Taken::Export => export(other, &mut kept).await,
    };
    wrote.await?;
    Ok((heads?, kept))
}
