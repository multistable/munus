// SPDX-License-Identifier: Apache-2.0
//! Check 8: what the file of the merge's message may bring, and how it must
//! end.
//!
//! The commits are in the shape that the call for a pull request's commits
//! printed; the commits that carry a sign-off and no attribution are as
//! Dependabot's one recorded commit carries them.

use serde_json::json;
use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{HEAD, LAND, MAIN, MESSAGE, TITLE, key, landable, refusal};

/// The tree of the one commit of the pull requests here.
const TREE: &str = "2ee2222222222222222222222222222222222222";

/// A file that brings a trailer of the commits' own, or a sign-off, is refused at each such line.
///
/// Scenario: the machine on which the pull request merges, but the file of
/// the merge's message holds, in its last paragraph, a `Test-Change` line, a
/// `Known-Finding` line in lower case and a `Signed-off-by` line, above its
/// `Co-Authored-By` line.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints three findings, at lines 3, 4 and 5 of the file: the first
///   two say that `land` gathers those from the pull request's commits, the
///   third that a sign-off is a person's on their own commit, each with the
///   move that takes the line out;
/// - nothing is merged.
#[test]
fn a_file_that_brings_a_trailer_of_the_commits_own_or_a_sign_off_is_refused_at_each_line() {
    let text = "A stage says why it did not run.\n\nTest-Change: a.rs::old it moved\nknown-finding: SIZE \"a.rs\" kept for now\nSigned-off-by: A Person\nCo-Authored-By: A Model\n";
    let fake = landable().with_file(MESSAGE.0, text);

    let run = run(LAND, &fake);

    let gathers = |key: &str| {
        format!(
            "The merge's message holds a `{key}` line, and `land` gathers those from the pull request's commits, so the file's own would name what no commit answers for."
        )
    };
    let out = "Take the line out of the file.";
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            refusal("/m/message.txt:3", &gathers("Test-Change"), out),
            refusal("/m/message.txt:4", &gathers("Known-Finding"), out),
            refusal(
                "/m/message.txt:5",
                "The merge's message holds a `Signed-off-by` line, and a sign-off is a person's on their own commit, which a merge's message cannot give.",
                out
            ),
        ]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A last paragraph that holds the attribution line beside prose is refused, since git would read no trailer of it.
///
/// Scenario: the machine on which the pull request merges, but the file of
/// the merge's message is one paragraph: a line of prose, and the
/// `Co-Authored-By` line right under it.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the line of prose, that says the last
///   paragraph holds its `Co-Authored-By` line beside a line that is no
///   trailer, with the move that puts an empty line above it;
/// - nothing is merged.
#[test]
fn a_last_paragraph_that_holds_the_attribution_line_beside_prose_is_refused() {
    let text = "A stage says why it did not run.\nCo-Authored-By: A Model\n";
    let fake = landable().with_file(MESSAGE.0, text);

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "/m/message.txt:1",
            "The last paragraph of the merge's message holds its `Co-Authored-By` line beside a line that is no trailer, so git would read no trailer of the merge.",
            "Put an empty line above the `Co-Authored-By` line."
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A message that ends with no attribution line is refused where a commit of the pull request carries one.
///
/// Scenario: the machine on which the pull request merges, whose commits
/// each carry a `Co-Authored-By` line, but the file of the merge's message
/// is two lines of prose and no trailer.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the file's last line, that says the message
///   ends with no `Co-Authored-By` line and a commit carries one, with the
///   move that ends the file with it;
/// - nothing is merged.
#[test]
fn a_message_that_ends_with_no_attribution_line_is_refused_where_a_commit_carries_one() {
    let text = "A stage says why it did not run.\nIts note was empty.\n";
    let fake = landable().with_file(MESSAGE.0, text);

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "/m/message.txt:2",
            "The merge's message ends with no `Co-Authored-By` line, and a commit of the pull request carries one.",
            "End the file with the `Co-Authored-By` line that names the model that wrote the change, in a paragraph of its own, as `CONTRIBUTING.md` says under \"Who answers for a contribution\"."
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A message with no attribution line merges where no commit carries one, and its trailers are a paragraph of their own.
///
/// Scenario: the machine on which the pull request merges, but its one
/// commit carries a sign-off, a `Known-Finding` trailer and no
/// `Co-Authored-By` line, and the file of the merge's message is one line of
/// prose.
///
/// Expected behavior:
/// - `land` exits 0;
/// - the merge is asked for with the file's line, an empty line, and the
///   commit's `Known-Finding` trailer as the message: the sign-off of the
///   commit is not carried.
#[test]
fn a_message_with_no_attribution_line_merges_where_no_commit_carries_one() {
    let commit = json!({"message": "chore(deps): bump a crate\n\nKnown-Finding: SIZE \"a.rs\" kept for now\nSigned-off-by: an app\n", "parents": [MAIN], "sha": HEAD, "tree": TREE});
    let fake = landable()
        .with_file(MESSAGE.0, "A crate moves to its next version.\n")
        .answering(key::COMMITS, exits(0, &format!("{commit}\n")));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines(key::MERGE),
        [format!(
            "gh pr merge 12 --squash --match-head-commit {HEAD} --subject {TITLE} (#12) --body A crate moves to its next version.\n\nKnown-Finding: SIZE \"a.rs\" kept for now\n"
        )]
    );
}

/// A trailer that stands outside a commit's last paragraph is carried into the merge's message, with a note.
///
/// Scenario: the machine on which the pull request merges, but its one
/// commit carries a `Test-Change` line in the body of its message, above a
/// last paragraph that holds its `Co-Authored-By` line alone, so that git
/// read no `Test-Change` trailer on the branch.
///
/// Expected behavior:
/// - `land` exits 0;
/// - the merge's message holds the line at the top of the file's last
///   paragraph, above the `Co-Authored-By` line;
/// - a note on standard error names the commit by the first ten characters
///   of its id and says that no stage read the line on the branch.
#[test]
fn a_trailer_outside_a_commit_s_last_paragraph_is_carried_into_the_message_with_a_note() {
    let commit = json!({"message": "fix(verify): a stage says why\n\nTest-Change: a.rs::old it moved\n\nCo-Authored-By: A Model\n", "parents": [MAIN], "sha": HEAD, "tree": TREE});
    let fake = landable().answering(key::COMMITS, exits(0, &format!("{commit}\n")));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines(key::MERGE),
        [format!(
            "gh pr merge 12 --squash --match-head-commit {HEAD} --subject {TITLE} (#12) --body A stage that did not run printed no note, so it read as one that passed.\n\nTest-Change: a.rs::old it moved\nCo-Authored-By: A Model\n"
        )]
    );
    assert_eq!(
        run.err,
        [
            "note: The commit `2222222222` carries a `Test-Change` line outside the trailers of its message's last paragraph, where git reads none, so no stage read it on the branch; the merge's message holds it all the same."
        ]
    );
}
