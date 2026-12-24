// SPDX-License-Identifier: Apache-2.0
//! What a start asks of the system in its data directory, as one value, [`Disk`]: each call that
//! keeps or opens the store and the anchor there, so that a test answers any one as a full volume
//! would. Each step answers what failed as the system or the crate it calls names it: a full
//! volume, a file of a later version, or another cause; none is learnt any other way.

use std::fs::File as Opened;
use std::io;
use std::path::Path;

use anchor_file::FileAnchor;
use cli::{Ahead, AheadOf};
use store::Anchor;
use store_embedded::File;

use super::super::clock::Hands;
use super::{Locked, Place};

/// Why a step that makes or opens the store or the anchor failed, as the crate it calls names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// The volume, or this user's quota on it, has no room for what the step writes.
    Full,
    /// The file is at another version or format than the one this program reads, and not a
    /// later release's.
    Version,
    /// The file is at a version a later release wrote: what it is, the version it is at and the
    /// newest this program reads.
    Ahead(Ahead),
    /// Any other cause the crate names: a file it cannot read, a setting not taken, a store or an
    /// anchor it could not reach.
    Other,
}

/// What a start asks of the system in its data directory: one call for each step of keeping or
/// opening its store and its anchor there.
pub trait Disk {
    /// The anchor that it makes and opens.
    type Anchor: Anchor + Send + Sync + 'static;

    /// Opens and locks the token's file at `token`, whose lock lasts while the value stands.
    ///
    /// # Errors
    ///
    /// What the system said where the file could not be opened or locked.
    fn lock(&self, token: &Path) -> io::Result<Locked>;

    /// Opens and locks the token's file at `token` without waiting, as `munus restore` takes it:
    /// none where another holds its lock.
    ///
    /// # Errors
    ///
    /// What the system said where the file could not be opened or locked otherwise.
    fn try_lock(&self, token: &Path) -> io::Result<Option<Locked>>;

    /// Returns whether anything is at `path`.
    ///
    /// # Errors
    ///
    /// What the system said where it could not tell.
    fn holds(&self, path: &Path) -> io::Result<bool>;

    /// Opens the anchor made before at `path`.
    ///
    /// # Errors
    ///
    /// Why it could not be opened, as the anchor's crate names it.
    fn anchor_at(&self, path: &Path) -> Result<Self::Anchor, Unopened>;

    /// Makes the anchor at `path`, a write.
    ///
    /// # Errors
    ///
    /// Why it could not be made, as the anchor's crate names it.
    fn anchor_made(&self, path: &Path) -> Result<Self::Anchor, Unopened>;

    /// Removes the file at `path`, what a draft cut short left.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be removed.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Makes a new ledger at `path`, on `hands`, a write.
    ///
    /// # Errors
    ///
    /// Why it could not be made, as the store's crate names it.
    fn ledger_made(&self, path: &Path, hands: &Hands) -> Result<(), Unopened>;

    /// Moves the file at `from` to `to`, a write of the directory.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be moved.
    fn moved(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Has the directory at `directory` flushed, a write.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be flushed.
    fn flushed(&self, directory: &Path) -> io::Result<()>;

    /// Opens the ledger at `path`, on `hands`, which writes its log beside it.
    ///
    /// # Errors
    ///
    /// Why it could not be opened, as the store's crate names it.
    fn ledger_at(&self, path: &Path, hands: Hands) -> Result<Place, Unopened>;

    /// Opens the ledger at `path`, on `hands`, as it stands, for a copy or a restore: its content
    /// and its version are never moved, so a ledger at any other version is refused.
    ///
    /// # Errors
    ///
    /// Why it could not be opened, as the store's crate names it.
    fn ledger_standing(&self, path: &Path, hands: Hands) -> Result<Place, Unopened>;
}

/// The system's own file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDisk;

impl Disk for SystemDisk {
    type Anchor = FileAnchor;

    fn lock(&self, token: &Path) -> io::Result<Locked> {
        let file = Opened::open(token)?;
        file.lock()?;
        Ok(Locked(Some(file)))
    }

    fn try_lock(&self, token: &Path) -> io::Result<Option<Locked>> {
        let file = Opened::open(token)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Locked(Some(file)))),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(error),
        }
    }

    fn holds(&self, path: &Path) -> io::Result<bool> {
        path.try_exists()
    }

    fn anchor_at(&self, path: &Path) -> Result<FileAnchor, Unopened> {
        FileAnchor::at(path).map_err(|unopened| anchored(&unopened))
    }

    fn anchor_made(&self, path: &Path) -> Result<FileAnchor, Unopened> {
        FileAnchor::new(path).map_err(|unopened| anchored(&unopened))
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn ledger_made(&self, path: &Path, hands: &Hands) -> Result<(), Unopened> {
        File::new(path, hands.clone())
            .map(drop)
            .map_err(|unopened| stored(&unopened))
    }

    fn moved(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn flushed(&self, directory: &Path) -> io::Result<()> {
        Opened::open(directory)?.sync_all()
    }

    fn ledger_at(&self, path: &Path, hands: Hands) -> Result<Place, Unopened> {
        File::at(path, hands)
            .map(Place::File)
            .map_err(|unopened| stored(&unopened))
    }

    fn ledger_standing(&self, path: &Path, hands: Hands) -> Result<Place, Unopened> {
        File::standing(path, hands)
            .map(Place::File)
            .map_err(|unopened| stored(&unopened))
    }
}

/// Returns why the anchor's file was not made or opened, as its crate names it.
pub(super) const fn anchored(unopened: &anchor_file::Unopened) -> Unopened {
    match unopened {
        anchor_file::Unopened::Full
        | anchor_file::Unopened::Anchor(store::Error::Unusable(store::Cause::Full(_))) => {
            Unopened::Full
        }
        anchor_file::Unopened::Version { holds, reads } if *holds > *reads => {
            Unopened::Ahead(Ahead {
                of: AheadOf::Anchor,
                holds: Some(*holds),
                reads: *reads,
            })
        }
        anchor_file::Unopened::Version { .. } => Unopened::Version,
        anchor_file::Unopened::Anchor(_) => Unopened::Other,
    }
}

/// Returns why the store's file was not made or opened, as its crate names it.
pub(super) fn stored(unopened: &store_embedded::Unopened) -> Unopened {
    match unopened {
        store_embedded::Unopened::Full
        | store_embedded::Unopened::Store(store::Error::Unusable(store::Cause::Full(_))) => {
            Unopened::Full
        }
        store_embedded::Unopened::Version { holds, reads } if *holds > *reads => Unopened::Ahead(
            super::super::postgres::ahead(AheadOf::Schema, *holds, *reads),
        ),
        store_embedded::Unopened::Version { .. } => Unopened::Version,
        store_embedded::Unopened::Setting { .. } | store_embedded::Unopened::Store(_) => {
            Unopened::Other
        }
    }
}
