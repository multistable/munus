// SPDX-License-Identifier: Apache-2.0
//! Where a server keeps its store and its anchor: in memory, gone when it stops; or in the data
//! directory, whose token the leaf has already kept, as the files [`LEDGER`] and [`ANCHOR`].
//!
//! A start on a directory makes or opens the two, and the space, while it holds the lock of the
//! directory's token file ([`Locked`]), so that starts that race on one directory make each once. The anchor is made first, and
//! never again beside a ledger, since an anchor made anew would hide a restore that brought an old
//! store back. A ledger is made only beside an anchor that holds nothing yet: as a draft, moved
//! into place once whole, so that a start killed at any step leaves a ledger whole or none, and
//! the next start removes the draft and makes it again.
//!
//! Every step there goes through one value, [`Disk`], and fails as what it calls names it: a full
//! volume or quota is [`Unstarted::Full`], as the system says it of a file this module moves or
//! flushes, and as the store's and the anchor's crates say it of what they make or open; a file at
//! another version is [`Unstarted::Version`]; anything else [`Unstarted::Unopened`]. The start's
//! own token is the command tree's, which names a full volume too.

mod disk;

use std::fs::File as Opened;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use cli::serve::{Recorded, Storage};
use cli::{Behind, Database, Error, Uncopied, Unstarted};
pub use disk::{Disk, SystemDisk, Unopened};
use kernel::admit::MADE;
use kernel::shape::ledger::{Fact, Name, Space};
use machine::Found;
use store::{Advance, Anchor, Anchored, Count, MemoryAnchor};
use store_embedded::{Embedded, File, Memory};

use super::clock::Hands;

/// The data directory's file that holds the store.
pub const LEDGER: &str = "ledger";

/// The data directory's file that holds the anchor.
pub const ANCHOR: &str = "anchor";

/// Where a ledger is made before it is moved to [`LEDGER`].
const DRAFT: &str = "ledger.draft";

/// What SQLite keeps beside a database's file, which a draft's leaves behind when it is cut short.
const BESIDE: [&str; 2] = ["-wal", "-shm"];

/// Where the store is kept: in memory, or on a file.
#[derive(Debug)]
pub enum Place {
    /// In memory: one place, whoever holds it.
    Memory(Arc<Memory<Hands>>),
    /// On the file [`LEDGER`] of the data directory.
    File(File<Hands>),
}

impl Place {
    /// Returns a handle on the store, a connection of its own.
    pub fn open(&self) -> Result<Embedded<Hands>, store::Error> {
        match self {
            Self::Memory(memory) => memory.open(),
            Self::File(file) => file.open(),
        }
    }
}

/// Returns a store in memory on `hands`, under `name`, and an anchor in memory. SQLite shares a
/// store in memory among every connection that names it, and a name holds one store while it
/// stands, so each store a process holds at once has a name of its own.
///
/// # Errors
///
/// [`Unstarted::Unrun`] where SQLite cannot hold a store in memory, or `name` holds one.
pub fn memory(name: &str, hands: Hands) -> Result<(Place, MemoryAnchor), Error> {
    let memory = Memory::new(name, hands).map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    Ok((Place::Memory(Arc::new(memory)), MemoryAnchor::new()))
}

/// Moves `anchor`, of a server of `space` kept in memory and started at `now` since the epoch, to
/// where it makes its ids from: each kind's count at `now` in microseconds, which no server at its
/// address started before it has reached, unless the clock was set back between them; so that an id
/// kept for one of those, by a session, by an act to send again or by a front's state, names
/// nothing of this one's.
///
/// # Errors
///
/// [`Unstarted::Unrun`] where the anchor does not move.
pub async fn begun(anchor: &MemoryAnchor, space: &Space, now: Duration) -> Result<(), Error> {
    let next = u64::try_from(now.as_micros()).unwrap_or_default().max(1);
    let count = |word: &str| Count {
        space: space.clone(),
        kind: Name(word.to_owned()),
        next,
    };
    let to = Advance {
        counts: MADE.map(count).to_vec(),
        ..Advance::default()
    };
    (anchor.advance(to).await)
        .map(drop)
        .map_err(|_| Error::Unstarted(Unstarted::Unrun))
}

/// Returns why a start on `storage` does not come to listen where a step on its store failed, its
/// reason `step` where the store is kept in a data directory: in memory, a fault of the program,
/// which no directory named would clear.
pub const fn unserved(storage: &Storage, step: Unstarted) -> Unstarted {
    match storage {
        Storage::Memory => Unstarted::Unrun,
        Storage::Directory(_) | Storage::Postgres(_) => step,
    }
}

/// Returns the reason of a later step of a start on its store, the handles' opening, the time's
/// read or the space's making, that failed with `error`: a full volume or quota, as the store or the
/// anchor names it, is [`Unstarted::Full`] (P31, P33); any other failure the step's own `step`.
pub const fn stepped(error: &store::Error, step: Unstarted) -> Unstarted {
    if matches!(error, store::Error::Unusable(store::Cause::Full(_))) {
        Unstarted::Full
    } else {
        step
    }
}

/// Returns the error of a start on `storage` whose store failed with `error` as the space was read
/// or made: the database's refusal on Postgres, in the store's words; elsewhere, as the data
/// directory's step, or a fault in memory.
pub fn unmade(storage: &Storage, error: &store::Error) -> Error {
    match storage {
        Storage::Postgres(_) => Error::Database(Database::Refused(format!(
            "the store failed as the space was read or made: {error}"
        ))),
        Storage::Memory | Storage::Directory(_) => {
            Error::Unstarted(unserved(storage, stepped(error, Unstarted::Unmade)))
        }
    }
}

/// The lock of a data directory's token file, held while a start makes or opens what the
/// directory keeps, and given back when it is dropped; none where a test's disk holds no file.
#[derive(Debug)]
pub struct Locked(
    #[expect(
        dead_code,
        reason = "the file is held and never read: its lock lasts while it is open"
    )]
    pub Option<Opened>,
);

/// What a start does where the data directory beside a store on Postgres holds no anchor.
pub enum Absent {
    /// Makes one, holding nothing: the store has served nothing.
    Made,
    /// Refuses with this error, making none: the store has served, and an anchor made now would
    /// hold nothing of the revisions it issued.
    Refused(Error),
}

/// Returns the anchor kept in `directory` beside a store on Postgres, where the directory holds
/// none made or refused as `absent` says, through `disk`, with the directory's lock on its file
/// `lock`, which its caller holds until it has made the space.
///
/// # Errors
///
/// The error of [`Absent::Refused`] where the directory holds no anchor; [`Unstarted::Full`] where the anchor's making failed for a full volume or quota;
/// [`Unstarted::Version`] where it is at another version than this program reads; and otherwise
/// [`Unstarted::Unopened`], where the lock's file cannot be locked, or the anchor cannot be made
/// or opened.
pub fn anchored<D: Disk>(
    disk: &D,
    directory: &Path,
    lock: &str,
    absent: Absent,
) -> Result<(D::Anchor, Locked), Error> {
    let lock = disk.lock(&directory.join(lock)).map_err(unopened)?;
    let anchor = directory.join(ANCHOR);
    let anchor = match (disk.holds(&anchor), absent) {
        (Ok(true), _) => disk.anchor_at(&anchor).map_err(named)?,
        (Ok(false), Absent::Made) => disk.anchor_made(&anchor).map_err(named)?,
        (Ok(false), Absent::Refused(error)) => return Err(error),
        (Err(_), _) => return Err(unopened(())),
    };
    Ok((anchor, lock))
}

/// Returns the store and the anchor kept in `directory`, on `hands`, each made where the
/// directory holds neither, through `disk`, with the directory's lock on its file `lock`, which its
/// caller holds until it has made the space.
///
/// # Errors
///
/// [`Unstarted::Full`] where a step that writes there failed for a full volume or quota, as the
/// system or the crate it calls said; [`Unstarted::Version`] where the store or the anchor is at
/// another version than this program reads; and otherwise [`Unstarted::Unopened`], where the
/// token's file cannot be locked, either cannot be made or opened, a ledger is there with no
/// anchor, or an anchor that holds anything with no ledger.
pub async fn directory<D: Disk>(
    disk: &D,
    directory: &Path,
    lock: &str,
    hands: Hands,
) -> Result<(Place, D::Anchor, Locked), Error> {
    let lock = disk.lock(&directory.join(lock)).map_err(unopened)?;
    let (ledger, anchor) = (directory.join(LEDGER), directory.join(ANCHOR));
    let anchor = match (disk.holds(&anchor), disk.holds(&ledger)) {
        (Ok(true), _) => disk.anchor_at(&anchor).map_err(named)?,
        (Ok(false), Ok(false)) => disk.anchor_made(&anchor).map_err(named)?,
        (Ok(false), Ok(true)) | (Err(_), _) | (_, Err(_)) => return Err(unopened(())),
    };
    if !disk.holds(&ledger).map_err(unopened)? {
        let held = anchor.read().await.map_err(unopened)?;
        if held != Anchored::default() {
            return Err(unopened(()));
        }
        drafted(disk, directory, &hands)?;
    }
    let place = disk.ledger_at(&ledger, hands).map_err(named)?;
    Ok((place, anchor, lock))
}

/// Returns the fault of a start whose data directory's store or anchor was not opened, whatever
/// failed: what to change is the same, another directory.
fn unopened<E>(_: E) -> Error {
    Error::Unstarted(Unstarted::Unopened)
}

/// Returns the fault of a start whose step that makes or opens the store or the anchor failed,
/// as the crate it calls named it.
const fn named(unopened: Unopened) -> Error {
    Error::Unstarted(match unopened {
        Unopened::Full => Unstarted::Full,
        Unopened::Version => Unstarted::Version,
        Unopened::Ahead(ahead) => return Error::Ahead(ahead),
        Unopened::Other => Unstarted::Unopened,
    })
}

/// Returns the fault of a start whose move or flush in the data directory failed with `failure`:
/// a volume or a quota with no room, where the system said so, and otherwise a store not opened.
fn unwritten(failure: &io::Error) -> Error {
    let full = matches!(
        failure.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    );
    Error::Unstarted(if full {
        Unstarted::Full
    } else {
        Unstarted::Unopened
    })
}

/// Makes a new ledger in `directory`, on `hands`, through `disk`: as [`DRAFT`] ([`draft_made`]),
/// then moved to [`LEDGER`] once whole, and the directory flushed ([`placed`]).
///
/// # Errors
///
/// As [`directory`] fails.
pub fn drafted(disk: &impl Disk, directory: &Path, hands: &Hands) -> Result<(), Error> {
    draft_made(disk, directory, hands)?;
    placed(disk, directory)
}

/// Makes a new ledger in `directory`, on `hands`, through `disk`, at [`DRAFT`] and no further,
/// what a draft cut short left removed first: no start reads a draft, and the next draft, a
/// start's or a restore's, removes it. Returns the draft's path.
///
/// # Errors
///
/// As [`directory`] fails.
pub fn draft_made(disk: &impl Disk, directory: &Path, hands: &Hands) -> Result<PathBuf, Error> {
    let draft = directory.join(DRAFT);
    for ending in [""].into_iter().chain(BESIDE) {
        let left = directory.join(format!("{DRAFT}{ending}"));
        if disk.holds(&left).map_err(unopened)? {
            disk.remove(&left).map_err(unopened)?;
        }
    }
    disk.ledger_made(&draft, hands).map_err(named)?;
    Ok(draft)
}

/// Moves the whole draft in `directory` to [`LEDGER`] through `disk`, in one rename, and has the
/// directory flushed, so that the rename outlasts a crash: until it, no ledger stands there, and
/// after it, the draft whole. Every handle on the draft is closed first, so its log is folded
/// into its file; a log still beside it is refused, as a move without it would lose what it holds.
///
/// # Errors
///
/// [`Unstarted::Full`] where the system said the volume or the quota has no room, and otherwise
/// [`Unstarted::Unopened`].
pub fn placed(disk: &impl Disk, directory: &Path) -> Result<(), Error> {
    let draft = directory.join(DRAFT);
    if disk
        .holds(&directory.join(format!("{DRAFT}-wal")))
        .map_err(unopened)?
    {
        return Err(unopened(()));
    }
    disk.moved(&draft, &directory.join(LEDGER))
        .map_err(|failure| unwritten(&failure))?;
    disk.flushed(directory)
        .map_err(|failure| unwritten(&failure))
}

/// Returns the error of a start whose store and anchor `found` found out of step, in the space
/// `space`: `anchor_behind` or `era_behind`; none where the store stood, or a restore's reaction
/// landed.
///
/// # Errors
///
/// [`Error::Behind`], where the two are out of step.
pub fn behind(found: &Found, space: &str) -> Result<(), Error> {
    match *found {
        Found::Standing | Found::Reacted { .. } => Ok(()),
        Found::AnchorBehind { head, anchored } => Err(Error::Behind(Behind::Anchor {
            space: space.to_owned(),
            head: (head.generation.0, head.revision.0),
            anchor: (anchored.generation.0, anchored.revision.0),
        })),
        Found::EraBehind { store, anchor } => Err(Error::Behind(Behind::Era {
            store: store.0,
            anchor: anchor.0,
        })),
    }
}

/// Returns what the log says of the restore whose reaction `found` found landed, in the space
/// `space`: the generation the restore's own entry begins, its revision, and how many holds it
/// ended; none where no reaction landed.
pub fn recorded(found: &Found, space: &str) -> Option<Recorded> {
    let Found::Reacted { recorded, .. } = found else {
        return None;
    };
    let restore = recorded.due.first()?;
    let ended = (recorded.facts.iter())
        .filter(|fact| matches!(fact, Fact::Hold(_)))
        .count();
    Some(Recorded {
        space: space.to_owned(),
        generation: restore.generation.0,
        revision: restore.revision.0,
        ended: u64::try_from(ended).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
mod tests;

/// Returns a handle on the store in the data directory `directory`, opened as it stands, for a
/// copy of it: with no lock, beside any server that serves it, the anchor never opened, and
/// nothing moved forward: its content and its version are as they were. As any opening of the
/// file does, it applies a log that a stop which was not clean left beside it.
///
/// # Errors
///
/// [`Error::Uncopied`] with [`Uncopied::Absent`] where the directory holds no store, and never
/// makes one; [`Uncopied::Behind`] where its file is at a version before the one this program
/// reads; [`Uncopied::Ahead`] where a later release wrote it; [`Uncopied::Unreadable`] where it
/// cannot be opened otherwise.
pub fn standing(directory: &Path) -> Result<Embedded<Hands>, Error> {
    let uncopied = |why| Error::Uncopied(Some(why));
    let ledger = directory.join(LEDGER);
    if !ledger.is_file() {
        return Err(uncopied(Uncopied::Absent));
    }
    let place = SystemDisk
        .ledger_standing(&ledger, Hands::System)
        .map_err(|refused| {
            uncopied(match refused {
                Unopened::Ahead(_) => Uncopied::Ahead,
                Unopened::Version => Uncopied::Behind,
                Unopened::Full | Unopened::Other => Uncopied::Unreadable,
            })
        })?;
    place.open().map_err(|_| uncopied(Uncopied::Unreadable))
}
