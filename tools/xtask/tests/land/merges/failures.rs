// SPDX-License-Identifier: Apache-2.0
//! A git that does not answer while the merges are judged: a tool's failure,
//! exit 2, and nothing merges.

use xtask::finding::Exit;

use super::{PLAIN, address};
use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::{FIRST, HEAD, LAND, MAIN, key, landable};

/// What git 2.42 and older print for `--attr-source`, which they lack, and
/// exit 129 with: the option, then git's usage.
fn unknown_option() -> Answer {
    Answer::Exits(
        129,
        String::new(),
        format!(
            "unknown option: --attr-source={MAIN}\nusage: git [-v | --version] [-h | --help] [-C <path>] [-c <name>=<value>]\n           [--exec-path[=<path>]] [--html-path] [--man-path] [--info-path]\n           [-p | --paginate | -P | --no-pager] [--no-replace-objects] [--no-lazy-fetch]\n           [--no-optional-locks] [--no-advice] [--bare] [--git-dir=<path>]\n           [--work-tree=<path>] [--namespace=<name>] [--config-env=<name>=<envvar>]\n           <command> [<args>]\n"
        ),
    )
}

/// Each machine on which one call of git does not answer while the merges
/// are judged, with the one line its run prints of it: whole where it holds
/// a fix, else up to the fix.
fn cases() -> [(Fake, String); 9] {
    let fatal = |line: &str| Answer::Exits(128, String::new(), format!("fatal: {line}\n"));
    let fetch = format!(
        "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {HEAD}",
        address()
    );
    let merge = format!(
        "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages -z {FIRST} {MAIN}"
    );
    let judged = "while the merge `5555555555` was judged";
    let unheld = fatal(&format!("remote error: upload-pack: not our ref {HEAD}"));
    let shallow = Answer::Exits(
        1,
        String::new(),
        format!("merge-tree: {FIRST} - not something we can merge\n"),
    );
    [
        (
            landable().answering(key::HELD, fatal("bad object")),
            "tool `git` failed: `git cat-file` failed while the checkout's commits were read. It printed: fatal: bad object.".to_owned(),
        ),
        (
            landable()
                .answering(key::HELD, exits(1, ""))
                .answering(key::FETCH, fatal("could not read from remote repository")),
            format!(
                "tool `git` failed: `git fetch` failed while the pull request's commits were fetched. It printed: fatal: could not read from remote repository. — fix: Run `{fetch}` in the checkout to read its error."
            ),
        ),
        (
            landable()
                .answering(key::HELD, exits(1, ""))
                .answering(key::FETCH, unheld),
            format!(
                "tool `xtask` failed: `{HEAD}` names no commit that the repository at `{}` holds, nor one that the checkout holds. — fix: Give each commit's own full id, which `git rev-parse <name>^{{commit}}` prints, of a commit that the repository holds.",
                address()
            ),
        ),
        (
            landable().answering(key::ON_MAIN, fatal("bad object")),
            format!("tool `git` failed: `git merge-base` failed {judged}. It printed: fatal: bad object."),
        ),
        (
            landable().answering(key::ON_MAIN, Answer::Killed(9, String::new())),
            format!("tool `git` failed: `git merge-base` was ended by the signal 9 {judged}."),
        ),
        (
            landable().answering(key::MERGE_TREE, unknown_option()),
            format!(
                "tool `git` failed: `git merge-tree` failed {judged}. It printed: unknown option: --attr-source={MAIN}. — fix: Run `{merge}` in the checkout to read its error; plain git's judging needs git 2.43 or later: `--attr-source` came in 2.41, and `merge-tree` crashed with it until 2.43."
            ),
        ),
        (
            landable().answering(key::MERGE_TREE, shallow),
            format!(
                "tool `git` failed: `git merge-tree` failed {judged}. It printed: merge-tree: {FIRST} - not something we can merge. — fix: Run `{merge}` in the checkout to read its error."
            ),
        ),
        (
            landable().answering(key::MERGE_TREE, Answer::Killed(11, String::new())),
            format!(
                "tool `git` failed: `git merge-tree` was ended by the signal 11 {judged}. — fix: Run `{merge}` in the checkout to read its error."
            ),
        ),
        (
            landable()
                .answering(
                    key::MERGE_TREE,
                    exits(0, "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0\0"),
                )
                .answering(key::DIFF_TREE, fatal("bad object")),
            format!("tool `git` failed: `git diff-tree` failed {judged}. It printed: fatal: bad object."),
        ),
    ]
}

/// A git that fails while the merges are judged is a tool's failure, whichever call it is and however it ends, and nothing merges.
///
/// Scenario: the machine on which the pull request merges, on which one call
/// of git does not answer. What varies is the call and how it ends: whether
/// the checkout holds the head, exiting 128 with a `fatal:` line; the fetch
/// of the head, which the checkout lacks, exiting 128, and exiting 128 where
/// the repository holds no commit of the head's id; whether a parent is in
/// `main`'s history, exiting 128, and ended by the signal 9; plain git's own
/// merge of the parents, refused as git older than 2.41 refuses an option it
/// lacks, with its usage and exit 129, exiting 1 with no tree as in a
/// shallow checkout, and ended by the signal 11, as git older than 2.43
/// crashed; and the comparison of two trees, where the merge's tree differs.
///
/// Expected behavior:
/// - each exits 2, with no line on standard output, and nothing merges;
/// - its one line on standard error is a failure of `git` that says what
///   git did: the line it printed, its line `unknown option` before its
///   usage, or the signal that ended it; or, of an id that the repository
///   holds no commit of, a failure of the tool's own that says so; exactly
///   these where given;
/// - the fix names git 2.43 only where git exited 129.
#[test]
fn a_git_that_fails_while_the_merges_are_judged_is_a_tool_s_failure_and_nothing_merges() {
    for (fake, said) in cases() {
        let run = run(LAND, &fake);

        let failed = tool_lines(&run.err);
        assert_eq!(run.exit, Exit::ToolFailed, "{said}");
        assert_eq!(run.out, Vec::<String>::new(), "{said}");
        assert!(!fake.ran(key::MERGE), "{said}");
        assert_eq!(failed.len(), 1, "{said}");
        if said.contains(" — fix: ") {
            assert_eq!(failed[0], said);
        } else {
            assert!(
                failed[0].starts_with(&format!("{said} — fix: Run `")),
                "{}",
                failed[0]
            );
            assert!(!failed[0].contains("2.4"), "{}", failed[0]);
        }
    }
}
