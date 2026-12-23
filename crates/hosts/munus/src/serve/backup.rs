// SPDX-License-Identifier: Apache-2.0
//! What copies a store for `munus backup`: the store's own backup, the port's
//! (`store::Operator::backup`), taken on a runtime of its own and written as it comes to the
//! command's file. A data directory's store is opened as it stands ([`kept::standing`]), and a
//! store on Postgres as a start opens it ([`postgres::served`]); the anchor is never opened, and
//! nothing is written to either store.

use std::io::Write;

use cli::serve::{Backed, Head, Stored};
use cli::{Database, Error, Uncopied, Unstarted};
use kernel::shape::ledger::{Bookmark, Space};
use store::{Operator, Sink};

use super::{kept, postgres};

/// Writes into `into` a backup of the store that `stored` names, and returns the head of each
/// space the copy holds.
///
/// # Errors
///
/// [`Error::Uncopied`] where a data directory holds no store this program can open as it stands,
/// or the store fails as it is read; on Postgres, what a start's opening refuses, and
/// [`Database::Refused`] where the store fails as it is read; [`Unstarted::Unrun`] where no
/// runtime could be started, a fault of the program. Where `into` fails, the store's backup
/// answers that it is unavailable, and the command, which knows its own file, says why.
pub fn copied(stored: Stored<'_>, into: &mut (dyn Write + Send)) -> Result<Backed, Error> {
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
                .map_err(|_| Error::Uncopied(Some(Uncopied::Unopened)))?
        }
        Stored::Postgres(settings) => runtime.block_on(async {
            let (_place, store, _courier) = postgres::served(settings).await?;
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
