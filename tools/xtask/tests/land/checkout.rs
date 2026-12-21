// SPDX-License-Identifier: Apache-2.0
//! Check 0: `land` runs only as the code of `main`, from a checkout that
//! holds nothing else.
//!
//! What git answers here is what git printed in a scratch repository: for
//! an untracked file and a changed one, `git status --porcelain
//! --untracked-files=all`; for a file marked `skip-worktree` and one marked
//! `assume-unchanged`, `git ls-files -v`, which tags the first `S`, the
//! second `h`, and a file with no mark `H`. The test cannot show what the
//! words `--untracked-files=all` do on a machine set to leave untracked
//! files out: it holds that `land` says them.

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{LAND, MAIN, git, key, landable, refusal, straight};

/// The move that clears a checkout at another commit, or with other paths.
const MOVE: &str = "Run it from a clean checkout of `main`: `git switch main`, then `git pull --ff-only`; keep the merge's message in a file outside the checkout.";

/// A checkout that is not at the commit of `main` is refused before the pull request is read.
///
/// Scenario: the machine on which the pull request merges, but its checkout
/// is at another commit than the one GitHub gives for `main`, as a change's
/// branch is.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the root hub, that names both commits and
///   says that the `land` that runs is not the code of `main`, with the
///   move;
/// - the pull request is never read, and nothing is merged.
#[test]
fn a_checkout_that_is_not_at_the_commit_of_main_is_refused_before_the_pull_request_is_read() {
    let other = "9999999999999999999999999999999999999999";
    let fake = landable().answering("git rev-parse HEAD", exits(0, &format!("{other}\n")));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "AGENTS.md:1",
            &format!(
                "The checkout is at `{other}`, and `main` is at `{MAIN}` on GitHub, so the `land` that runs here is not the code of `main`."
            ),
            MOVE
        )]
    );
    assert!(!fake.ran(key::VIEW));
    assert!(!fake.ran(key::MERGE));
}

/// A checkout that holds a path that differs from its commit is refused, an untracked file among them.
///
/// Scenario: the machine on which the pull request merges, at the commit of
/// `main`, but git reports two paths of the checkout: a changed file of the
/// tool, and an untracked file.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the root hub, that counts the two paths and
///   names the first, with the move;
/// - nothing is merged.
#[test]
fn a_checkout_that_holds_a_path_that_differs_from_its_commit_is_refused() {
    let fake = landable().answering(
        "git status --porcelain",
        exits(0, " M tools/xtask/src/lib.rs\n?? build.rs\n"),
    );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "AGENTS.md:1",
            "The checkout holds 2 path(s) that differ from its commit, `M tools/xtask/src/lib.rs` first, so the `land` that runs here is not the code of `main`.",
            MOVE
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A checkout that holds a tracked file git is told to pass over is refused.
///
/// Scenario: the machine on which the pull request merges, at the commit of
/// `main`, where git reports no path that differs; but of its three tracked
/// files one is marked `skip-worktree` and one `assume-unchanged`, so that
/// git would report no change to either.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the root hub, that counts the two files and
///   names the first as git tags it, with the move that clears each mark;
/// - nothing is merged.
#[test]
fn a_checkout_that_holds_a_tracked_file_git_is_told_to_pass_over_is_refused() {
    let fake = landable().answering(
        "git ls-files -v",
        exits(0, "H Cargo.toml\nS skipped.txt\nh tracked.txt\n"),
    );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "AGENTS.md:1",
            "The checkout holds 2 tracked file(s) that git is told to pass over, `S skipped.txt` first as `git ls-files -v` tags it, so a change to one would not show, and the `land` that runs here may not be the code of `main`.",
            "Run it from a fresh clone of `main`, or clear each mark: `git update-index --no-assume-unchanged <path>`, then `git update-index --no-skip-worktree <path>`."
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// The commit of `main` is GitHub's answer, and git is asked three things of the checkout, in these words.
///
/// Scenario: the machine on which the pull request merges, of commits with
/// no merge; its checkout's own remote-tracking branch, were it asked, would
/// name another commit than GitHub does.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - git is started three times and no more: for the checkout's commit,
///   for its state with `--untracked-files=all` stated, and for its tracked
///   files with their tags. Nothing is fetched, and no branch, log or
///   difference of the checkout is read.
#[test]
fn the_commit_of_main_is_github_s_and_git_is_asked_three_things_of_the_checkout_in_these_words() {
    let fake = landable()
        .answering(key::COMMITS, exits(0, &straight()))
        .answering(
            "origin/main",
            exits(0, "9999999999999999999999999999999999999999\n"),
        );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        git(&fake),
        [
            "git rev-parse HEAD",
            "git status --porcelain --untracked-files=all",
            "git ls-files -v"
        ]
    );
}

/// The checkout is read by a git that is only asked.
///
/// Scenario: the machine on which the pull request merges, of commits with
/// no merge.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - each of the three questions it asks git of the checkout is started
///   with git's optional locks off, so that none writes the index back.
#[test]
fn the_checkout_is_read_by_a_git_that_is_only_asked() {
    let fake = landable().answering(key::COMMITS, exits(0, &straight()));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(git(&fake).len(), 3);
    assert_eq!(
        fake.found("git ", "GIT_OPTIONAL_LOCKS"),
        vec![Some("0".to_owned()); 3]
    );
}
