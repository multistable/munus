// SPDX-License-Identifier: Apache-2.0
//! The files that the fake machine is asked to write or to remove, and the folders it is asked to
//! make: it changes none, and records each, a removal and a folder with its place among the
//! programs it runs.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::Fake;

/// The files and folders a fake machine was asked to change.
#[derive(Default)]
pub struct Changed {
    /// Each file it was asked to write, with its text, in order.
    written: Mutex<Vec<(PathBuf, String)>>,
    /// Each file it was asked to remove, in order, with how many programs it had run before.
    removed: Mutex<Vec<(PathBuf, usize)>>,
    /// Each folder it was asked to make, in order, with how many programs it had run before.
    made: Mutex<Vec<(PathBuf, usize)>>,
}

impl Changed {
    /// Records that `text` was to be written to `path`.
    pub fn write(&self, path: &Path, text: &str) {
        if let Ok(mut written) = self.written.lock() {
            written.push((path.to_path_buf(), text.to_owned()));
        }
    }

    /// Records that `path` was to be removed after `ran` programs had run.
    pub fn remove(&self, path: &Path, ran: usize) {
        if let Ok(mut removed) = self.removed.lock() {
            removed.push((path.to_path_buf(), ran));
        }
    }

    /// Records that `folder` was to be made after `ran` programs had run.
    pub fn make(&self, folder: &Path, ran: usize) {
        if let Ok(mut made) = self.made.lock() {
            made.push((folder.to_path_buf(), ran));
        }
    }
}

impl Fake {
    /// The text it was last asked to write to `path`; none where it was asked for none.
    pub fn wrote(&self, path: &str) -> Option<String> {
        let written = self.changed.written.lock().ok()?;
        (written.iter().rev())
            .find(|(file, _)| file == Path::new(path))
            .map(|(_, text)| text.clone())
    }

    /// Each time it was asked to remove `path`, in order, as how many programs it had run before.
    pub fn removed(&self, path: &str) -> Vec<usize> {
        (self.changed.removed.lock()).map_or_else(
            |_| Vec::new(),
            |removed| {
                (removed.iter())
                    .filter(|(file, _)| file == Path::new(path))
                    .map(|(_, ran)| *ran)
                    .collect()
            },
        )
    }

    /// Each folder it was asked to make, in order, with how many programs it had run before.
    pub fn made(&self) -> Vec<(PathBuf, usize)> {
        (self.changed.made.lock()).map_or_else(|_| Vec::new(), |made| made.clone())
    }

    /// Each program it ran whose command line holds `key`, in order, as how many it had run
    /// before.
    pub fn runs(&self, key: &str) -> Vec<usize> {
        (self.ran.lock()).map_or_else(
            |_| Vec::new(),
            |ran| {
                (ran.iter().enumerate())
                    .filter(|(_, line)| line.contains(key))
                    .map(|(before, _)| before)
                    .collect()
            },
        )
    }
}
