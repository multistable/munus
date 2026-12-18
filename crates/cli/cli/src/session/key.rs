// SPDX-License-Identifier: Apache-2.0
//! The key a leaf finds its session at: `--key` where a leaf takes one, else `MUNUS_KEY`,
//! else the name of the worktree the leaf runs in, the nearest directory at or above the working
//! directory that holds `.git`, or the working directory itself where none does. And whether the
//! session at a key is the leaf's own: not where `MUNUS_SESSION` is set and the file records
//! another, nor where the key came from a worktree's name and the file records another worktree's
//! path, as a clone of the same name elsewhere would.

use std::path::{Path, PathBuf};

use wire::{Refusal, Text};

use super::Stopped;
use super::file::{NAMED_MAX, Session, holds};
use crate::profile::told;
use crate::{Error, World};

/// The variable that names a session's key.
pub const KEY: &str = "MUNUS_KEY";

/// The variable a session's start sets, naming that session, which a leaf's session must record.
pub const SESSION: &str = "MUNUS_SESSION";

/// Where a key came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The leaf's `--key`.
    Given,
    /// `MUNUS_KEY`.
    Variable,
    /// The name of the worktree at this path.
    Worktree(PathBuf),
}

/// The key a leaf finds its session at, and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The key, as the file's name and the seat's key spell it.
    pub text: Text,
    /// Where it came from.
    pub origin: Origin,
}

/// Returns the worktree the working directory of `world` is in: the nearest directory at or above
/// it that holds `.git`, a directory or a file, or the working directory where none does.
#[must_use]
pub fn worktree(world: &World) -> Option<PathBuf> {
    let directory = world.directory()?;
    Some(
        (directory.ancestors())
            .find(|above| above.join(".git").exists())
            .unwrap_or(directory)
            .to_path_buf(),
    )
}

/// The most characters a key given with `--key` holds, the reader's own bound: a character is at
/// most four bytes, each spelt in three characters of its file's name, so every key this long has
/// a name of at most [`NAMED_MAX`] characters.
pub const KEY_LONGEST: usize = NAMED_MAX / 12;

/// Returns the key of a leaf that runs in `world`, `given` where it took one with `--key`. A key
/// is any text that is not empty, and that a session can be kept at ([`holds`]): its file's name
/// spells each lower-case letter or digit of ASCII, `-`, `_` and a `.` after the first as it is,
/// and every other byte in three characters, at most [`NAMED_MAX`] of them in all.
///
/// # Errors
///
/// [`Stopped::Refused`], before the leaf calls anything, where the key is one that no session can
/// be kept at: with `invalid_setting`, naming `MUNUS_KEY` and how long the key is, never the key,
/// which a credential may have been written as, where that is the key; with
/// `key_unusable` where the key is the worktree's name, as nothing is set or misspelt there, and
/// only the person who runs the session can choose another. [`Error::Session`] where neither is set and the process has no working
/// directory whose name can be a key, as at the root, or where a given key passes the reader's
/// bound and still does not fit.
pub fn key(world: &World, given: Option<&str>) -> Result<Key, Stopped> {
    let key = found(world, given)?;
    if holds(key.text.as_str()) {
        return Ok(key);
    }
    match key.origin {
        Origin::Given => Err(Stopped::Fault(Error::Session)),
        Origin::Worktree(_) => {
            let cut = Text::new(&crate::bound::cut(key.text.as_str()))?;
            Err(Stopped::Refused(Box::new(Refusal::key_unusable(&cut))))
        }
        Origin::Variable => {
            let expected = format!(
                "a key whose file's name holds at most {NAMED_MAX} characters: one for each lower-case letter or digit of ASCII, `-`, `_` or `.`, three for every other byte, so any key of {KEY_LONGEST} characters"
            );
            Err(Stopped::Refused(Box::new(Refusal::invalid_setting(
                &Text::new(KEY)?,
                &Text::new(&told(key.text.as_str()))?,
                &Text::new(&expected)?,
            ))))
        }
    }
}

/// Returns the key of a leaf that runs in `world`, as [`key`] finds it, whether a session can be
/// kept there or not.
fn found(world: &World, given: Option<&str>) -> Result<Key, Error> {
    if let Some(given) = given {
        return Ok(Key {
            text: Text::new(given)?,
            origin: Origin::Given,
        });
    }
    if let Some(set) = world.variable(KEY).filter(|set| !set.is_empty()) {
        return Ok(Key {
            text: Text::new(&set.to_string_lossy())?,
            origin: Origin::Variable,
        });
    }
    let found = worktree(world);
    let name = found
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty());
    match (found, name) {
        (Some(path), Some(name)) => Ok(Key {
            text: Text::new(&name)?,
            origin: Origin::Worktree(path),
        }),
        (_, None) | (None, Some(_)) => Err(Error::Session),
    }
}

/// Returns whether `session`, kept at `key`, is the leaf's own in `world`: it records `key`
/// itself, exactly, so that no file another key's name leads to passes for this key's; the
/// `MUNUS_SESSION` that is set, where one is; and, where the key came from a worktree's name, that
/// worktree's path.
#[must_use]
pub fn own(world: &World, key: &Key, session: &Session) -> bool {
    let same_key = session.key == key.text.as_str();
    let set = world.variable(SESSION).filter(|set| !set.is_empty());
    let same_session = set.is_none_or(|set| session.session.as_deref() == set.to_str());
    let same_worktree = match &key.origin {
        Origin::Worktree(path) => session.worktree.as_deref() == Some(path.as_path()),
        Origin::Given | Origin::Variable => true,
    };
    same_key && same_session && same_worktree
}
