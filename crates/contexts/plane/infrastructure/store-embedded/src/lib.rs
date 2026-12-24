// SPDX-License-Identifier: Apache-2.0
//! The embedded store: the store's port kept in SQLite, the one crate that reaches it.
//!
//! A store is kept at a place, and served through handles opened on it, each a connection of
//! its own. [`Memory`] is a place in memory: one named database of SQLite's `memdb`, which a
//! connection held for the store's life keeps. [`File`] is a place on a file, in SQLite's
//! write-ahead log with every commit flushed, which [`File::new`] makes and [`File::at`] opens
//! again, in this process or another. [`Embedded`] is a handle, and implements every group of the
//! port. The store's time is the [`Clock`] it is given, held never to run back by the latest time
//! the store gave, which the database keeps.
//!
//! Every call runs its statements at its first poll, on the thread that polls it, and answers
//! then, a commit on a file once it is flushed: SQLite's binding is synchronous, and the port is
//! not bent to it. Nothing is boxed and no runtime is named, and the store has no thread of its
//! own, so a host calls the store where blocking is allowed.
//!
//! | Module | What it holds |
//! |---|---|
//! | `handle` | a handle and its connection, what a store lacks, and the store's time |
//! | `memory` | the place in memory and its connections |
//! | `file` | the place on a file, its one opener and its connections |
//! | `schema` | the migrations, and the schema's version |
//! | `ledger` | the group of a step: the reads and the store's time |
//! | `commit` | the one write |
//! | `beside` | what takes no revision: a signal's last value, which may move a fact's due time, a refusal's count, the last time the plane could admit |
//! | `turns` | the turns a step or a pull keeps, and their reads by each key |
//! | `cover` | the index by overlap of regions: the statements that write what each fact covers and find what overlaps a region |
//! | `courier` | the due list: each fact's one due time, what falls due by a time, and a signal's move of a due time |
//! | `followers` | the feed from a cursor, and a follower's saved cursor |
//! | `operator` | the operator's group: a backup, a restore, an export and an import, and the export's format |
//! | `fault` | what a failure of SQLite answers |
//!
//! A number of the kernel is kept as SQLite's integer, so a call that names a generation, a
//! revision, a time, an era, or an interval of seats whose first or last point is not below
//! 2^63 is refused whole with [`store::Error::TooLarge`].

mod beside;
mod commit;
mod courier;
mod cover;
mod fault;
mod file;
mod followers;
mod handle;
#[cfg(test)]
mod kills;
mod ledger;
mod memory;
mod operator;
mod schema;
#[cfg(test)]
mod scratch;
mod turns;

// The form each key of the kernel is kept in is the port's, which every store shares; its modules
// reach it as `crate::keys`.
use store::kept::keys;

pub use fault::Unopened;
pub use file::File;
pub use handle::{Clock, Embedded};
pub use memory::Memory;

/// Returns the version of the schema this store reads, which its own backup at another version
/// answers beside [`store::Error::OtherFormat`].
///
/// # Examples
///
/// ```
/// assert!(munus_store_embedded::schema() > 12);
/// ```
#[must_use]
pub fn schema() -> u64 {
    u64::try_from(schema::version()).unwrap_or(0)
}
