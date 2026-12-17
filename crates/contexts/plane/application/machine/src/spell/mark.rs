// SPDX-License-Identifier: Apache-2.0
//! The store's mark: the newest spelling any build has served the store in, kept beside the
//! ledger, so that a store says itself how new it is. A build reads it before it writes anything,
//! is refused where it is past [`SPELLING`], and raises it to [`SPELLING`] where it is lower or
//! absent; where it is [`SPELLING`] already, nothing is written.
//!
//! Its form is for ever, since an older build must read what any later one writes: the spelling's
//! number in ASCII decimal digits, `6`, and nothing else; not a value in a spelling, whose form a
//! later build may change. A kept mark that is not such a number is read as ahead: only a build
//! that writes the mark in another form could have written it, and that is a later one.
//!
//! It is kept as the last value of the signal `progress` about [`ABOUT`], in the store-wide space
//! [`STORE`]. The port's signals are the specification's closed list (§1.3), which this does not
//! add to; a key that holds a blank names no id the plane makes and no space a server serves, so
//! nothing else reads or writes it. A backup and an export each carry it with every other signal's
//! last value, so a backup a later release made, restored under an older one, meets the same
//! refusal.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space};
use store::{Beside, Error, Kept, Ledger};

use super::SPELLING;

/// The store-wide space the mark is kept in, which no server serves: a name with a blank.
pub const STORE: &str = "munus store";

/// What the mark is kept about: a key with a blank, which no id the plane makes is.
pub const ABOUT: &str = "spelling mark";

/// What a store's mark says against this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    /// It names this build's spelling, or did not and now does.
    Served,
    /// A later build wrote it: the spelling it names, none where it is in a form this build does
    /// not read.
    Ahead(Option<u64>),
}

/// Returns the bytes of the mark of `spelling`: its number in ASCII decimal digits.
#[must_use]
pub fn bytes(spelling: u64) -> Vec<u8> {
    spelling.to_string().into_bytes()
}

/// Reads the store's mark, before anything else is written, and raises it to this build's
/// spelling where it is lower or absent; refuses nothing itself, and writes nothing where it is
/// ahead or already this build's.
///
/// # Errors
///
/// The store's error where the read or the write fails.
pub async fn marked<S: Beside + Ledger>(store: &S) -> Result<Marked, Error> {
    let (space, about) = (Space(Name(STORE.to_owned())), Id(ABOUT.to_owned()));
    let kept = store.signal(&space, Signal::Progress, &about).await?;
    let spelling = match &kept {
        Some(kept) => match std::str::from_utf8(&kept.value)
            .ok()
            .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|text| text.parse::<u64>().ok())
        {
            Some(spelling) => Some(spelling),
            None => return Ok(Marked::Ahead(None)),
        },
        None => None,
    };
    match spelling {
        Some(spelling) if spelling > SPELLING => Ok(Marked::Ahead(Some(spelling))),
        Some(SPELLING) => Ok(Marked::Served),
        Some(_) | None => {
            let at = store.time().await?;
            let mark = Kept {
                at,
                value: bytes(SPELLING),
                due: None,
            };
            let nowhere = Bookmark {
                generation: Generation(0),
                revision: Revision(0),
            };
            store
                .keep(&space, Signal::Progress, &about, mark, nowhere)
                .await?;
            Ok(Marked::Served)
        }
    }
}

#[cfg(test)]
mod tests;
