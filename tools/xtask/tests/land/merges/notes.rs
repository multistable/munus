// SPDX-License-Identifier: Apache-2.0
//! What `land` notes of each merge of a pull request: one for each merge
//! that plain git does not make, with its files, in `--check` as in a
//! landing, and never a refusal.

use serde_json::json;
use xtask::finding::Exit;

use super::{OTHER_TREE, PLAIN, address, conflicted, listed};
use crate::fake::{exits, run};
use crate::{
    FIRST, HEAD, LAND, MAIN, MERGE_OF_MAIN, MERGED_TREE, commit, first, git, head, key, landable,
    merge_of_main, printed, straight,
};

/// The note of the merge of `main` into the branch where plain git's own
/// merge differs from it in `files`.
fn differs(files: &str) -> String {
    format!(
        "note: The commit `5555555555` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), does not give its tree: it differs in {files}. That part was written by a hand or a tool, and is read before a record names the head; `cargo xtask remainder <the commit that was read> {HEAD}` shows it with all else added since the read."
    )
}

/// A pull request with no merge gets no note, and git is asked nothing past check 0.
///
/// Scenario: the machine on which the pull request merges, whose commits are
/// its first and the head, neither a merge.
///
/// Expected behavior:
/// - `land` exits 0, having merged, with no note;
/// - git is started for check 0's three questions alone: nothing is
///   fetched, and no merge is judged.
#[test]
fn a_pull_request_with_no_merge_gets_no_note_and_git_is_asked_nothing_past_check_0() {
    let fake = landable().answering(key::COMMITS, exits(0, &straight()));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err, Vec::<String>::new());
    assert_eq!(
        git(&fake),
        [
            "git rev-parse HEAD",
            "git status --porcelain --untracked-files=all",
            "git ls-files -v"
        ]
    );
}

/// A merge of `main` that plain git makes gets no note, and is judged by plain git in these words.
///
/// Scenario: the machine on which the pull request merges: the checkout
/// holds the head, the merge's second parent is `main`'s commit, and plain
/// git's own merge of its parents gives the merge's tree, exiting 0.
///
/// Expected behavior:
/// - `land` exits 0, having merged, with no note;
/// - after check 0's three questions git is asked, each through plain git:
///   whether the checkout holds the head, whether the first parent is in
///   `main`'s history and then the second, and its own merge of the two,
///   reading attributes from the second, `main`'s commit; nothing is
///   fetched, and no two trees are compared.
#[test]
fn a_merge_of_main_that_plain_git_makes_gets_no_note_and_is_judged_by_plain_git_in_these_words() {
    let fake = landable();

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err, Vec::<String>::new());
    assert!(fake.ran(key::MERGE));
    assert_eq!(
        git(&fake)[3..],
        [
            format!("{PLAIN} cat-file -e {HEAD}"),
            format!("{PLAIN} merge-base --is-ancestor {FIRST} {MAIN}"),
            format!("{PLAIN} merge-base --is-ancestor {MAIN} {MAIN}"),
            format!(
                "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages -z {FIRST} {MAIN}"
            ),
        ]
    );
}

/// A merge whose conflict a hand or a tool resolved gets a note that names it and each file, and still merges.
///
/// Scenario: the machine on which the pull request merges, but plain git's
/// own merge of the merge's parents stops at a conflict in two files,
/// exiting 1 with a tree that holds the markers, and that tree differs from
/// the merge's in those two files: so a hand resolved them, or a merge
/// driver of the machine that made the merge did, as git itself shows in
/// `tests/system/plain.rs`.
///
/// Expected behavior:
/// - `land` exits 0, having merged at the head;
/// - its one note names the merge by its first ten characters and each
///   file, says that part was written and is read, and gives the command
///   that shows it, with the head;
/// - the files are asked of plain git, the two trees compared, reading
///   attributes from `main`'s commit.
#[test]
fn a_merge_whose_conflict_was_resolved_gets_a_note_naming_it_and_each_file_and_still_merges() {
    let fake = landable()
        .answering(
            key::MERGE_TREE,
            exits(
                1,
                &conflicted(&["tools/xtask/src/a.rs", "tools/xtask/src/b.rs"]),
            ),
        )
        .answering(
            key::DIFF_TREE,
            exits(
                0,
                &listed(&["tools/xtask/src/a.rs", "tools/xtask/src/b.rs"]),
            ),
        );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, [format!("merged={}", crate::MERGE)]);
    assert_eq!(
        run.err,
        [differs("`tools/xtask/src/a.rs`, `tools/xtask/src/b.rs`")]
    );
    assert_eq!(
        fake.lines(key::DIFF_TREE),
        [format!(
            "{PLAIN} --attr-source={MAIN} diff-tree -r --name-only --no-renames -z {OTHER_TREE} {MERGED_TREE}"
        )]
    );
}

/// Every merge is judged: of two, the one plain git does not make gets the one note.
///
/// Scenario: the machine on which the pull request merges, whose commits
/// are its first, a merge of `main` that a driver made, a second commit, a
/// second merge of `main` that plain git makes, and the head: plain git's own
/// merge of the first merge's parents stops at a conflict in `a.rs`, and of
/// the second's gives its tree.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - its one note names the first merge and `a.rs`; none names the second;
/// - plain git merged the parents of each, oldest first.
#[test]
fn every_merge_is_judged_and_of_two_the_one_plain_git_does_not_make_gets_the_one_note() {
    let second = "7777777777777777777777777777777777777777";
    let later = "8888888888888888888888888888888888888888";
    let again = json!({"message": "Merge `main` into the branch again\n", "parents": [second, MAIN], "sha": later, "tree": "8ee8888888888888888888888888888888888888"});
    let commits = printed(&[
        first(),
        merge_of_main(),
        commit(second, "fix(verify): one more\n", &[MERGE_OF_MAIN]),
        again,
        head(later),
    ]);
    let fake = landable()
        .answering(key::COMMITS, exits(0, &commits))
        .answering(&format!("{} {second}", key::ON_MAIN), exits(1, ""))
        .answering_in_turn(
            key::MERGE_TREE,
            vec![
                exits(1, &conflicted(&["a.rs"])),
                exits(0, "8ee8888888888888888888888888888888888888\0"),
            ],
        )
        .answering(key::DIFF_TREE, exits(0, &listed(&["a.rs"])));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err, [differs("`a.rs`")]);
    assert_eq!(
        fake.lines(key::MERGE_TREE),
        [
            format!(
                "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages -z {FIRST} {MAIN}"
            ),
            format!(
                "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages -z {second} {MAIN}"
            ),
        ]
    );
}

/// A merge that plain git makes clean but that carries a change of its own gets a note, its files shown visibly, and one whose tree's id alone differs gets its own.
///
/// Scenario: the machine on which the pull request merges, but plain git's
/// own merge of the merge's parents, which exits 0, gives another tree than
/// the merge's: the merge holds `src/own.rs`, which neither parent does,
/// and a file whose name holds an escape sequence and a carriage return;
/// then the same, but the comparison of the two trees lists no file, as
/// where the merge's tree holds an empty folder.
///
/// Expected behavior:
/// - each exits 0, having merged;
/// - the first's one note names the merge and the two files, the second's
///   with its control characters in caret form;
/// - the second's one note says the two trees' ids differ though no file
///   does.
#[test]
fn a_merge_that_plain_git_makes_clean_but_that_carries_a_change_of_its_own_gets_a_note() {
    let other = || landable().answering(key::MERGE_TREE, exits(0, &format!("{OTHER_TREE}\0")));
    let fake = other().answering(
        key::DIFF_TREE,
        exits(0, &listed(&["src/own.rs", "src/a\u{1b}[2K\r.rs"])),
    );
    let empty = other().answering(key::DIFF_TREE, exits(0, ""));

    let ids = run(LAND, &empty);
    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err, [differs("`src/own.rs`, `src/a^[[2K^M.rs`")]);
    assert_eq!(ids.exit, Exit::Clean);
    assert_eq!(
        ids.err,
        [format!(
            "note: The commit `5555555555` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), does not give its tree: the two trees' ids differ, though no file does, as where a tree holds an empty folder. It is read before a record names the head; `cargo xtask remainder <the commit that was read> {HEAD}` shows it with all else added since the read."
        )]
    );
}

/// A merge whose tree is the one plain git writes at a conflict gets a note, though no file differs, that names the files git lists in conflict.
///
/// Scenario: the machine on which the pull request merges, but plain git's
/// own merge of the merge's parents stops at a conflict: it exits 1, and the
/// tree it writes is the merge's own. First the conflict names no file, as
/// a folder that one side renamed and the other added to does; then git
/// lists `a.rs` and `b.rs` in conflict, each for each of its stages.
///
/// Expected behavior:
/// - each exits 0, having merged;
/// - its one note names the merge and says that git's own merge stops at a
///   conflict, that names no file or in `a.rs` and `b.rs`, each named once,
///   and that its tree, as git wrote it, is the merge's, nothing in it
///   resolved;
/// - no two trees are compared, since they are one.
#[test]
fn a_merge_whose_tree_is_the_one_plain_git_writes_at_a_conflict_gets_a_note_though_no_file_differs()
{
    let listing = conflicted(&["a.rs", "b.rs"]).replacen(OTHER_TREE, MERGED_TREE, 1);
    let cases = [
        (
            format!("{MERGED_TREE}\0"),
            " that names no file, such as a folder that one side renamed and the other added to",
        ),
        (listing, " in `a.rs`, `b.rs`"),
    ];

    for (answer, conflict) in cases {
        let fake = landable().answering(key::MERGE_TREE, exits(1, &answer));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Clean);
        assert_eq!(
            run.err,
            [format!(
                "note: The commit `5555555555` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), stops at a conflict{conflict}, and its tree, as git wrote it at that conflict, is the merge's: nothing in it was resolved, and it is read before a record names the head; `cargo xtask remainder <the commit that was read> {HEAD}` shows it with all else added since the read."
            )]
        );
        assert!(!fake.ran(key::DIFF_TREE));
    }
}

/// A merge of no commit of `main`, and a merge of three parents, each get their own note.
///
/// Scenario: the machine on which the pull request merges, but its merge
/// merges another branch: neither parent is in `main`'s history; then the
/// same pull request whose merge has three parents, `main`'s commit among
/// them.
///
/// Expected behavior:
/// - each exits 0, having merged;
/// - the first's one note says the merge merges no commit of `main`, and
///   plain git's own merge of its parents is not asked;
/// - the second's one note says it has three parents, and git is asked
///   nothing of it.
#[test]
fn a_merge_of_no_commit_of_main_and_a_merge_of_three_parents_each_get_their_own_note() {
    let elsewhere = landable().answering(key::ON_MAIN, exits(1, ""));
    let three = json!({"message": "Merge three\n", "parents": [FIRST, MAIN, "9999999999999999999999999999999999999999"], "sha": MERGE_OF_MAIN, "tree": MERGED_TREE});
    let octopus = landable().answering(
        key::COMMITS,
        exits(0, &printed(&[first(), three, head(MERGE_OF_MAIN)])),
    );

    let other = run(LAND, &elsewhere);
    let many = run(LAND, &octopus);

    assert_eq!((other.exit, many.exit), (Exit::Clean, Exit::Clean));
    assert_eq!(
        other.err,
        [format!(
            "note: The commit `5555555555` merges no commit of `main`: neither of its parents is in `main`'s history, so git's own merge is not asked of it. It is read as a change of its own before a record names the head; `cargo xtask remainder <the commit that was read> {HEAD}` shows it with all else added since the read."
        )]
    );
    assert!(!elsewhere.ran(key::MERGE_TREE));
    assert_eq!(
        many.err,
        [format!(
            "note: The commit `5555555555` has 3 parents, and a merge of `main` has two, so git's own merge is not asked of it. It is read as a change of its own before a record names the head; `cargo xtask remainder <the commit that was read> {HEAD}` shows it with all else added since the read."
        )]
    );
    assert!(!octopus.ran(key::ON_MAIN));
}

/// `--check` gives the same note, and merges nothing.
///
/// Scenario: the machine on which the pull request merges, whose merge's
/// conflict in `a.rs` a hand resolved, asked with `--check`.
///
/// Expected behavior:
/// - `land` exits 0 and prints that it would merge the head;
/// - its one note is the one a landing gives;
/// - no merge is asked of GitHub.
#[test]
fn check_gives_the_same_note_and_merges_nothing() {
    let fake = landable()
        .answering(key::MERGE_TREE, exits(1, &conflicted(&["a.rs"])))
        .answering(key::DIFF_TREE, exits(0, &listed(&["a.rs"])));

    let run = run(&format!("{LAND} --check"), &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, [format!("would-merge={HEAD}")]);
    assert_eq!(run.err, [differs("`a.rs`")]);
    assert!(!fake.ran(key::MERGE));
}

/// A checkout that lacks the head fetches it from the repository's address, with the user's settings and no ref, and the merges are judged without them.
///
/// Scenario: the machine on which the pull request merges, but the checkout
/// lacks the head, and the tool was started under a `git -c` that gave a
/// merge driver, which leaves `GIT_CONFIG_PARAMETERS` in its environment.
///
/// Expected behavior:
/// - `land` exits 0, having merged, with no note;
/// - git fetches the head once, in these words, from the address the root
///   manifest states, and then judges the merge;
/// - the fetch keeps the user's settings and the variable; each judging
///   call is started without the variable, and with no settings of the
///   user's.
#[test]
fn a_checkout_that_lacks_the_head_fetches_it_with_the_user_s_settings_and_the_merges_are_judged_without_them()
 {
    let driver = "'merge.t.driver'='true'";
    let fake = landable()
        .with_var("GIT_CONFIG_PARAMETERS", driver)
        .answering(key::HELD, exits(1, ""));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err, Vec::<String>::new());
    assert_eq!(
        fake.lines(key::FETCH),
        [format!(
            "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {HEAD}",
            address()
        )]
    );
    assert!(fake.ran(key::MERGE_TREE));
    assert_eq!(
        fake.found(key::FETCH, "GIT_CONFIG_PARAMETERS"),
        [Some(driver.to_owned())]
    );
    assert_eq!(fake.found(key::FETCH, "GIT_CONFIG_GLOBAL"), [None]);
    for judging in [key::HELD, key::ON_MAIN, key::MERGE_TREE] {
        let without = fake.found(judging, "GIT_CONFIG_PARAMETERS");
        assert!(
            !without.is_empty() && without.iter().all(Option::is_none),
            "{judging}"
        );
        let global = fake.found(judging, "GIT_CONFIG_GLOBAL");
        assert!(
            global.iter().all(|set| set.as_deref() == Some("/dev/null")),
            "{judging}"
        );
    }
}
