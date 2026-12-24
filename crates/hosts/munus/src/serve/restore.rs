// SPDX-License-Identifier: Apache-2.0
//! What puts a copy back for `munus restore`, in a data directory or on Postgres (`postgres`):
//! the plan, which reads the store, its anchor and the copy and writes nothing of the store's
//! content or the anchor's, and the apply, which makes the plan again and, where it passes the
//! command's check, puts the copy back through the store's own port (`store::Operator::restore`)
//! at a new era, bringing the anchor up to the copy. Both stores take the same steps
//! ([`Applying`]); a data directory's alone drafts a ledger where none stands.
//!
//! Every step runs under the lock that a start of the same settings takes, taken without waiting:
//! a start holds it only while it makes its space, so a restore beside one is refused
//! `store_unrestored` `locked`. Other settings may name another file to lock in the directory.
//!
//! **The anchor's rule:** a restore brings it up to the copy, making it where none stands, and
//! never lowers it. The copy needs, in each space it holds, its head's generation, its head's
//! revision as the highest issued, and the count of each kind of id it holds made; the restore
//! names only what the anchor holds less of, and never the era: an anchor at any era below the one
//! the restore begins is moved by the next start, which records the restore. **The order is the
//! design:** where the anchor holds anything, the counts and the revisions issued rise before the
//! port's restore and the generations after it, each read again just before it is raised, so that
//! a value another writer raised past the copy's is left as it is. So a restore cut short before
//! the port's restore leaves a store a start serves as before, with numbers skipped; one cut short
//! after it leaves a store every start refuses (no anchor, a space the anchor lacks, a generation
//! behind) or finds restored whole. The era the restore begins is one past the later of the
//! store's and the anchor's, read just before the port's restore: a store at an era before its
//! anchor's is refused, and one at the anchor's own is served as it stands.

mod failed;
mod needs;
mod postgres;
mod read;

use std::path::Path;

use cli::serve::{Head, PutBack, Raise, Restore, Restored, Standing, Stored};
use cli::{Error, Unrestored, Unstarted};
use kernel::shape::ledger::{Bookmark, Name, Space};
use store::{Anchor, Anchored, By, Era, Sink, Supply};
use store_embedded::Embedded;

use super::clock::Hands;
use super::kept::{self, ANCHOR, Disk, LEDGER, Locked, SystemDisk, Unopened};
use failed::{Restorable, read, unmade, unrestored, written};
use needs::{Needs, Values};
use read::Read;

/// Puts back `copy` in place of the store in `directory`, through `disk`, as `asked`, holding the
/// lock of `lock` from before it reads the store until it is done.
///
/// # Errors
///
/// [`Error::Unrestored`] where the copy is no backup this store can put back, the store or the
/// anchor cannot be read or written, or a start holds the lock; [`Error::Ahead`] where a later
/// release wrote the store or the anchor; [`Unstarted::Unrun`] where no runtime could be started.
pub fn restored<D: Disk>(
    disk: &D,
    directory: &Path,
    lock: &Path,
    copy: &[u8],
    asked: Restore<'_>,
) -> Result<Restored, Error> {
    held(disk, lock, async {
        let read = Read::of(disk, directory, copy).await?;
        match unapplied(&read, asked) {
            Some(answered) => Ok(answered),
            None => applied(Applying::drafted(disk, directory, read)?, copy)
                .await
                .map(Restored::Applied),
        }
    })
}

/// Runs `steps` to their end on a runtime of one thread, holding the lock of `lock`, taken through
/// `disk` without waiting, from before they begin until they are done.
///
/// # Errors
///
/// [`Unstarted::Unrun`] where no runtime could be started; as [`locked`] fails; and as `steps`
/// fail.
fn held<D: Disk, T>(
    disk: &D,
    lock: &Path,
    steps: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    let _held = locked(disk, lock)?;
    runtime.block_on(steps)
}

/// Returns what `asked` is answered with before anything is written: the plan `read` makes, where
/// a plan is asked; the plan made again, where it fails the apply's check; none where the apply
/// goes on.
fn unapplied<S, A>(read: &Read<S, A>, asked: Restore<'_>) -> Option<Restored> {
    let planned = read.planned();
    match asked {
        Restore::Plan => Some(Restored::Planned(planned)),
        Restore::Apply(check) if !check(&planned) => Some(Restored::Moved(planned)),
        Restore::Apply(_) => None,
    }
}

/// Returns the lock of the file `lock`, taken through `disk` without waiting: it is let go when
/// the value is dropped.
///
/// # Errors
///
/// [`Unrestored::Locked`] where another holds it; [`Unrestored::Unreadable`] where the file
/// cannot be opened or locked otherwise.
fn locked<D: Disk>(disk: &D, lock: &Path) -> Result<Locked, Error> {
    match disk.try_lock(lock) {
        Ok(Some(held)) => Ok(held),
        Ok(None) => Err(unrestored(Unrestored::Locked)),
        Err(_) => Err(unrestored(Unrestored::Unreadable)),
    }
}

impl cli::serve::Restoring for super::Composed {
    fn restore(
        &self,
        stored: Stored<'_>,
        lock: &Path,
        copy: &[u8],
        asked: Restore<'_>,
    ) -> Result<Restored, Error> {
        match stored {
            Stored::Directory(directory) => restored(&SystemDisk, directory, lock, copy, asked),
            Stored::Postgres(on) => postgres::restored(&SystemDisk, on, lock, copy, asked),
        }
    }
}

/// Returns the era a restore begins: one past the later of the store's and the anchor's.
const fn begins(store: u64, anchor: u64) -> u64 {
    let later = if store > anchor { store } else { anchor };
    later.saturating_add(1)
}

/// Puts `copy` back, each step of `applying` in turn.
///
/// # Errors
///
/// As [`restored`] fails.
async fn applied<D: Disk, S: Restorable>(
    mut applying: Applying<'_, D, S>,
    copy: &[u8],
) -> Result<PutBack, Error> {
    applying.raised_before().await?;
    applying.restored(copy).await?;
    applying.placed()?;
    applying.anchored().await
}

/// An apply between its steps, each of which a kill may follow: a draft of a ledger made beside
/// where none stood; the counts and revisions issued raised where the anchor holds anything; the
/// port's restore, into the draft where there is one; the draft moved into place; the anchor made
/// where none stood, and every value still below the copy's raised. Until the move no ledger
/// stands, so a kill before it leaves the directory as the plan found it, but for the anchor's
/// numbers raised and a draft that the next draft removes.
struct Applying<'a, D: Disk, S> {
    /// What it makes and opens the data directory's files through.
    disk: &'a D,
    /// The data directory, of the store or of its anchor.
    directory: &'a Path,
    /// The store, until the port's restore.
    store: Option<S>,
    /// Whether the store is a draft, which the port's restore lands in before it is moved into
    /// place.
    drafting: bool,
    /// The anchor, where it stood.
    anchor: Option<D::Anchor>,
    /// What the copy needs of the anchor.
    needs: Needs,
    /// The era the restore began and each space's head after it, once it has.
    restored: Option<Standing>,
    /// Each value of the anchor it raised, in the order it raised them.
    raised: Vec<Raise>,
}

impl<'a, D: Disk> Applying<'a, D, Embedded<Hands>> {
    /// Takes the store and the anchor `plan` read, or, where no ledger stands, a draft of one made
    /// in `directory` beside it, through `disk`.
    ///
    /// # Errors
    ///
    /// [`Unrestored::Full`] or [`Unrestored::Unwritten`] where the draft cannot be made, and as
    /// [`open_at`] fails.
    fn drafted(
        disk: &'a D,
        directory: &'a Path,
        mut plan: Read<Embedded<Hands>, D::Anchor>,
    ) -> Result<Self, Error> {
        if let Some((store, _)) = plan.store.take() {
            return Ok(Self::holding(disk, directory, store, plan));
        }
        let draft = kept::draft_made(disk, directory, &Hands::System);
        let draft = draft.map_err(|error| written(&error))?;
        let mut applying = Self::holding(disk, directory, open_at(disk, &draft)?, plan);
        applying.drafting = true;
        Ok(applying)
    }
}

impl<'a, D: Disk, S: Restorable> Applying<'a, D, S> {
    /// Takes `store` and the anchor `plan` read, the store's or its anchor's in `directory`,
    /// through `disk`, the store standing in its place.
    fn holding(disk: &'a D, directory: &'a Path, store: S, plan: Read<S, D::Anchor>) -> Self {
        Self {
            disk,
            directory,
            store: Some(store),
            drafting: false,
            anchor: plan.anchor.map(|(anchor, _)| anchor),
            needs: plan.needs,
            restored: None,
            raised: Vec::new(),
        }
    }

    /// Raises each count and revision issued the copy needs past what the anchor holds, where an
    /// anchor stands that holds anything: before the port's restore, so that a kill after it
    /// leaves a store served as before, with numbers skipped.
    ///
    /// # Errors
    ///
    /// As [`Needs::raised`] fails.
    async fn raised_before(&mut self) -> Result<(), Error> {
        if let Some(anchor) = &self.anchor {
            let held = anchor.read().await.map_err(|error| read(&error))?;
            if held != Anchored::default() {
                let raised = self.needs.raised(anchor, Values::Before).await?;
                self.raised.extend(raised);
            }
        }
        Ok(())
    }

    /// Puts `copy` back through the store's port, at the era one past the later of the store's and
    /// the anchor's, each read just before.
    ///
    /// # Errors
    ///
    /// As the store says ([`Restorable`]) where it does not take it or cannot be read, and
    /// [`Unrestored::Unreadable`] where the anchor cannot be read.
    async fn restored(&mut self, copy: &[u8]) -> Result<(), Error> {
        let store = self.store.take().ok_or(Error::Json)?;
        let anchored = match &self.anchor {
            Some(anchor) => anchor.read().await.map_err(|error| read(&error))?.era.0,
            None => 0,
        };
        let era = Era(begins(era(&store).await?.0, anchored));
        let heads = store.restore(&mut Bytes::of(copy), era).await;
        let heads = heads.map_err(|error| S::unwritten(&error))?;
        self.restored = Some(Standing {
            era: era.0,
            heads: heads.into_iter().map(head).collect(),
        });
        Ok(())
    }

    /// Moves the draft the port's restore landed in to the ledger's place, where there is one: in
    /// one rename once every handle on it is closed, and the directory flushed (`kept::placed`).
    ///
    /// # Errors
    ///
    /// [`Unrestored::Full`] or [`Unrestored::Unwritten`] where the move or the flush fails.
    fn placed(&self) -> Result<(), Error> {
        if self.drafting {
            kept::placed(self.disk, self.directory).map_err(|error| written(&error))?;
        }
        Ok(())
    }

    /// Makes the anchor where none stood, then raises every value it holds less of than the copy
    /// needs, the generations among them, and returns what the apply did.
    ///
    /// # Errors
    ///
    /// [`Unrestored::Full`] or [`Unrestored::Unwritten`] where the anchor cannot be made, and as
    /// [`Needs::raised`] fails.
    async fn anchored(self) -> Result<PutBack, Error> {
        let (anchor, made) = if let Some(anchor) = self.anchor {
            (anchor, false)
        } else {
            let at = self.directory.join(ANCHOR);
            (self.disk.anchor_made(&at).map_err(unmade)?, true)
        };
        let mut raised = self.raised;
        raised.extend(self.needs.raised(&anchor, Values::All).await?);
        Ok(PutBack {
            store: self.restored.ok_or(Error::Json)?,
            made,
            raised,
        })
    }
}

/// Returns a handle on the store in `directory` where a ledger stands, opened as it stands, its
/// content and version never moved; none where no ledger stands.
///
/// # Errors
///
/// [`Unrestored::Behind`] where it is at a version before the one this program reads;
/// [`Error::Ahead`] where a later release wrote it; [`Unrestored::Full`] where the volume has no
/// room for the log its opening applies; [`Unrestored::Unreadable`] otherwise.
fn standing<D: Disk>(disk: &D, directory: &Path) -> Result<Option<Embedded<Hands>>, Error> {
    let ledger = directory.join(LEDGER);
    match disk.holds(&ledger) {
        Ok(false) => Ok(None),
        Ok(true) => open_at(disk, &ledger).map(Some),
        Err(_) => Err(unrestored(Unrestored::Unreadable)),
    }
}

/// Returns a handle on the store on the file at `path`, opened as it stands.
///
/// # Errors
///
/// As [`standing`] fails.
fn open_at<D: Disk>(disk: &D, path: &Path) -> Result<Embedded<Hands>, Error> {
    let place = disk.ledger_standing(path, Hands::System);
    let place = place.map_err(|unopened| match unopened {
        Unopened::Version => unrestored(Unrestored::Behind),
        Unopened::Ahead(ahead) => Error::Ahead(ahead),
        Unopened::Full => unrestored(Unrestored::Full),
        Unopened::Other => unrestored(Unrestored::Unreadable),
    })?;
    place.open().map_err(|error| read(&error))
}

/// Returns the store's era.
///
/// # Errors
///
/// As the store says ([`Restorable`]) where it does not answer.
async fn era<S: Restorable>(store: &S) -> Result<Era, Error> {
    let any = Space(Name(String::new()));
    let seen = store.read(&any, By::Facts(Vec::new())).await;
    seen.map(|seen| seen.era).map_err(|error| S::unread(&error))
}

/// Returns the head of each space of the store that holds an entry, as a backup of it reads them,
/// the backup's bytes left unkept.
///
/// # Errors
///
/// As the store says ([`Restorable`]) where it does not answer.
async fn heads<S: Restorable>(store: &S) -> Result<Vec<Head>, Error> {
    let heads = store
        .backup(&mut Nowhere)
        .await
        .map_err(|error| S::unread(&error))?;
    Ok(heads.into_iter().map(head).collect())
}

/// Returns the head of `space` at `bookmark`, as the command says it.
fn head((space, bookmark): (Space, Bookmark)) -> Head {
    Head {
        space: space.0.0,
        generation: bookmark.generation.0,
        revision: bookmark.revision.0,
    }
}

/// The copy's bytes, which a read of the store takes once, whole.
struct Bytes<'a> {
    /// What is left to give: all of it, then none.
    left: Option<&'a [u8]>,
}

impl<'a> Bytes<'a> {
    /// Returns the bytes `copy`, to be given once.
    const fn of(copy: &'a [u8]) -> Self {
        Self { left: Some(copy) }
    }
}

impl Supply for Bytes<'_> {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, store::Error>> + Send {
        let chunk = self.left.take().map(<[u8]>::to_vec);
        std::future::ready(Ok(chunk))
    }
}

/// A sink that keeps nothing: a backup written to it gives its heads alone.
struct Nowhere;

impl Sink for Nowhere {
    fn write(&mut self, _: &[u8]) -> impl Future<Output = Result<(), store::Error>> + Send {
        std::future::ready(Ok(()))
    }
}

#[cfg(test)]
mod tests;
