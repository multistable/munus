// SPDX-License-Identifier: Apache-2.0
//! The copies of files that the fake machine is asked for: it makes none, and
//! records each, or refuses each for a reason.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use xtask::system::Lock;

use super::Fake;

/// The copies of files a fake machine was asked for.
#[derive(Default)]
pub struct Copies {
    /// Each copy: the folder, and the files named.
    asked: Mutex<Vec<(PathBuf, Vec<String>)>>,
    /// Why it makes no copy; none where it makes each.
    refused: Option<String>,
}

impl Copies {
    /// Records the copy of `files` to `folder`, and answers it.
    pub fn ask(&self, files: &[String], folder: &Path) -> Result<Lock, String> {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push((folder.to_path_buf(), files.to_vec()));
        }
        (self.refused.clone()).map_or_else(|| Ok(Lock::default()), Err)
    }
}

impl Fake {
    /// The same machine, which makes no copy of files, for the reason given.
    pub fn copying_none(mut self, why: &str) -> Self {
        self.copies.refused = Some(why.to_owned());
        self
    }

    /// Every copy it was asked for: the folder, and the files named, in order.
    pub fn copied(&self) -> Vec<(PathBuf, Vec<String>)> {
        self.copies
            .asked
            .lock()
            .map_or_else(|_| Vec::new(), |asked| asked.clone())
    }
}
