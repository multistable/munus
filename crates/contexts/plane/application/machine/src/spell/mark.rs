// SPDX-License-Identifier: Apache-2.0
//! The store's mark: the newest spelling any build has served the store in, kept beside the
//! ledger, so that a store says itself how new it is.
//!
//! A start uses it in two calls, judged alike by [`judge`]: first [`judged`], which reads the mark
//! and writes nothing, so that a store a later build marked is refused before anything is written,
//! the store's time included; then, once the start has passed its other checks, [`marked`], which
//! raises the mark to [`SPELLING`] where it is lower or absent, and writes nothing where it is
//! [`SPELLING`] already. A start refused between the two leaves the mark as it was: a later build
//! refused for its clock never raises the mark of a store it did not serve.
//!
//! Its form is for ever, since an older build must read what any later one writes: the spelling's
//! number in ASCII decimal digits, `7`, and nothing else; not a value in a spelling, whose form a
//! later build may change. A kept mark that is not such a number is read as ahead: only a build
//! that writes the mark in another form could have written it, and that is a later one.
//!
//! It is kept as the last value of the signal `progress` about [`ABOUT`], in the store-wide space
//! [`STORE`]. The port's signals are the specification's closed list (§1.3), which this does not
//! add to. Nothing in the plane keeps or reads a `progress` value about [`ABOUT`]: the plane's own
//! progress is about the ids it makes, none of which holds a blank, so a space a server serves
//! under the name [`STORE`] never meets the mark. A backup and an export each carry it with every
//! other signal's last value, so a backup a later release made, restored under an older one, meets
//! the same refusal.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space};
use store::{Beside, Error, Keep, Kept, Ledger};

use super::SPELLING;

/// The store-wide space the mark is kept in. Never changed: a renamed key is a mark no release finds.
pub const STORE: &str = "munus store";

/// What the mark is kept about: a key with a blank, which no id the plane makes is. Never changed,
/// as [`STORE`].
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

/// What a mark read says against this build, before anything is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    /// A later build wrote it: the spelling it names, none where it is in a form this build does
    /// not read.
    Ahead(Option<u64>),
    /// It names this build's spelling.
    Own,
    /// It names an earlier spelling, or there is none: a start raises it.
    Lower,
}

/// Judges the bytes of a mark read, or none where none was kept: the one judgement both
/// [`judged`] and [`marked`] make.
#[must_use]
pub fn judge(read: Option<&[u8]>) -> Judged {
    match read.map(spelled) {
        Some(None) => Judged::Ahead(None),
        Some(Some(spelling)) if spelling > SPELLING => Judged::Ahead(Some(spelling)),
        Some(Some(SPELLING)) => Judged::Own,
        Some(Some(_)) | None => Judged::Lower,
    }
}

/// Reads the store's mark and judges it, writing nothing.
///
/// # Errors
///
/// The store's error where the read fails.
pub async fn judged<S: Beside>(store: &S) -> Result<Judged, Error> {
    let kept = store.signal(&space(), Signal::Progress, &about()).await?;
    Ok(judge(kept.as_ref().map(|kept| kept.value.as_slice())))
}

/// The store-wide space the mark is kept in, as the port names it.
fn space() -> Space {
    Space(Name(STORE.to_owned()))
}

/// What the mark is kept about, as the port names it.
fn about() -> Id {
    Id(ABOUT.to_owned())
}

/// Returns the bytes of the mark of `spelling`: its number in ASCII decimal digits.
#[must_use]
pub fn bytes(spelling: u64) -> Vec<u8> {
    spelling.to_string().into_bytes()
}

/// How many times a raise is tried where another writer's mark came between the read and the
/// write, before the start fails as a store that does not answer: two writers starting together
/// settle in one more read, so a handful is only ever reached by a store that keeps moving.
const TRIES: usize = 5;

/// Reads the store's mark again, judged as [`judged`] does, and raises it to this build's
/// spelling where it is lower or absent; refuses nothing itself, and writes nothing where it is
/// ahead or already this build's.
///
/// The raise is kept over the bytes read, or over none where none was read, never plainly: a
/// later build's mark that came between this read and this write is never put back to this
/// build's spelling. Where it was not kept, the mark is read and decided again.
///
/// # Errors
///
/// The store's error where a read or a write fails; [`Error::Unavailable`] where the mark moved
/// under every one of a handful of raises.
pub async fn marked<S: Beside + Ledger>(store: &S) -> Result<Marked, Error> {
    let (space, about) = (space(), about());
    for _ in 0..TRIES {
        let kept = store.signal(&space, Signal::Progress, &about).await?;
        let read = kept.as_ref().map(|kept| kept.value.as_slice());
        match judge(read) {
            Judged::Ahead(holds) => return Ok(Marked::Ahead(holds)),
            Judged::Own => return Ok(Marked::Served),
            Judged::Lower => {
                let mark = Kept {
                    at: store.time().await?,
                    value: bytes(SPELLING),
                    due: None,
                };
                let nowhere = Bookmark {
                    generation: Generation(0),
                    revision: Revision(0),
                };
                let keep = store
                    .keep_over(&space, (Signal::Progress, &about), mark, nowhere, read)
                    .await?;
                if keep == Keep::Kept {
                    return Ok(Marked::Served);
                }
            }
        }
    }
    Err(Error::Unavailable)
}

/// Returns the spelling a mark's bytes name, or none where they are not a number in ASCII
/// decimal digits.
fn spelled(value: &[u8]) -> Option<u64> {
    std::str::from_utf8(value)
        .ok()
        .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|text| text.parse::<u64>().ok())
}

#[cfg(test)]
mod tests;
