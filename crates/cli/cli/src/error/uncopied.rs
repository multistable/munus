// SPDX-License-Identifier: Apache-2.0
//! Why `munus backup` wrote no copy, each with the change that clears it.

use std::fmt;

use wire::{Refusal, Text};

/// Why `munus backup` wrote no copy, each with the change that clears it.
///
/// The three of the copy's path are refused `copy_unwritten`, and the four of the store
/// `store_uncopied`, each its `why` naming which: never a start's refusal, whose fix would move
/// the store, or make one, before it is copied.
///
/// # Examples
///
/// ```
/// let exists = munus_cli::Uncopied::Exists;
/// assert!(exists.to_string().starts_with("something is already at the path"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uncopied {
    /// A file, a directory or a link, dangling or not, is already at the copy's path.
    Exists,
    /// The volume of the copy's path, or this user's quota on it, has no room left.
    Full,
    /// The copy's directory is missing, or this user may not write there, or its volume keeps no
    /// hard links, or a step of writing the copy failed otherwise.
    Unwritable,
    /// There is no store where the settings name it: the data directory is missing or holds
    /// none, or the schema on Postgres holds none.
    Absent,
    /// The store is at a version before the one this `munus` reads.
    Behind,
    /// A later release wrote the store.
    Ahead,
    /// This user may not read the store, or it failed as it was read.
    Unreadable,
}

impl Uncopied {
    /// Returns the refusal it is answered with: `copy_unwritten` or `store_uncopied`, with its
    /// `why`.
    #[must_use]
    pub(crate) fn refusal(self) -> Option<Refusal> {
        let (refusal, why): (fn(&Text) -> Refusal, _) = match self {
            Self::Exists => (Refusal::copy_unwritten, "exists"),
            Self::Full => (Refusal::copy_unwritten, "full"),
            Self::Unwritable => (Refusal::copy_unwritten, "unwritable"),
            Self::Absent => (Refusal::store_uncopied, "none"),
            Self::Behind => (Refusal::store_uncopied, "behind"),
            Self::Ahead => (Refusal::store_uncopied, "ahead"),
            Self::Unreadable => (Refusal::store_uncopied, "unreadable"),
        };
        Text::new(why).ok().map(|why| refusal(&why))
    }
}

impl fmt::Display for Uncopied {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Exists => {
                "something is already at the path that `--to` names, and a backup never writes over it: name another path, or move what is there away first"
            }
            Self::Full => {
                "the volume of the path that `--to` names, or this user's quota on it, has no room for the copy: free space there, or name with `--to` a path on another volume"
            }
            Self::Unwritable => {
                "the copy could not be written in the directory of the path that `--to` names, or linked there: name with `--to` a path in a directory that exists and that this user may write, on a volume that keeps hard links"
            }
            Self::Absent => {
                "there is no store where the settings name it, and a backup makes none: name with `--data`, or in the settings, the store that a server serves"
            }
            Self::Behind => {
                "the store is at a version before the one this `munus` reads, and a backup never moves it forward: copy it with `munus backup` of the release that serves it, or by hand with every server on it stopped"
            }
            Self::Ahead => {
                "a later release wrote the store: copy it with `munus backup` of the release that serves it, or by hand with every server on it stopped"
            }
            Self::Unreadable => {
                "the store could not be read: run the backup as a user that may read it, or copy it by hand with every server on it stopped"
            }
        })
    }
}
