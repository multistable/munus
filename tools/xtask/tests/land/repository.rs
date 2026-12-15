// SPDX-License-Identifier: Apache-2.0
//! Which repository `land` acts on: the one that `repository` of the root
//! manifest names, told to `gh` on every start, whatever the caller's
//! environment holds.

use xtask::finding::Exit;

use crate::fake::{run, tool_lines};
use crate::{LAND, key, landable};

/// Every start of `gh` carries the manifest's repository, and a `GH_REPO` of the caller's moves no call.
///
/// Scenario: the machine on which the pull request merges, whose root
/// manifest is the tree's own, started with `GH_REPO` naming another
/// repository in its environment.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - every `gh` it started, a dozen or so, was given `GH_REPO` on its own
///   start as the repository the manifest names, so that none was left to
///   the caller's.
#[test]
fn every_start_of_gh_carries_the_manifest_s_repository_and_a_gh_repo_of_the_caller_s_moves_no_call()
{
    let fake = landable().with_var("GH_REPO", "someone/other");

    let run = run(LAND, &fake);

    let told = fake.found("gh ", "GH_REPO");
    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));
    assert!(told.len() >= 9, "{told:?}");
    assert_eq!(told, vec![Some("multistable/munus".to_owned()); told.len()]);
}

/// A root manifest that names no repository is the tool's failure, and `gh` is never started.
///
/// Scenario: the machine on which the pull request merges, whose root
/// manifest states no `repository`.
///
/// Expected behavior:
/// - `land` exits 2 and prints nothing on standard output;
/// - its one tool line says that the manifest states no `repository`, with
///   the fix to state one;
/// - no `gh` was started, so nothing was read of GitHub and nothing merged.
#[test]
fn a_root_manifest_that_names_no_repository_is_the_tool_s_failure_and_gh_is_never_started() {
    let fake = landable().with_file("/r/Cargo.toml", "[workspace]\nmembers = []\n");

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `xtask` failed: The root `Cargo.toml` states no `repository`, so `land` cannot tell `gh` which repository this is. — fix: State `repository` in the root `Cargo.toml`, as an address whose last two parts are the owner and the name."
        ]
    );
    assert_eq!(fake.lines("gh "), Vec::<String>::new());
}
