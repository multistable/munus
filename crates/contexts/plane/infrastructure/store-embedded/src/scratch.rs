// SPDX-License-Identifier: Apache-2.0
//! What the crate's own tests keep their stores in: a name in memory of a test's own, and a folder
//! of its own under the system's folder for temporary files, removed with everything in it once the
//! test drops it. The tests of a folder are the store's on a file: what they hold is what a file and
//! a process do, so they are not tests with no input or output, and only they reach the file system.

use std::path::PathBuf;
use std::thread;

/// Returns the name of a place of the calling test's own: its word and its thread, which no other
/// test has, so that tests at once in one process never meet under one word.
pub(crate) fn own(word: &str) -> String {
    format!("{word} of {:?}", thread::current().id())
}

/// Holds a folder of a test's own, removed when it is dropped.
#[derive(Debug)]
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    /// Returns a new folder for the calling test under `word`, apart from every other test's and
    /// every other process's.
    pub(crate) fn new(word: &str) -> Self {
        let named = format!("munus-store-{}-{}", std::process::id(), own(word));
        let folder = std::env::temp_dir().join(named);
        // A folder this test left behind is taken over.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// Returns the path of a file in the folder.
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A folder that cannot be removed is left to the system's own clearing of its temporary
        // files; nothing a test holds depends on it.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::Scratch;

    /// Two tests at once in one process that each keep files under one word keep a folder each.
    ///
    /// Scenario: a folder under the word `at once` holds a file; meanwhile another thread, which is
    /// what another test of the same process runs on, makes a folder under the same word and drops
    /// it.
    ///
    /// Expected behavior:
    /// - the second folder is made without the first's file;
    /// - the first's file is there still.
    #[test]
    fn two_tests_that_keep_files_under_one_word_at_once_keep_a_folder_each() {
        let first = Scratch::new("at once");
        std::fs::write(first.path("a"), "kept").unwrap();

        let found = thread::spawn(|| Scratch::new("at once").path("a").exists())
            .join()
            .ok();

        assert_eq!(found, Some(false));
        assert_eq!(std::fs::read(first.path("a")).ok(), Some(b"kept".to_vec()));
    }
}
