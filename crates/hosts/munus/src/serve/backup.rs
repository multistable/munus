// SPDX-License-Identifier: Apache-2.0
//! What copies a store for `munus backup`: the store's own backup, the port's
//! (`store::Operator::backup`), taken on a runtime of its own and written as it comes to the
//! command's file. A data directory's store is opened as it stands ([`kept::standing`]), and a
//! store on Postgres through `store.url`, as a start opens it but on one connection whose calls
//! wait for their answers as long as a restore's ([`postgres::backing`]); the anchor is never
//! opened, and nothing is written to either store. A store that cannot be read for its copy is refused as
//! the backup's own, `store_uncopied`, never as a start's refusal, whose fix moves the store.

use std::io::Write;

use cli::serve::{Backed, Head, Postgres, Stored};
use cli::{Database, Error, Uncopied, Unstarted};
use kernel::shape::ledger::{Bookmark, Space};
use store::{Operator, Sink};
use store_postgres::Connect;

use super::{kept, postgres};

/// Writes into `into` a backup of the store that `stored` names, and returns the head of each
/// space the copy holds.
///
/// # Errors
///
/// [`Error::Uncopied`] where there is no store to copy, or one at another version than this
/// program reads, or a data directory's store fails as it is read; on Postgres, what a start's
/// opening refuses otherwise, and [`Database::Refused`] where the store fails as it is read; [`Unstarted::Unrun`] where no
/// runtime could be started, a fault of the program. Where `into` fails, the store's backup
/// answers that it is unavailable, and the command, which knows its own file, says why.
pub fn copied(stored: Stored<'_>, into: &mut (dyn Write + Send)) -> Result<Backed, Error> {
    copied_through(stored, into, postgres::backing)
}

/// Writes into `into` a backup of the store that `stored` names, as [`copied`] does, a store on
/// Postgres connected to as `to` says from its settings.
///
/// # Errors
///
/// As [`copied`] fails, and as `to` does.
fn copied_through(
    stored: Stored<'_>,
    into: &mut (dyn Write + Send),
    to: fn(&Postgres) -> Result<Connect, Error>,
) -> Result<Backed, Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    let mut sink = Into(into);
    let heads = match stored {
        Stored::Directory(directory) => {
            let store = kept::standing(directory)?;
            runtime
                .block_on(store.backup(&mut sink))
                .map_err(|_| Error::Uncopied(Some(Uncopied::Unreadable)))?
        }
        Stored::Postgres(settings) => runtime.block_on(async {
            let to = to(settings)?;
            let store = (postgres::operated(settings, &to).await).map_err(uncopied)?;
            store.backup(&mut sink).await.map_err(|failed| {
                Error::Database(Database::Refused(format!(
                    "the store could not be copied: {failed}"
                )))
            })
        })?,
    };
    Ok(Backed {
        heads: heads.into_iter().map(head).collect(),
    })
}

/// Returns the backup's own error for what a start's opening of a store on Postgres refused: no
/// store, one at an older version, or one a later release wrote; any other as it is.
fn uncopied(error: Error) -> Error {
    if let Error::Database(Database::Unmigrated { holds, .. }) = &error {
        let why = if holds.is_some() {
            Uncopied::Behind
        } else {
            Uncopied::Absent
        };
        return Error::Uncopied(Some(why));
    }
    if let Error::Ahead(_) = &error {
        return Error::Uncopied(Some(Uncopied::Ahead));
    }
    error
}

/// Returns the head of `space` at `bookmark`, as the command says it.
fn head((space, bookmark): (Space, Bookmark)) -> Head {
    Head {
        space: space.0.0,
        generation: bookmark.generation.0,
        revision: bookmark.revision.0,
    }
}

/// The command's file, as a sink the store's backup writes each chunk to, whole.
struct Into<'a>(&'a mut (dyn Write + Send));

impl Sink for Into<'_> {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), store::Error>> + Send {
        let written = self
            .0
            .write_all(chunk)
            .map_err(|_| store::Error::Unavailable);
        async move { written }
    }
}

#[cfg(test)]
mod tests;
