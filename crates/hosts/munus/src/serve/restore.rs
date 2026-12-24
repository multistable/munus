// SPDX-License-Identifier: Apache-2.0
//! What puts a copy back for `munus restore` in a data directory: the plan, which reads the store,
//! its anchor and the copy and writes nothing of the store's content or the anchor's, and the
//! apply, which makes the plan again and, where it passes the command's check, puts the copy back
//! through the store's own port (`store::Operator::restore`) at a new era, bringing the anchor up
//! to the copy.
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

mod needs;

use std::path::Path;

use cli::serve::{Head, Lost, Planned, PutBack, Raise, Restore, Restored, Standing};
use cli::{Error, Unrestored, Unstarted};
use kernel::shape::ledger::{Bookmark, Name, Space, Time};
use store::{Anchor, Anchored, By, Era, Ledger, Operator, Sink, Supply};
use store_embedded::Embedded;

use super::clock::{self, Hands};
use super::kept::{self, ANCHOR, Disk, LEDGER, Locked, SystemDisk, Unopened};
use needs::{Needs, Values};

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
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    let _held = locked(disk, lock)?;
    runtime.block_on(async {
        let read = Read::of(disk, directory, copy).await?;
        let planned = read.planned();
        match asked {
            Restore::Plan => Ok(Restored::Planned(planned)),
            Restore::Apply(check) if !check(&planned) => Ok(Restored::Moved(planned)),
            Restore::Apply(_) => applied(disk, directory, copy, read)
                .await
                .map(Restored::Applied),
        }
    })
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
        directory: &Path,
        lock: &Path,
        copy: &[u8],
        asked: Restore<'_>,
    ) -> Result<Restored, Error> {
        restored(&SystemDisk, directory, lock, copy, asked)
    }
}

/// What a plan reads: the store where it stands, with its era and heads; the anchor where it
/// stands, with what it holds; and the copy, with what it holds, and what each space of the store
/// would lose.
struct Read<A> {
    /// The store where a ledger stands, and its era and heads.
    store: Option<(Embedded<Hands>, Standing)>,
    /// The anchor where its file stands, and what it holds.
    anchor: Option<(A, Anchored)>,
    /// What the copy needs of the anchor, and its heads.
    needs: Needs,
    /// What each space of the store would lose.
    lost: Vec<Lost>,
}

impl<A: Anchor> Read<A> {
    /// Reads the store and the anchor in `directory`, through `disk`, and `copy`, each held to
    /// what the restore takes.
    ///
    /// # Errors
    ///
    /// As [`restored`] fails.
    async fn of<D: Disk<Anchor = A>>(
        disk: &D,
        directory: &Path,
        copy: &[u8],
    ) -> Result<Self, Error> {
        let store = standing(disk, directory)?;
        let anchor_at = directory.join(ANCHOR);
        let anchor = match disk.holds(&anchor_at) {
            Ok(true) => {
                let anchor = disk.anchor_at(&anchor_at).map_err(opened)?;
                let held = anchor.read().await.map_err(|error| read(&error))?;
                Some((anchor, held))
            }
            Ok(false) => None,
            Err(_) => return Err(unrestored(Unrestored::Unreadable)),
        };
        let backed = if let Some(store) = &store {
            store.backed(&mut Bytes::of(copy)).await
        } else {
            let name = format!("restore of {}", directory.display());
            let (place, _) = kept::memory(&name, Hands::System)?;
            let memory = place.open().map_err(|error| read(&error))?;
            memory.backed(&mut Bytes::of(copy)).await
        }
        .map_err(unfit)?;
        if clock::ahead(backed.latest, clock::seconds()) {
            let Time(copy) = backed.latest;
            let now = clock::seconds();
            return Err(unrestored(Unrestored::TimeAhead { copy, now }));
        }
        let needs = Needs::of(backed);
        let (store, lost) = match store {
            Some(store) => {
                let standing = Standing {
                    era: era(&store).await?.0,
                    heads: heads(&store).await?,
                };
                let lost = needs.lost(&store, &standing.heads).await?;
                (Some((store, standing)), lost)
            }
            None => (None, Vec::new()),
        };
        Ok(Self {
            store,
            anchor,
            needs,
            lost,
        })
    }

    /// Returns the plan as the command reads it.
    fn planned(&self) -> Planned {
        let held = self.anchor.as_ref().map(|(_, held)| held.clone());
        let held = held.unwrap_or_default();
        let raises = self.needs.raising(&held, Values::All).1;
        let store_era = self.store.as_ref().map_or(0, |(_, standing)| standing.era);
        Planned {
            store: self.store.as_ref().map(|(_, standing)| standing.clone()),
            copy: self.needs.heads.clone(),
            lost: self.lost.clone(),
            anchored: self.anchor.is_some(),
            raises,
            begins: begins(store_era, held.era.0),
        }
    }
}

/// Returns the era a restore begins: one past the later of the store's and the anchor's.
const fn begins(store: u64, anchor: u64) -> u64 {
    let later = if store > anchor { store } else { anchor };
    later.saturating_add(1)
}

/// Puts the copy back as `plan` read it, each step of [`Applying`] in turn.
///
/// # Errors
///
/// As [`restored`] fails.
async fn applied<D: Disk>(
    disk: &D,
    directory: &Path,
    copy: &[u8],
    plan: Read<D::Anchor>,
) -> Result<PutBack, Error> {
    let mut applying = Applying::drafted(disk, directory, plan)?;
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
struct Applying<'a, D: Disk> {
    /// What it makes and opens the data directory's files through.
    disk: &'a D,
    /// The data directory.
    directory: &'a Path,
    /// The store, until the port's restore.
    store: Option<Embedded<Hands>>,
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

impl<'a, D: Disk> Applying<'a, D> {
    /// Takes the store and the anchor `plan` read, or, where no ledger stands, a draft of one made
    /// in `directory` beside it, through `disk`.
    ///
    /// # Errors
    ///
    /// [`Unrestored::Full`] or [`Unrestored::Unwritten`] where the draft cannot be made, and as
    /// [`open_at`] fails.
    fn drafted(disk: &'a D, directory: &'a Path, plan: Read<D::Anchor>) -> Result<Self, Error> {
        let (store, drafting) = if let Some((store, _)) = plan.store {
            (store, false)
        } else {
            let draft = kept::draft_made(disk, directory, &Hands::System);
            let draft = draft.map_err(|error| written(&error))?;
            (open_at(disk, &draft)?, true)
        };
        Ok(Self {
            disk,
            directory,
            store: Some(store),
            drafting,
            anchor: plan.anchor.map(|(anchor, _)| anchor),
            needs: plan.needs,
            restored: None,
            raised: Vec::new(),
        })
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
    /// [`Unrestored::Full`] or [`Unrestored::Unwritten`] where the store does not take it, and
    /// [`Unrestored::Unreadable`] where the store or the anchor cannot be read.
    async fn restored(&mut self, copy: &[u8]) -> Result<(), Error> {
        let store = self.store.take().ok_or(Error::Json)?;
        let anchored = match &self.anchor {
            Some(anchor) => anchor.read().await.map_err(|error| read(&error))?.era.0,
            None => 0,
        };
        let era = Era(begins(era(&store).await?.0, anchored));
        let heads = store.restore(&mut Bytes::of(copy), era).await;
        let heads = heads.map_err(|error| wrote(&error))?;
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
/// [`Unrestored::Unreadable`] where the store does not answer.
async fn era(store: &Embedded<Hands>) -> Result<Era, Error> {
    let any = Space(Name(String::new()));
    let seen = store.read(&any, By::Facts(Vec::new())).await;
    seen.map(|seen| seen.era).map_err(|error| read(&error))
}

/// Returns the head of each space of the store that holds an entry, as a backup of it reads them,
/// the backup's bytes left unkept.
///
/// # Errors
///
/// [`Unrestored::Unreadable`] where the store does not answer.
async fn heads(store: &Embedded<Hands>) -> Result<Vec<Head>, Error> {
    let heads = store
        .backup(&mut Nowhere)
        .await
        .map_err(|error| read(&error))?;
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

/// Returns the error of a restore that put back nothing, for `why`.
const fn unrestored(why: Unrestored) -> Error {
    Error::Unrestored(Some(why))
}

/// Returns the error of a restore whose read of the store or the anchor failed with `error`.
fn read(error: &store::Error) -> Error {
    unrestored(if full(error) {
        Unrestored::Full
    } else {
        Unrestored::Unreadable
    })
}

/// Returns the error of a restore whose write of the store or the anchor failed with `error`.
fn wrote(error: &store::Error) -> Error {
    unrestored(if full(error) {
        Unrestored::Full
    } else {
        Unrestored::Unwritten
    })
}

/// Returns whether `error` says the volume has no room.
const fn full(error: &store::Error) -> bool {
    matches!(error, store::Error::Unusable(store::Cause::Full(_)))
}

/// Returns the error of a copy that the store's read of a backup refused with `error`: an image of
/// another version, of another release; any other backup it does not read, of another kind.
fn unfit(error: store::Error) -> Error {
    match error {
        store::Error::OtherFormat(holds) => unrestored(Unrestored::OtherRelease {
            holds,
            reads: store_embedded::schema(),
        }),
        store::Error::Unreadable | store::Error::Incomplete(_) => unrestored(Unrestored::OtherKind),
        error @ (store::Error::NotBuilt
        | store::Error::Unavailable
        | store::Error::StaleEra
        | store::Error::EmptyStep
        | store::Error::NotNext
        | store::Error::TimeBehind
        | store::Error::IdRecorded
        | store::Error::MadeTwice
        | store::Error::NotEmpty
        | store::Error::AdvanceBehind
        | store::Error::TooLarge
        | store::Error::Unusable(_)) => read(&error),
    }
}

/// Returns the error of a restore whose opening of the anchor failed as `unopened` says.
const fn opened(unopened: Unopened) -> Error {
    match unopened {
        Unopened::Full => unrestored(Unrestored::Full),
        Unopened::Ahead(ahead) => Error::Ahead(ahead),
        Unopened::Version | Unopened::Other => unrestored(Unrestored::Unreadable),
    }
}

/// Returns the error of a restore whose making of the anchor failed as `unopened` says.
const fn unmade(unopened: Unopened) -> Error {
    match unopened {
        Unopened::Full => unrestored(Unrestored::Full),
        Unopened::Ahead(ahead) => Error::Ahead(ahead),
        Unopened::Version | Unopened::Other => unrestored(Unrestored::Unwritten),
    }
}

/// Returns the error of a restore whose drafting of a ledger failed with `error`, a start's.
fn written(error: &Error) -> Error {
    unrestored(if *error == Error::Unstarted(Unstarted::Full) {
        Unrestored::Full
    } else {
        Unrestored::Unwritten
    })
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
