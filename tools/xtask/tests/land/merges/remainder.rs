// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask remainder READ HEAD` over the fake machine: its calls, its
//! answers, and the ids it refuses. What it shows on git itself, a driver's
//! merge and the change's own attributes among it, is
//! `tests/system/plain.rs`'s.

use xtask::finding::Exit;

use super::{PLAIN, address};
use crate::fake::{Fake, exits, run, tool_lines};
use crate::{FIRST, HEAD, MAIN, MERGE_OF_MAIN, MERGED_TREE, key, landable};

/// What `rev-list --reverse --format=%B` printed of the two commits that the
/// head holds and neither the commit read nor `main` holds: the merge of
/// `main` and the head, each after its id.
fn messages() -> String {
    format!(
        "commit {MERGE_OF_MAIN}\nMerge `main` into the branch\n\ncommit {HEAD}\nfix(verify): the note names the stage\n\n"
    )
}

/// The line above the messages.
const ABOVE: &str = "The message of each commit that `2222222222` holds and neither `4444444444` nor `main` holds, oldest first, each after its id; `land` gathers their trailers into `main`:";

/// Returns the lines that `remainder` prints of the messages: the line
/// above them, then each line of [`messages`].
fn shown_messages() -> Vec<String> {
    let mut shown = vec![ABOVE.to_owned()];
    shown.extend(messages().trim_end().lines().map(str::to_owned));
    shown
}

/// The command line, the commit that was read being the branch's first.
fn line() -> String {
    format!("remainder {FIRST} {HEAD}")
}

/// The machine on which the head is the commit that was read with `main`
/// merged in by git alone: each id peels to itself, the head holds `main`'s
/// commit, the diff of the two trees is empty, and the head holds the merge
/// and itself past the commit read and `main`.
fn merged_alone() -> Fake {
    landable()
        .answering(
            &format!("rev-parse --verify --quiet {FIRST}"),
            exits(0, &format!("{FIRST}\n")),
        )
        .answering(
            &format!("rev-parse --verify --quiet {HEAD}"),
            exits(0, &format!("{HEAD}\n")),
        )
        .answering(
            &format!("merge-base {HEAD} {MAIN}"),
            exits(0, &format!("{MAIN}\n")),
        )
        .answering(key::DIFF_TREE, exits(0, ""))
        .answering("rev-list", exits(0, &messages()))
}

/// A head that is the commit read with `main` merged in by git alone is said so in one line, after these calls of plain git.
///
/// Scenario: the machine on which the head's tree is plain git's own merge
/// of the commit that was read with the `main` the head holds, `main`'s
/// commit on GitHub.
///
/// Expected behavior:
/// - it exits 0 and prints one line that names the head, the commit read
///   and `main`'s commit, each by ten characters, and says that nothing in
///   the head came from elsewhere; then a line, and the message of each
///   commit that the head holds and neither the commit read nor `main`
///   holds, as git printed them;
/// - plain git is asked whether the checkout holds each id, then for each
///   given id's commit, the merge base of the head and `main`, its own merge
///   of the commit read with that base and the diff of that tree against the
///   head's, each reading attributes from the base, then the messages, in
///   that order and these words; nothing is fetched.
#[test]
fn a_head_that_is_the_commit_read_with_main_merged_in_by_git_alone_is_said_so_in_one_line() {
    let fake = merged_alone();

    let run = run(&line(), &fake);

    assert_eq!(run.exit, Exit::Clean);
    let mut shown = vec![
        "`2222222222` is git's own merge of `4444444444` with `main` at `1111111111`: nothing in it came from elsewhere.".to_owned(),
    ];
    shown.extend(shown_messages());
    assert_eq!(run.out, shown);
    assert_eq!(
        fake.lines(PLAIN),
        [
            format!("{PLAIN} cat-file -e {FIRST}"),
            format!("{PLAIN} cat-file -e {HEAD}"),
            format!("{PLAIN} cat-file -e {MAIN}"),
            format!("{PLAIN} rev-parse --verify --quiet {FIRST}^{{commit}}"),
            format!("{PLAIN} rev-parse --verify --quiet {HEAD}^{{commit}}"),
            format!("{PLAIN} merge-base {HEAD} {MAIN}"),
            format!(
                "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages {FIRST} {MAIN}"
            ),
            format!(
                "{PLAIN} --attr-source={MAIN} diff-tree -p --no-ext-diff --no-textconv {MERGED_TREE} {HEAD}^{{tree}}"
            ),
            format!("{PLAIN} rev-list --reverse --format=%B {HEAD} ^{FIRST} ^{MAIN}"),
        ]
    );
    assert!(!fake.ran(key::FETCH));
}

/// A head that differs from git's own merge prints a line and the diff, and the ids the checkout lacks are fetched at once.
///
/// Scenario: the same machine, but the checkout lacks the commit read and
/// `main`'s, and the diff of plain git's own merge against the head's tree
/// changes one line of `a.rs`.
///
/// Expected behavior:
/// - it exits 0, and prints a line that says the head differs from git's
///   own merge and that each part is read before a record names the head,
///   then the diff as git printed it, then the messages;
/// - the two ids it lacks are fetched in one fetch, in these words, from the
///   address the root manifest states.
#[test]
fn a_head_that_differs_from_git_s_own_merge_prints_a_line_and_the_diff() {
    let diff = "diff --git a/a.rs b/a.rs\nindex 1111111..2222222 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-<<<<<<< ours\n+fn a() {}\n";
    let fake = merged_alone()
        .answering(&format!("cat-file -e {FIRST}"), exits(1, ""))
        .answering(&format!("cat-file -e {MAIN}"), exits(1, ""))
        .answering(key::DIFF_TREE, exits(0, diff));

    let run = run(&line(), &fake);

    assert_eq!(run.exit, Exit::Clean);
    let mut shown = vec![
        "`2222222222` differs from git's own merge of `4444444444` with `main` at `1111111111`, as follows; each part is read before a record names the head.".to_owned(),
    ];
    shown.extend(diff.lines().map(str::to_owned));
    shown.extend(shown_messages());
    assert_eq!(run.out, shown);
    assert_eq!(
        fake.lines(key::FETCH),
        [format!(
            "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {FIRST} {MAIN}",
            address()
        )]
    );
}

/// A head that is the tree git's own merge writes at a conflict that names no file is said so in one line, and no message follows where no commit is the head's alone.
///
/// Scenario: the same machine, but plain git's own merge of the commit read
/// with the base stops at a conflict that names no file, exiting 1 with the
/// tree the head has, and no commit is held by the head alone.
///
/// Expected behavior:
/// - it exits 0, and prints one line, which says the head is the tree of
///   git's own merge, that the merge stops at a conflict that names no file,
///   and that whoever made the head settled it; no line of messages.
#[test]
fn a_head_that_is_the_tree_of_a_conflict_that_names_no_file_is_said_so_in_one_line() {
    let fake = merged_alone()
        .answering(key::MERGE_TREE, exits(1, &format!("{MERGED_TREE}\n")))
        .answering("rev-list", exits(0, ""));

    let run = run(&line(), &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        run.out,
        [
            "`2222222222` is the tree of git's own merge of `4444444444` with `main` at `1111111111`, but that merge stops at a conflict that names no file, such as a folder that one side renamed and the other added to: whoever made the head settled it, and it is read before a record names the head."
        ]
    );
}

/// An id that is short, a tag's or no commit's is refused, and nothing is shown.
///
/// Scenario: `remainder` given the commit read by seven characters; given
/// one id alone; given a full id that git peels to another commit, as a
/// tag's id is; and given one that git peels to nothing.
///
/// Expected behavior:
/// - each exits 2 with no line on standard output, and one failure of the
///   tool's own, exactly these: the short id and the one id are refused
///   before anything is asked, the tag's and the one that is no commit's
///   after git was asked;
/// - each fix says how to give a commit's own full id, or the usage.
#[test]
fn an_id_that_is_short_a_tag_s_or_no_commit_s_is_refused_and_nothing_is_shown() {
    let tag = merged_alone().answering(
        &format!("rev-parse --verify --quiet {FIRST}"),
        exits(0, &format!("{MAIN}\n")),
    );
    let nothing =
        merged_alone().answering(&format!("rev-parse --verify --quiet {HEAD}"), exits(1, ""));
    let own = "Give each commit's own full id, which `git rev-parse <name>^{commit}` prints.";
    let cases = [
        (
            format!("remainder 4444444 {HEAD}"),
            merged_alone(),
            format!(
                "tool `xtask` failed: `4444444` is no commit's full id: `remainder` takes the forty characters git prints. — fix: {own}"
            ),
        ),
        (
            format!("remainder {FIRST}"),
            merged_alone(),
            "tool `xtask` failed: `remainder` is given 1 id(s), and takes two: the commit that was read, then the head. — fix: Run `cargo xtask remainder READ HEAD`.".to_owned(),
        ),
        (
            line(),
            tag,
            format!(
                "tool `xtask` failed: `{FIRST}` is no commit's own id: it peels to the commit `{MAIN}`, so it is a tag's. — fix: {own}"
            ),
        ),
        (
            line(),
            nothing,
            format!("tool `xtask` failed: `{HEAD}` is no commit's id. — fix: {own}"),
        ),
    ];

    for (asked, fake, refused) in cases {
        let run = run(&asked, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{asked}");
        assert_eq!(run.out, Vec::<String>::new(), "{asked}");
        assert_eq!(tool_lines(&run.err), [refused.as_str()], "{asked}");
        assert!(!fake.ran(key::MERGE_TREE), "{asked}");
    }
}
