// SPDX-License-Identifier: Apache-2.0
//! A checkout's state, asked of git: its head, its branch, the paths that
//! differ from its commit, and whether its index holds an unmerged path.
//!
//! `cargo xtask land` and the hooks each ask these of the checkout they
//! run in. Each question is asked here, once, the one way ([`ask_git`]): so
//! the two commands read one state by one question, and none writes the
//! index back as it answers.
//!
//! **This repository** has one meaning for the two commands too: the one
//! that `repository` of the manifest at the checkout's root names
//! ([`repository`]), whatever the checkout's remotes say and whatever
//! repository the caller's environment names. It is read as `owner/name`,
//! the last two parts of the address: the host is `gh`'s own choice, by its
//! configuration or a `GH_HOST` of the caller's.

use std::path::Path;

use crate::system::{System, Unanswered, ask_git};

/// The question for the paths that differ from the checkout's commit. It
/// states `--untracked-files=all` itself: a machine's own setting can make
/// a bare `git status` leave untracked files out.
const STATUS: [&str; 3] = ["status", "--porcelain", "--untracked-files=all"];

/// Returns the commit that the checkout at `root` is at.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn head(system: &dyn System, root: &Path) -> Result<String, Unanswered> {
    ask_git(system, &["rev-parse", "HEAD"], root).map(|output| output.stdout.trim().to_owned())
}

/// Returns the branch that is checked out at `root`; none on a detached
/// head, for which git exits other than 0 and prints nothing, and none
/// where git did not answer: its callers are the hooks, to which a git that
/// does not answer says nothing, so that each reads both as no branch.
#[must_use]
pub fn branch(system: &dyn System, root: &Path) -> Option<String> {
    let asked = ["symbolic-ref", "--quiet", "--short", "HEAD"];
    let output = ask_git(system, &asked, root).ok()?;
    let name = output.stdout.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Returns each path of the checkout at `root` that differs from its
/// commit, an untracked file among them, as `git status --porcelain` prints
/// its line.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn differing(system: &dyn System, root: &Path) -> Result<Vec<String>, Unanswered> {
    ask_git(system, &STATUS, root).map(|output| {
        output
            .stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect()
    })
}

/// Returns whether the index of the checkout at `root` holds an unmerged
/// path, as after a merge, a cherry-pick or a popped stash that stopped at
/// a conflict.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn unmerged(system: &dyn System, root: &Path) -> Result<bool, Unanswered> {
    ask_git(system, &["ls-files", "--unmerged"], root)
        .map(|output| !output.stdout.trim().is_empty())
}

/// Returns `owner/name` of a repository's address, in lower case: its last
/// two parts, whatever the host and the protocol.
#[must_use]
pub fn owner_name(address: &str) -> Option<String> {
    let address = address.trim().trim_end_matches('/');
    let address = address.strip_suffix(".git").unwrap_or(address);
    let mut parts = address.rsplit(['/', ':']);
    let (name, owner) = (parts.next()?, parts.next()?);
    (!name.is_empty() && !owner.is_empty()).then(|| format!("{owner}/{name}").to_lowercase())
}

/// Returns this repository, as `owner/name` in lower case: what
/// `repository` of the manifest at `root` states; none where the manifest
/// cannot be read or states none.
#[must_use]
pub fn repository(system: &dyn System, root: &Path) -> Option<String> {
    address(system, root).as_deref().and_then(owner_name)
}

/// Returns this repository's address as `repository` of the manifest at
/// `root` states it; none where the manifest cannot be read or states none.
#[must_use]
pub fn address(system: &dyn System, root: &Path) -> Option<String> {
    let manifest = system.read(&root.join("Cargo.toml")).ok()?;
    manifest.lines().find_map(|line| {
        let address = line.trim().strip_prefix("repository = \"")?;
        address.strip_suffix('"').map(str::to_owned)
    })
}
