// SPDX-License-Identifier: Apache-2.0
//! A lock that one program holds at a time, as a locked file.
//!
//! The system releases the lock when the program that holds it ends,
//! however it ends, so that no lock outlives its holder and none goes
//! stale.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// Holds a lock for as long as it lives. The machine's own holds the file
/// that the system locks; a test's machine gives one that holds none.
#[derive(Debug, Default)]
pub struct Lock {
    /// The locked file; none for a lock that a test's machine gives.
    _held: Option<File>,
}

impl Lock {
    /// Takes the lock at `path`, making the folders above it and its file
    /// first; `None` when another program holds it.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the lock's file cannot be made or
    /// locked.
    pub(super) fn take(path: &Path) -> Result<Option<Self>, String> {
        let file = opened(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _held: Some(file) })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error.to_string()),
        }
    }

    /// Takes the lock at `path` as [`Lock::take`] does, waiting until no other
    /// program holds it.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the lock's file cannot be made or
    /// locked.
    pub(super) fn wait(path: &Path) -> Result<Self, String> {
        let file = opened(path)?;
        file.lock().map_err(|error| error.to_string())?;
        Ok(Self { _held: Some(file) })
    }
}

/// Opens the lock's file at `path`, making the folders above it and the file
/// first.
fn opened(path: &Path) -> Result<File, String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|error| error.to_string())
}
