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
/// link, a folder), is left out.
pub(super) fn made(root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
    let held = Lock::wait(&folder.with_added_extension("lock"))?;
    there(fs::remove_dir_all(folder)).map_err(|error| error.to_string())?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    for file in files {
        one(&root.join(file), &folder.join(file)).map_err(|error| format!("`{file}`: {error}"))?;
    }
    Ok(held)
}

/// Copies the file at `from` to `to`, making the folders above it.
fn one(from: &Path, to: &Path) -> io::Result<()> {
    if !there(fs::symlink_metadata(from))?.is_some_and(|found| found.is_file()) {
        return Ok(());
    }
    if let Some(above) = to.parent() {
        fs::create_dir_all(above)?;
    }
    there(fs::copy(from, to)).map(|_| ())
}

/// Returns what was found, or `None` where nothing is there.
fn there<T>(found: io::Result<T>) -> io::Result<Option<T>> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
