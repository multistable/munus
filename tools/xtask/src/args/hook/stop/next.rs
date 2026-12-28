// SPDX-License-Identifier: Apache-2.0
//! The next step of a branch whose lints pass, read from git alone: work
//! that no commit holds, then commits that the branch's upstream does not
//! hold. Nothing asks GitHub.
//!
//! Each is said to the agent once, as one more round, and orders nothing:
//! no page of the tree has an agent commit or land what it was not asked
//! to, so the words state what git shows, name the skill, and leave the
//! turn to end. Where a check could not reach its far side, the same words
//! follow the sentence that names it ([`unreached`]).

use std::path::Path;

use crate::change::checkout;
use crate::finding::sentence;
use crate::system::System;

use super::super::git;
use super::COMMAND;

/// Returns the sentences that name `checks`, the checks that could not reach
/// their far side, and say who judges them.
#[must_use]
pub fn unreached(checks: &[&str]) -> String {
    let named: Vec<String> = checks.iter().map(|check| format!("`{check}`")).collect();
    format!(
        "These could not reach their far side here, so they were not judged: {}. CI judges them with its network.",
        named.join(", ")
    )
}

/// Returns how the words on a next step open, which go on with `rest`: that
/// the lints pass, or, where `checks` could not reach their far side, that
/// those that ran do.
fn opened(checks: &[&str], rest: &str) -> String {
    if checks.is_empty() {
        format!("The lints of `{COMMAND}` pass, and {rest}")
    } else {
        format!(
            "The lints of `{COMMAND}` that ran pass. {} {}",
            unreached(checks),
            sentence(rest)
        )
    }
}

/// Returns what is remembered and what is said of the next step of
/// `branch`, whose lints pass but for `checks`, which could not reach their
/// far side; `None` where the branch is pushed, and there is none.
#[must_use]
pub fn step(
    system: &dyn System,
    root: &Path,
    branch: &str,
    checks: &[&str],
) -> Option<(&'static str, String)> {
    if checkout::differing(system, root).is_ok_and(|paths| !paths.is_empty()) {
        return Some((
            "commit",
            opened(
                checks,
                "this tree holds work that no commit holds. If the change is finished, commit it as `to-a-pull-request.md` of the skill `shipping` says; if it is not, end the turn. This is said once for this tree.",
            ),
        ));
    }
    let upstream = [
        "rev-parse",
        "--abbrev-ref",
        "--symbolic-full-name",
        "@{upstream}",
    ];
    let ahead = if git(system, root, &upstream).is_some() {
        let count = git(system, root, &["rev-list", "--count", "@{upstream}..HEAD"])?;
        if count == "0" {
            return None;
        }
        format!("holds {count} commit(s) that its upstream does not hold")
    } else {
        "has no upstream".to_owned()
    };
    Some((
        "land",
        opened(
            checks,
            &format!(
                "the branch `{branch}` {ahead}. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
            ),
        ),
    ))
}
