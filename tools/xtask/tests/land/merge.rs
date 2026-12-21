// SPDX-License-Identifier: Apache-2.0
//! The merge: its whole command line, the owners' bypass, GitHub's own
//! refusal, and `--check`.
//!
//! No merge was started to write these: the merge is proved on the fake
//! alone. What `gh` says when GitHub refuses a merge is made by hand, since
//! recording it would take a merge that fails; `land` reads none of its
//! words, and gives them as they are. Dependabot's change to a held path is
//! its recorded pull request with one path changed by hand: none that
//! touches a held path was there to record.

use xtask::finding::Exit;

use crate::fake::{Answer, exits, run};
use crate::{COMPOSED, HEAD, LAND, MERGE, NOT_MERGED, TITLE, Viewed, key, landable, refusal};

/// Returns the merge's command line, with `after` behind the message.
fn merge_line(after: &str) -> String {
    format!(
        "gh pr merge 12 --squash --match-head-commit {HEAD} --subject {TITLE} (#12) --body {COMPOSED}{after}"
    )
}

/// The note that says a merge goes through the owners' bypass.
const BYPASS: &str = "note: The merge of the pull request #12 goes through the owners' bypass (`--admin`): Dependabot opened it and it changes the held path `/tools/xtask/`, so GitHub asks a code owner's approval of it, and `GOVERNANCE.md` has an agent merge such a change through that bypass.";

/// The pull request merges by squash at the head GitHub gave, with the trailers of its own commits, and no bypass.
///
/// Scenario: the machine on which the pull request merges: a code owner
/// opened it, it changes a file of the tool, a held path, and a page; its
/// commits are one with a `Test-Change` trailer, a merge of `main` into the
/// branch that carries one of its own, and its head. The checkout is at the
/// commit of `main`, another than the pull request's head.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it starts one merge: by squash, at the pull request's head as GitHub
///   gave it, with the title and the number as its subject, and as its
///   message the file's text with the two trailers of the pull request's
///   commits, the merge commit's after the first commit's, at the top of
///   its last paragraph; there is no `--admin`;
/// - it prints the merge's commit on standard output, and no note.
#[test]
fn the_pull_request_merges_by_squash_at_github_s_head_with_its_own_trailers_and_no_bypass() {
    let fake = landable();

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines(key::MERGE), [merge_line("")]);
    assert_eq!(run.out, [format!("merged={MERGE}")]);
    assert_eq!(run.err, Vec::<String>::new());
}

/// A change of Dependabot's to a held path merges through the owners' bypass, and a note says so.
///
/// Scenario: the machine on which the pull request merges, but Dependabot
/// opened the pull request. What varies is how it touches a held path: it
/// changes a file of the tool; and it renames a file out of the tool's
/// folder to a path that is not held.
///
/// Expected behavior:
/// - each exits 0;
/// - each starts one merge, the same as a code owner's but for `--admin` at
///   its end;
/// - each says in a note that the merge goes through the owners' bypass,
///   for which held path, and why.
#[test]
fn a_change_of_dependabot_s_to_a_held_path_merges_through_the_owners_bypass_and_says_so() {
    let renamed = "{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n{\"filename\":\"docs/moved.md\",\"previous_filename\":\"tools/xtask/moved.md\"}\n";
    for files in [crate::FILES, renamed] {
        let fake = landable()
            .answering(key::VIEW, Viewed::default().dependabot().printed())
            .answering(key::FILES, exits(0, files));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Clean);
        assert_eq!(fake.lines(key::MERGE), [merge_line(" --admin")]);
        assert_eq!(run.err, [BYPASS]);
    }
}

/// A change of Dependabot's to no held path merges with no bypass.
///
/// Scenario: the machine on which the pull request merges, but Dependabot
/// opened the pull request, which changes a page and a crate's manifest
/// that is not the root's: no held path, and nothing that is walked.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it starts one merge, with no `--admin`;
/// - it prints no note.
#[test]
fn a_change_of_dependabot_s_to_no_held_path_merges_with_no_bypass() {
    let files = "{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n{\"filename\":\"crates/cli/cli/Cargo.toml\",\"previous_filename\":null}\n";
    let fake = landable()
        .answering(key::VIEW, Viewed::default().dependabot().printed())
        .answering(key::FILES, exits(0, files));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines(key::MERGE), [merge_line("")]);
    assert_eq!(run.err, Vec::<String>::new());
}

/// GitHub's refusal of the merge is a finding with its words, all that `gh` printed, never a tool's failure, and no walk starts.
///
/// Scenario: the machine on which the pull request merges, whose change
/// touches the kernel, so that a walk would follow a merge; but `gh` exits 1
/// from the merge with two lines on standard error, GitHub's reason and a
/// hint, and the pull request is still open after it.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding at `GOVERNANCE.md` that says GitHub did not merge
///   the pull request at its head, gives both lines that `gh` printed, and
///   names the move: mend it and run `land` again;
/// - it prints no tool's failure;
/// - no walk is started.
#[test]
fn github_s_refusal_of_the_merge_is_a_finding_with_its_words_and_no_walk_starts() {
    let said = "X Pull request #12 is not mergeable: the base branch policy prohibits the merge.\nTo have the pull request merged after all the requirements have been met, add the `--auto` flag.";
    let kernel = "{\"filename\":\"crates/contexts/plane/domain/kernel/src/lib.rs\",\"previous_filename\":null}\n{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n";
    let fake = landable()
        .answering(key::FILES, exits(0, kernel))
        .answering(
            key::MERGE,
            Answer::Exits(1, String::new(), format!("{said}\n")),
        )
        .answering(key::MERGED, exits(0, NOT_MERGED));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "GOVERNANCE.md:1",
            &format!(
                "GitHub did not merge the pull request #12 at `{HEAD}`. `gh` said: {}",
                said.replace('\n', " ")
            ),
            "Mend what it names, and run `cargo xtask land 12` again; `gh pr view 12 --json mergeStateStatus,mergeable` says what GitHub holds against the merge."
        )]
    );
    assert_eq!(run.err, Vec::<String>::new());
    assert!(!fake.ran(key::WALK));
}

/// `--check` says that the pull request would merge, and merges nothing, marks nothing ready and starts no walk.
///
/// Scenario: the machine on which the pull request merges, whose change
/// touches a model, so that a walk would follow a merge; `land` is given
/// `--check`.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it prints one line, that it would merge the pull request's head;
/// - it starts no merge, no `gh pr ready`, no read of whether the pull
///   request merged, and no walk.
#[test]
fn check_says_it_would_merge_and_merges_nothing_marks_nothing_ready_and_starts_no_walk() {
    let model = "{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n{\"filename\":\"models/reference/kernel/door.py\",\"previous_filename\":null}\n";
    let fake = landable().answering(key::FILES, exits(0, model));

    let run = run(&format!("{LAND} --check"), &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, [format!("would-merge={HEAD}")]);
    assert!(!fake.ran(key::MERGE));
    assert!(!fake.ran("gh pr ready"));
    assert!(!fake.ran(key::MERGED));
    assert!(!fake.ran(key::WALK));
}

/// A landing starts `gh` with these words, in this order, and nothing else.
///
/// Scenario: the machine on which the pull request merges. Each line below
/// is one that was run as written against a repository on GitHub, from a
/// checkout of it, with a real pull request's number and commits in place
/// of the made ones, and answered in the shape the tests give; the merge
/// alone was never run.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it starts `gh` ten times: the commit of `main`; the pull request with
///   its comments; its files, whole; the runs of its head, whole; the jobs
///   of the run that decides, whole; how far the head is behind `main`; its
///   review threads; its commits, whole; the merge; and the pull request's
///   state after it. Each list is asked page after page, and cut to the
///   fields `land` reads.
#[test]
fn a_landing_starts_gh_with_these_words_in_this_order() {
    let fake = landable();

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("gh "),
        [
            "gh api repos/{owner}/{repo}/commits/main --jq .sha".to_owned(),
            "gh pr view 12 --json number,title,state,isDraft,baseRefName,headRefOid,changedFiles,author,comments".to_owned(),
            "gh api repos/{owner}/{repo}/pulls/12/files?per_page=100 --paginate --jq .[] | {filename, previous_filename}".to_owned(),
            format!(
                "gh api repos/{{owner}}/{{repo}}/actions/runs?head_sha={HEAD}&per_page=100 --paginate --jq .workflow_runs[] | {{id, path, event, status, conclusion, run_started_at}}"
            ),
            "gh api repos/{owner}/{repo}/actions/runs/101/jobs?filter=latest&per_page=100 --paginate --jq .jobs[] | {name, conclusion}".to_owned(),
            format!("gh api repos/{{owner}}/{{repo}}/compare/main...{HEAD} --jq .behind_by"),
            "gh api graphql -F owner={owner} -F name={repo} -F number=12 -f query=query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { totalCount nodes { isResolved path line } } } } }".to_owned(),
            "gh api repos/{owner}/{repo}/pulls/12/commits?per_page=100 --paginate --jq .[] | {sha, message: .commit.message, tree: .commit.tree.sha, parents: [.parents[].sha]}".to_owned(),
            merge_line(""),
            "gh pr view 12 --json state,mergeCommit".to_owned(),
        ]
    );
}
