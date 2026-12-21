// SPDX-License-Identifier: Apache-2.0
//! The folders that the fake machine is asked to make: it makes none, and records each with its
//! place among the programs it runs.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::Fake;

/// The folders a fake machine was asked to make, in order, each with how many programs it had
/// run before.
#[derive(Default)]
pub struct Made(Mutex<Vec<(PathBuf, usize)>>);

impl Made {
    /// Records that `folder` was to be made after `ran` programs had run.
    pub fn make(&self, folder: &Path, ran: usize) {
        if let Ok(mut made) = self.0.lock() {
            made.push((folder.to_path_buf(), ran));
        }
    }
}

impl Fake {
    /// Each folder it was asked to make, in order, with how many programs it had run before.
    pub fn made(&self) -> Vec<(PathBuf, usize)> {
        (self.folders.0.lock()).map_or_else(|_| Vec::new(), |made| made.clone())
    }

    /// How many programs it had run before the first whose command line holds `key`; none when
    /// no such program ran.
    pub fn before(&self, key: &str) -> Option<usize> {
        (self.ran.lock().ok()?.iter()).position(|line| line.contains(key))
    }
}
