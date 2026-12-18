// SPDX-License-Identifier: Apache-2.0
//! A copy of some of a tree's files, alone in a folder, for a tool that walks
//! all that it finds.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::Lock;

/// Makes `folder` hold a copy of each of `files`, given from `root`, and
/// nothing else, and returns the lock on it, the file beside it that ends in
/// `.lock`, taken before anything is touched.
///
/// A file that is gone since it was listed, or that is no file of its own (a
/// link, a folder), is left out. A name that holds U+FFFD is refused: it stands
/// for bytes that are not UTF-8, so a file that is there would be taken for one
/// that is gone. So is a copy that would hold nothing, which a tool would pass.
pub(super) fn made(root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
    let held = Lock::wait(&folder.with_added_extension("lock"))?;
    there(fs::remove_dir_all(folder)).map_err(|error| error.to_string())?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut holds = false;
    for file in files {
        if file.contains(char::REPLACEMENT_CHARACTER) {
            return Err(format!(
                "`{file}`: the name holds U+FFFD, which stands for what is not UTF-8, so the file cannot be found by it"
            ));
        }
        holds |= one(&root.join(file), &folder.join(file))
            .map_err(|error| format!("`{file}`: {error}"))?;
    }
    if !holds {
        return Err(format!("no file listed is under `{}`", root.display()));
    }
    Ok(held)
}

/// Copies the file at `from` to `to`, making the folders above it, and returns
/// whether there was one.
fn one(from: &Path, to: &Path) -> io::Result<bool> {
    if !there(fs::symlink_metadata(from))?.is_some_and(|found| found.is_file()) {
        return Ok(false);
    }
    if let Some(above) = to.parent() {
        fs::create_dir_all(above)?;
    }
    Ok(there(fs::copy(from, to))?.is_some())
}

/// Returns what was found, or `None` where nothing is there: a path through
/// what is now a file leads to nothing too.
fn there<T>(found: io::Result<T>) -> io::Result<Option<T>> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
