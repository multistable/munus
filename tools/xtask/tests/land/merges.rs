// SPDX-License-Identifier: Apache-2.0
//! The merges of a pull request, judged by plain git, and `remainder`: what
//! `land` notes of each merge (`notes`), a git that does not answer
//! (`failures`), and the command that shows a head against git's own merge
//! (`remainder`).
//!
//! What git answers here is made by hand, in the shape git printed in a
//! scratch repository: `merge-tree --write-tree --no-messages -z` prints a
//! tree and, at a conflict, an entry for each stage of each file in
//! conflict, each ended by a NUL, and exits 1; `diff-tree -z --name-only`
//! ends each path with a NUL. What plain
//! git does on git itself is `tests/system/plain.rs`'s.

mod failures;
mod notes;
mod remainder;

use crate::fake::ROOT_MANIFEST;

/// The start of every judging call: plain git.
pub const PLAIN: &str = "git -c core.attributesFile=/dev/null";

/// A tree that plain git's own merge gives where the merge's own differs.
pub const OTHER_TREE: &str = "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0";

/// The repository's address, as the root manifest states it.
pub fn address() -> String {
    ROOT_MANIFEST
        .1
        .lines()
        .find_map(|line| {
            let address = line.trim().strip_prefix("repository = \"")?;
            address.strip_suffix('"').map(str::to_owned)
        })
        .unwrap_or_default()
}

/// What `merge-tree --write-tree --no-messages -z` prints at a conflict in
/// `files`, its tree first: an entry for each side of each file, each ended
/// by a NUL.
pub fn conflicted(files: &[&str]) -> String {
    let sides = files.iter().flat_map(|file| {
        (1..=3).map(move |stage| {
            format!(
                "100644 {stage}{stage}{stage}{stage}aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa {stage}\t{file}\0"
            )
        })
    });
    [format!("{OTHER_TREE}\0")]
        .into_iter()
        .chain(sides)
        .collect::<Vec<_>>()
        .concat()
}

/// What `diff-tree -z --name-only` prints of `files`.
pub fn listed(files: &[&str]) -> String {
    files.iter().map(|file| [file, "\0"].concat()).collect()
}
