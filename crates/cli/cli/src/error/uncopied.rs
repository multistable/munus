// SPDX-License-Identifier: Apache-2.0
//! Why `munus backup` wrote no copy, each with the change that clears it.

use std::fmt;

use wire::{Refusal, Text};

/// Why `munus backup` wrote no copy, each with the change that clears it.
///
/// The three of the copy's path are refused `copy_unwritten`, its `why` naming which; a store
/// that cannot be opened as it stands is refused `store_unopened`.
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
    /// The copy's directory is missing, or this user may not write there, or a step of writing
    /// the copy failed otherwise.
    Unwritable,
    /// The data directory holds no store, or one this `munus` cannot open as it stands: at
    /// another version, one this user cannot read, or one that failed as it was read.
    Unopened,
}

impl Uncopied {
    /// Returns the refusal it is answered with: `copy_unwritten` with its `why`, or
    /// `store_unopened`.
    #[must_use]
    pub(crate) fn refusal(self) -> Option<Refusal> {
        let why = match self {
            Self::Exists => "exists",
            Self::Full => "full",
            Self::Unwritable => "unwritable",
            Self::Unopened => return Some(Refusal::store_unopened()),
        };
        Text::new(why).ok().map(|why| Refusal::copy_unwritten(&why))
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
                "the copy could not be written in the directory of the path that `--to` names: name with `--to` a path in a directory that exists and that this user may write"
            }
            Self::Unopened => {
                "the data directory holds no store, or one that this `munus` cannot open as it stands, at another version or unreadable: name with `--data` the directory a server keeps its store in"
            }
        })
    }
}
