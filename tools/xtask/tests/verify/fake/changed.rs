// SPDX-License-Identifier: Apache-2.0
//! The files that the fake machine is asked to write or to remove: it changes none, and records
//! each.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::Fake;

/// The files a fake machine was asked to change.
#[derive(Default)]
pub struct Changed {
    /// Each file it was asked to write, with its text, in order.
    written: Mutex<Vec<(PathBuf, String)>>,
    /// Each file it was asked to remove, in order.
    removed: Mutex<Vec<PathBuf>>,
}

impl Changed {
    /// Records that `text` was to be written to `path`.
    pub fn write(&self, path: &Path, text: &str) {
        if let Ok(mut written) = self.written.lock() {
            written.push((path.to_path_buf(), text.to_owned()));
        }
    }

    /// Records that `path` was to be removed.
    pub fn remove(&self, path: &Path) {
        if let Ok(mut removed) = self.removed.lock() {
            removed.push(path.to_path_buf());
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

    /// How many times it was asked to remove `path`.
    pub fn removals(&self, path: &str) -> usize {
        (self.changed.removed.lock()).map_or(0, |removed| {
            (removed.iter())
                .filter(|file| *file == Path::new(path))
                .count()
        })
    }
}
