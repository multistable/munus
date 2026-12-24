// SPDX-License-Identifier: Apache-2.0
//! Why `munus restore` put back no copy, each with the change that clears it.

use std::fmt;

use wire::{Natural, Refusal, Text};

/// Why `munus restore` put back no copy, each with the change that clears it.
///
/// The three of the copy are refused `copy_unfit`, and the five of the store and its anchor
/// `store_unrestored`, each its `why` naming which.
///
/// # Examples
///
/// ```
/// let locked = munus_cli::Unrestored::Locked;
/// assert!(locked.to_string().starts_with("a start of this store holds"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unrestored {
    /// The copy is no backup of this store's kind: the other adapter's, an export or another file.
    OtherKind,
    /// The copy is an image of a directory's store at the schema version `holds`, where this
    /// release reads `reads`.
    OtherRelease {
        /// The copy's version.
        holds: u64,
        /// The version this release reads.
        reads: u64,
    },
    /// The copy's time, `copy`, is past this machine's clock, `now`, by more than a start allows.
    TimeAhead {
        /// The latest time the copy holds, in seconds.
        copy: u64,
        /// This machine's clock, in seconds.
        now: u64,
    },
    /// The store is at a version this release does not open.
    Behind,
    /// A start of this store holds the directory's lock.
    Locked,
    /// This user cannot open or read the store or the anchor.
    Unreadable,
    /// This user cannot write the store or the anchor.
    Unwritten,
    /// The volume has no room.
    Full,
}

impl Unrestored {
    /// Returns the refusal it is answered with: `copy_unfit` or `store_unrestored`, with its `why`.
    #[must_use]
    pub(crate) fn refusal(self) -> Option<Refusal> {
        let natural = |value: u64| Natural::from(value);
        let why = match self {
            Self::OtherKind => return Some(Refusal::copy_unfit_of_another_kind()),
            Self::OtherRelease { holds, reads } => {
                return Some(Refusal::copy_unfit_of_another_release(
                    &natural(holds),
                    &natural(reads),
                ));
            }
            Self::TimeAhead { copy, now } => {
                return Some(Refusal::copy_unfit_ahead_of_the_clock(
                    &natural(copy),
                    &natural(now),
                ));
            }
            Self::Behind => "behind",
            Self::Locked => "locked",
            Self::Unreadable => "unreadable",
            Self::Unwritten => "unwritten",
            Self::Full => "full",
        };
        Text::new(why)
            .ok()
            .map(|why| Refusal::store_unrestored(&why))
    }
}

impl fmt::Display for Unrestored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherKind => formatter.write_str(
                "the file that `--from` names is no backup of this kind of store: name a copy that `munus backup` took of it",
            ),
            Self::OtherRelease { holds, reads } => write!(
                formatter,
                "the copy is an image at the schema version {holds}, and this release reads {reads}: restore it with the release that reads {holds}"
            ),
            Self::TimeAhead { copy, now } => write!(
                formatter,
                "the copy's time, {copy}, is past this machine's clock, {now}: set the clock right, wait until the copy's time, or name an older copy"
            ),
            Self::Behind => formatter.write_str(
                "the store is at a version this release does not open: stop every server on it, move `ledger`, `ledger-wal` and `ledger-shm` out of `--data`, keeping them, and plan again",
            ),
            Self::Locked => formatter.write_str(
                "a start of this store holds the directory's lock: wait for that start, and plan again",
            ),
            Self::Unreadable => formatter.write_str(
                "the store or the anchor could not be opened or read: run as the directory's owner, and plan again",
            ),
            Self::Unwritten => formatter.write_str(
                "the store or the anchor could not be written: run as the directory's owner, and plan again",
            ),
            Self::Full => {
                formatter.write_str("the volume of the data directory has no room: free room, and plan again")
            }
        }
    }
}
