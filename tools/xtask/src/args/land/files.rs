// SPDX-License-Identifier: Apache-2.0
//! The files that a pull request changes, read whole or not at all: check 3
//! asks them for the release's signers, and the merge for a held path and
//! for what is walked.
//!
//! GitHub lists at most [`LISTED`] files of a pull request, by its REST
//! interface and by its GraphQL one, and counts them all. A pull request of
//! no more files than that is read from GitHub's list
//! ([`Github::files`](super::github::Github::files)). One of more is read
//! from git, by the ids that GitHub gave: every path that differs between
//! the head that `land` holds the merge to and the head's merge base with
//! `main`'s commit, which check 0 holds the checkout to. The head is fetched
//! first where the checkout lacks it, as for a merge ([`merges::fetched`]).
//!
//! git is asked with no detection of renames, so a renamed file is two
//! paths, its earlier one among them: a rename away from a path never hides
//! that path. It compares two trees: neither the index's content nor a file
//! of the checkout enters the list. It is told to ignore no submodule: else
//! an entry of the checkout's `.gitmodules`, or a setting, could keep a
//! changed submodule out of the list.
//!
//! A git that does not answer is a tool's failure, and so are two commits
//! with no merge base, or with several, which git refuses. GitHub counts a
//! renamed file once, so git's paths are never fewer than GitHub's count: a
//! list that is shorter is not whole, and is a tool's failure too.

use std::path::Path;

use crate::finding::ToolFailure;
use crate::system::{Invocation, System, ask_plain};

use super::github::{Changed, Github, Pull};
use super::merges;

/// The most files of a pull request that GitHub lists.
pub const LISTED: u64 = 3_000;

/// Returns every file that `pull` changes: GitHub's list, or git's where
/// the pull request changes more files than GitHub lists; `main` is the
/// commit that `main` is at.
///
/// # Errors
///
/// Returns a failure of `gh` or of `git` when the list cannot be read whole.
pub fn changed(
    github: &Github<'_>,
    system: &dyn System,
    root: &Path,
    main: &str,
    pull: &Pull,
) -> Result<Vec<Changed>, ToolFailure> {
    if pull.changed <= LISTED {
        return github.files(pull);
    }
    merges::fetched(system, root, &github.address()?, &[&pull.head])?;
    by_git(system, root, main, pull)
}

/// Returns every path that differs between the head of `pull`, which the
/// repository at `root` holds, and its merge base with `main`, by plain git:
/// a renamed file as its earlier path and its later one.
///
/// # Errors
///
/// Returns a failure of `git` when it does not answer, or gives fewer paths
/// than GitHub counts files.
pub fn by_git(
    system: &dyn System,
    root: &Path,
    main: &str,
    pull: &Pull,
) -> Result<Vec<Changed>, ToolFailure> {
    let args = [
        "diff-tree",
        "-r",
        "--name-only",
        "--no-renames",
        "--ignore-submodules=none",
        "-z",
        "--merge-base",
        main,
        &pull.head,
    ];
    let output = ask_plain(system, &args, root, &[0]).map_err(|unanswered| {
        merges::failed(&unanswered, "the files the pull request changes were read")
    })?;
    let files: Vec<Changed> = (output.stdout.split('\0'))
        .filter(|path| !path.is_empty())
        .map(|path| Changed {
            path: path.to_owned(),
            earlier: None,
        })
        .collect();
    if u64::try_from(files.len()).is_ok_and(|listed| listed >= pull.changed) {
        return Ok(files);
    }
    Err(ToolFailure::new(
        "git",
        &format!(
            "`git diff-tree` lists {} path(s) that the pull request #{} changes, and GitHub counts {} file(s), so the list is not whole",
            files.len(),
            pull.number,
            pull.changed
        ),
        &format!(
            "Run `{}` in the checkout to read what it lists, and `gh pr view {} --json changedFiles,headRefOid` to read what GitHub counts",
            Invocation::plain(&args, root, &[]).shown(),
            pull.number
        ),
    ))
}
