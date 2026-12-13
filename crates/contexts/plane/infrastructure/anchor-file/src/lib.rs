// SPDX-License-Identifier: Apache-2.0
//! The anchor as a file: the store port's anchor in one file outside what a backup restores, written whole.
//!
//! [`FileAnchor`] keeps what the port's [`store::Anchor`] holds in one file, at a path its host
//! gives, which must lie outside whatever copies the store's files: the anchor cannot see where a
//! backup goes, so that is the host's to hold. The file is made once, by [`FileAnchor::new`], and
//! opened after by [`FileAnchor::at`]. Every change applies the port's rule, `Anchored::advanced`
//! or `Anchored::recorded`, to the file as it stands under a lock, and writes it whole by a new
//! file renamed over it, so that what a process's end leaves is what stood or what was answered.
//! The whole file is read and written at every call, and one lock orders every space's advances.
//!
//! The crate reaches nothing but the file system through `std`: it has no supplier.
//!
//! | Module | What it holds |
//! |---|---|
//! | `anchor` | the anchor, its making and its opening |
//! | `unopened` | why an anchor's file was not made or opened |
//! | `write` | the one write, under the lock, by a new file renamed over the old |
//! | `disk` | the calls of the file system the anchor makes, and the real ones |

mod anchor;
mod disk;
#[cfg(test)]
mod kills;
mod unopened;
mod write;

pub use anchor::FileAnchor;
pub use unopened::Unopened;
