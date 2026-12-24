// SPDX-License-Identifier: Apache-2.0
//! A restore of a store on Postgres: the store read and restored through `store.migrate_url`, the
//! address that names the tables' owner, whose right the restore's turning off of the entries'
//! trigger needs; its anchor and the start's lock in `store.data`. It takes the steps a data
//! directory's restore takes, but the draft: a migrated schema always holds a store, which the
//! port's restore replaces in one transaction. A failure of the store is `database_refused`;
//! `store_unrestored` speaks of the anchor's directory alone.

use std::path::Path;

use cli::Error;
use cli::serve::{Postgres, Restore, Restored};

use super::super::kept::Disk;
use super::super::postgres::restoring;
use super::read::{Read, anchor_of, backed};
use super::{Applying, applied, locked, runtime, unapplied};

/// Puts back `copy` in place of the store on Postgres that `postgres` names, its anchor in its
/// data directory, through `disk`, as `asked`, holding the lock of `lock` from before it reads the
/// store until it is done.
///
/// # Errors
///
/// [`Error::Database`] where the database refuses the store's opening, a read or the restore;
/// [`Error::Unrestored`] where the copy is no backup this store can put back, the anchor cannot be
/// read or written, or a start holds the lock; [`Error::Ahead`] where a later release wrote the
/// store or the anchor; [`Error::Unstarted`] where no runtime could be started.
pub(super) fn restored<D: Disk>(
    disk: &D,
    postgres: &Postgres,
    lock: &Path,
    copy: &[u8],
    asked: Restore<'_>,
) -> Result<Restored, Error> {
    let runtime = runtime()?;
    let _held = locked(disk, lock)?;
    runtime.block_on(async {
        let store = restoring(postgres).await?;
        let anchor = anchor_of(disk, &postgres.data).await?;
        let backed = backed(&store, copy).await?;
        let mut read = Read::read(Some(store), anchor, backed).await?;
        if let Some(answered) = unapplied(&read, asked) {
            return Ok(answered);
        }
        let (store, _) = read.store.take().ok_or(Error::Json)?;
        let applying = Applying::holding(disk, &postgres.data, store, read);
        applied(applying, copy).await.map(Restored::Applied)
    })
}
