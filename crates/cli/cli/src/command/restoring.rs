// SPDX-License-Identifier: Apache-2.0
//! What the program's composition puts a copy back through ([`Restoring`]), and the values it takes
//! and gives: whether it is asked for a plan or an apply ([`Restore`]), what it read of the store,
//! the copy and the anchor ([`Planned`]), and what it did ([`PutBack`]).
//!
//! The composition reads and writes the store and its anchor; the command makes and compares the
//! plan's digest, which it hands the composition as a check to run once the directory is locked
//! and the plan made again, before anything is written.
//!
//! With [`Migrating`] and [`Backing`] it is the whole of what the world holds of the program's
//! composition ([`Composition`]), apart from the leaf `serve`'s.

use std::path::Path;

use super::backing::{Backing, Head, Stored};
use super::migrating::Migrating;
use crate::Error;

/// What a restore is asked: a plan alone, or an apply that goes on only where the plan made again
/// passes its check.
#[derive(Clone, Copy)]
pub enum Restore<'a> {
    /// Say what the restore would do, writing nothing of the store's content or the anchor's.
    Plan,
    /// Make the plan again under the directory's lock, and restore only where it passes this
    /// check: that its digest is the one the apply names.
    Apply(&'a (dyn Fn(&Planned) -> bool + Sync)),
}

/// The store a restore replaces, as it stands: its era and the head of each space that holds an
/// entry, in the order of their spaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The store's era.
    pub era: u64,
    /// The head of each space that holds an entry.
    pub heads: Vec<Head>,
}

/// How many entries a space of the standing store holds past the copy's head in it: what the
/// restore loses there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    /// The space.
    pub space: String,
    /// How many entries it loses.
    pub entries: u64,
}

/// A value of the anchor that a restore raises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Raised {
    /// The space's generation.
    Generation,
    /// The highest revision of the space issued.
    Issued,
    /// The count of the ids of this kind made in the space.
    Count(String),
}

/// One value of the anchor that a restore raises to what the copy needs: from what the anchor
/// holds, 0 where it holds none, to the copy's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raise {
    /// The space.
    pub space: String,
    /// Which value.
    pub value: Raised,
    /// What the anchor holds.
    pub from: u64,
    /// What the copy needs.
    pub to: u64,
}

/// What a plan read: the store that stands, none where none does; the head of each space of the
/// copy; what each space of the store loses; whether an anchor stands, and each value of it the
/// restore raises; and the era the restore begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    /// The store as it stands.
    pub store: Option<Standing>,
    /// The head of each space the copy holds.
    pub copy: Vec<Head>,
    /// What each space of the standing store loses; none where no store stands.
    pub lost: Vec<Lost>,
    /// Whether an anchor stands beside the store.
    pub anchored: bool,
    /// Each value of the anchor the restore raises, in the order it raises them.
    pub raises: Vec<Raise>,
    /// The era the restore begins.
    pub begins: u64,
}

/// What an apply did: the store as it then stands, whether it made the anchor, and each value of
/// the anchor it raised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutBack {
    /// The store as the restore left it.
    pub store: Standing,
    /// Whether it made the anchor, where none stood.
    pub made: bool,
    /// Each value of the anchor it raised.
    pub raised: Vec<Raise>,
}

/// What a restore came to: a plan, an apply whose plan made again did not pass its check, which
/// wrote nothing, or an apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restored {
    /// The plan.
    Planned(Planned),
    /// The plan made again, which did not pass the apply's check: nothing was written.
    Moved(Planned),
    /// The apply.
    Applied(PutBack),
}

/// What puts a copy back in place of a store, a data directory's or one on Postgres: the program's
/// composition, as its world holds it.
pub trait Restoring: Send + Sync {
    /// Puts back `copy`, the bytes of a backup's copy, in place of the store that `stored` names,
    /// as `asked`, holding the lock of `lock`, the file a start of the same settings locks in the
    /// directory of the store or of its anchor, from before it reads the store until it is done.
    ///
    /// # Errors
    ///
    /// [`Error::Unrestored`] where the copy is no backup this store can put back, or a data
    /// directory's store or the anchor cannot be read or written, or a start holds the lock;
    /// [`Error::Database`] where a store on Postgres refuses what the restore needs of it;
    /// [`Error::Ahead`] where a later release wrote the store or its anchor; any other [`Error`]
    /// for a fault of the program.
    fn restore(
        &self,
        stored: Stored<'_>,
        lock: &Path,
        copy: &[u8],
        asked: Restore<'_>,
    ) -> Result<Restored, Error>;
}

/// The program's composition as a world holds it: what migrates a store on Postgres, what copies a
/// store, and what puts a copy back.
pub trait Composition: Migrating + Backing + Restoring {}

impl<T: Migrating + Backing + Restoring> Composition for T {}
