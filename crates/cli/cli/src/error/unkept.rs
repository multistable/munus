// SPDX-License-Identifier: Apache-2.0
//! Why a data directory keeps no file that a start locks, the development token or, where calls are
//! known by issuers' tokens, the empty lock, each with the change that clears it there.

use std::fmt;

use wire::Refusal;

/// The name of the data directory's file that keeps the development token.
pub(crate) const TOKEN: &str = "token";

/// The name of the data directory's empty file that a start locks where calls are known by issuers'
/// tokens.
pub(crate) const LOCK: &str = "lock";

/// Why a data directory keeps no development token, or no lock, each with the change that clears it
/// in that directory.
///
/// Each is refused `data_unusable`, whose fix says that the directory is kept, but a full volume,
/// refused `volume_full`. [`Unkept::of`] says the change, naming the file that is refused. A change
/// keeps what the directory holds of what was served.
///
/// # Examples
///
/// ```
/// let kept = munus_cli::Error::Kept(munus_cli::Unkept::Exposed);
/// assert!(kept.to_string().ends_with("make it 0600, or remove it"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// The data directory's path holds something that is not a directory.
    NotADirectory,
    /// A step of keeping a file there failed, whichever it was and whatever the system said:
    /// making the directory, making, writing, flushing or linking the file, or opening or
    /// flushing the directory. Volumes fail at different steps for one reason, so no cause is
    /// guessed, and the change names what every step needs.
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
    /// change that clears it there.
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
                "the data directory's path holds something that is not a directory: move it away, so that a new directory is made there".to_owned()
            }
            Self::Failed => {
                "a file could not be kept in the data directory: let this user read and write the directory and search the path to it, on a volume that takes writes and hard links".to_owned()
            }
            Self::Full => {
                "the data directory's volume is full, or this user's quota on it is: free space there, or name with `--data` a directory on another volume".to_owned()
            }
            Self::Shared => format!(
                "the data directory lets group or others write to it, so another user could put a `{file}` there: make it 0700"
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
    /// `data_unusable` for every other state.
    pub(super) fn refusal(self) -> Refusal {
        match self {
            Self::Full => Refusal::volume_full(),
            Self::NotADirectory
            | Self::Failed
            | Self::Shared
            | Self::Foreign
            | Self::Link
            | Self::Unusual
            | Self::Planted
            | Self::Exposed
            | Self::Unreadable
            | Self::Spoilt
            | Self::Taken => Refusal::data_unusable(),
        }
    }
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.of(TOKEN))
    }
}

#[cfg(test)]
mod tests {
    use super::Unkept;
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
}
