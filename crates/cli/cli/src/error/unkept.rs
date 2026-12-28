// SPDX-License-Identifier: Apache-2.0
//! Why a data directory keeps no file that a start locks, the development token or, where calls are
//! known by issuers' tokens, the empty lock, each with the change that clears it there, or with what
//! the path and the directory must be where one change does not clear every state it stands for.

use std::fmt;

use wire::{Refusal, Unusable};

/// The name of the data directory's file that keeps the development token.
pub(crate) const TOKEN: &str = "token";

/// The name of the data directory's empty file that a start locks where calls are known by issuers'
/// tokens.
pub(crate) const LOCK: &str = "lock";

/// Why a data directory keeps no development token, or no lock.
///
/// Each is refused `data_unusable`, with its `cause` and a fix that says that the directory is
/// kept, but a full volume, refused `volume_full`. [`Unkept::of`] says what clears it: a change to
/// the directory's owner or to the one file that a start locks; and, for [`Unkept::NotADirectory`],
/// [`Unkept::Failed`] and [`Unkept::Shared`], what the path and the directory must be. What it says
/// removes or moves no file but that one, and so nothing of what was served.
///
/// # Examples
///
/// ```
/// let kept = munus_cli::Error::Kept(munus_cli::Unkept::Exposed);
/// assert!(kept.to_string().ends_with("make it 0600, or remove it"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// The data directory's path, its links followed, holds something that is not a directory: a
    /// file, which may be a served ledger or stand where a served directory was, a pipe, a socket
    /// or a device.
    NotADirectory,
    /// A step of keeping a file there failed, whichever it was and whatever the system said:
    /// making the directory, making, writing, flushing or linking the file, or opening or
    /// flushing the directory. Volumes fail at different steps for one reason, so no cause is
    /// guessed, and it says what the path and the directory must be for every step to pass.
    Failed,
    /// The system said, at one of those steps, that the directory's volume or this user's quota
    /// on it has no room left.
    Full,
    /// Group or others may write to the directory, so another user could put the file there.
    Shared,
    /// Another user owns the directory, and may write it whatever its mode.
    Foreign,
    /// The file is a link, which would read it from elsewhere.
    Link,
    /// The file's name holds no regular file: a directory, a pipe or a device.
    Unusual,
    /// Another user owns the file, and may have written it.
    Planted,
    /// The file grants group or others access.
    Exposed,
    /// The file is there, and this user cannot read it.
    Unreadable,
    /// The token's file holds no development token.
    Spoilt,
    /// A file or a link is already at the path a token was to be written to.
    Taken,
}

impl Unkept {
    /// Returns what it says where the file that a start locks is `file`: what is refused, and the
    /// change that clears it there, or what the path and the directory must be.
    ///
    /// # Examples
    ///
    /// ```
    /// let said = munus_cli::Unkept::Exposed.of("lock");
    /// assert!(said.starts_with("the data directory's file `lock` grants group or others access"));
    /// ```
    #[must_use]
    pub fn of(self, file: &str) -> String {
        match self {
            Self::NotADirectory => {
                "the data directory's path holds something that is not a directory: leave it as it is, and name a directory, or a path where nothing is".to_owned()
            }
            Self::Failed => {
                "a file could not be kept in the data directory: this user must be able to search its path, which must lead to a directory that this user owns and can read, write and search, or hold nothing, where this user can make one, on a volume that takes writes and hard links".to_owned()
            }
            Self::Full => {
                "the data directory's volume is full, or this user's quota on it is: free space there, or, where the store is a directory, name with `--data` a directory on another volume".to_owned()
            }
            Self::Shared => format!(
                "the data directory lets group or others write to it, so another user could put a `{file}` there: this user must own it, and no other user be able to write to it, as with the mode 0700"
            ),
            Self::Foreign => format!(
                "another user owns the data directory, and could put a `{file}` there: make this user its owner"
            ),
            Self::Link => format!(
                "the data directory's `{file}` is a link, or was replaced as it was read: remove it, so that a new one is made there"
            ),
            Self::Unusual => format!(
                "the data directory's `{file}` is not a regular file: remove it, so that a new one is made there"
            ),
            Self::Planted => format!(
                "another user owns the data directory's file `{file}`, and may have written it: remove it, so that a new one is made there, or, where that user is trusted, make this user its owner"
            ),
            Self::Exposed => format!(
                "the data directory's file `{file}` grants group or others access: make it 0600, or remove it"
            ),
            Self::Unreadable => format!(
                "this user cannot read the data directory's file `{file}`: make it 0600, or remove it"
            ),
            Self::Spoilt => format!(
                "the data directory's file `{file}` holds no development token: remove it, so that a new one is made there"
            ),
            Self::Taken => format!(
                "a file or a link is already where the `{file}` was to be written: remove it, so that a new one is made there"
            ),
        }
    }

    /// Returns its refusal: `volume_full` for a volume or a quota with no room, and
    /// `data_unusable` for every other state, which its `cause` says.
    pub(super) fn refusal(self) -> Refusal {
        Refusal::data_unusable_for(match self {
            Self::Full => return Refusal::volume_full(),
            Self::NotADirectory => Unusable::NotADirectory,
            // A path taken is a step that failed too: a start reuses what stands there, or fails so.
            Self::Failed | Self::Taken => Unusable::Unkept,
            Self::Shared => Unusable::Shared,
            Self::Foreign => Unusable::Foreign,
            Self::Link => Unusable::Link,
            Self::Unusual => Unusable::Unusual,
            Self::Planted => Unusable::Planted,
            Self::Exposed => Unusable::Exposed,
            Self::Unreadable => Unusable::Unreadable,
            Self::Spoilt => Unusable::Spoilt,
        })
    }
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.of(TOKEN))
    }
}

#[cfg(test)]
mod tests {
    use super::{Unkept, Unusable};
    use crate::Error;

    /// What another user owns says who should own it, and names the file that the start locks.
    ///
    /// Scenario: the words of `Foreign` and of `Planted`, of a token's error and of a lock's.
    ///
    /// Expected behavior:
    /// - a directory's say to make this user its owner, and no other directory;
    /// - a file's say to remove it or, where the other user is trusted, to make this user its owner;
    /// - each names `token` for a token's error, and `lock` for a lock's.
    #[test]
    fn what_another_user_owns_names_the_file_locked_and_who_should_own_it() {
        for (error, file) in [
            (Error::Kept as fn(Unkept) -> Error, "token"),
            (Error::Locked, "lock"),
        ] {
            assert_eq!(
                error(Unkept::Foreign).to_string(),
                format!(
                    "another user owns the data directory, and could put a `{file}` there: make this user its owner"
                )
            );
            assert_eq!(
                error(Unkept::Planted).to_string(),
                format!(
                    "another user owns the data directory's file `{file}`, and may have written it: remove it, so that a new one is made there, or, where that user is trusted, make this user its owner"
                )
            );
        }
    }
    /// Each state of a data directory that is refused `data_unusable` says its own cause, the same
    /// whichever file the start locks.
    ///
    /// Scenario: every state but a full volume, as a token's error and as a lock's.
    ///
    /// Expected behavior:
    /// - the `cause` of each is its own, a file not kept and a path taken one alike, since a start
    ///   that finds its path taken reuses what is there or fails as at any other step.
    #[test]
    fn each_state_of_a_data_directory_says_its_cause() {
        let states = [
            (Unkept::NotADirectory, Unusable::NotADirectory),
            (Unkept::Failed, Unusable::Unkept),
            (Unkept::Taken, Unusable::Unkept),
            (Unkept::Shared, Unusable::Shared),
            (Unkept::Foreign, Unusable::Foreign),
            (Unkept::Link, Unusable::Link),
            (Unkept::Unusual, Unusable::Unusual),
            (Unkept::Planted, Unusable::Planted),
            (Unkept::Exposed, Unusable::Exposed),
            (Unkept::Unreadable, Unusable::Unreadable),
            (Unkept::Spoilt, Unusable::Spoilt),
        ];

        for (state, cause) in states {
            for error in [Error::Kept(state), Error::Locked(state)] {
                let refusal = error.refusal().unwrap();
                assert_eq!(refusal.details()["cause"], cause.text(), "{state:?}");
            }
        }
    }
}
