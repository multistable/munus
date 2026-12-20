// SPDX-License-Identifier: Apache-2.0
//! A git that does not answer while the merges are judged: a tool's failure,
//! exit 2, and nothing merges.

use xtask::finding::Exit;

use super::{PLAIN, address};
use crate::fake::{Answer, exits, run, tool_lines};
use crate::{FIRST, HEAD, LAND, MAIN, key, landable};

/// A git that fails while the merges are judged is a tool's failure, whichever call it is, and nothing merges.
///
/// Scenario: the machine on which the pull request merges, on which one call
/// of git exits 128 with a `fatal:` line. What varies is the call: whether
/// the checkout holds the head; the fetch of the head, which the checkout
/// lacks; whether a parent is in `main`'s history; plain git's own merge of
/// the parents, as a git older than 2.41 refuses it; and the comparison of
/// two trees, where the merge's tree differs.
///
/// Expected behavior:
/// - each exits 2, with no line on standard output, and nothing merges;
/// - its one line on standard error is a failure of `git` that gives git's
///   `fatal:` line and the call to run; for the fetch and for the merge,
///   exactly these.
#[test]
fn a_git_that_fails_while_the_merges_are_judged_is_a_tool_s_failure_and_nothing_merges() {
    let fatal = |line: &str| Answer::Exits(128, String::new(), format!("fatal: {line}\n"));
    let fetch = format!(
        "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {HEAD}",
        address()
    );
    let merge = format!(
        "{PLAIN} --attr-source={MAIN} merge-tree --write-tree --no-messages {FIRST} {MAIN}"
    );
    let cases = [
        (landable().answering(key::HELD, fatal("bad object")), None),
        (
            landable()
                .answering(key::HELD, exits(1, ""))
                .answering(key::FETCH, fatal("could not read from remote repository")),
            Some(format!(
                "tool `git` failed: `git fetch` failed while the pull request's commits were fetched. It printed: fatal: could not read from remote repository. — fix: Run `{fetch}` in the checkout to read its error."
            )),
        ),
        (
            landable().answering(key::ON_MAIN, fatal("bad object")),
            None,
        ),
        (
            landable().answering(key::MERGE_TREE, fatal("unknown option: --attr-source")),
            Some(format!(
                "tool `git` failed: `git merge-tree` failed while the merge `5555555555` was judged. It printed: fatal: unknown option: --attr-source. — fix: Run `{merge}` in the checkout to read its error; plain git's judging, with `--attr-source`, needs git 2.41 or later."
            )),
        ),
        (
            landable()
                .answering(
                    key::MERGE_TREE,
                    exits(0, "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0\n"),
                )
                .answering(key::DIFF_TREE, fatal("bad object")),
            None,
        ),
    ];

    for (fake, exactly) in cases {
        let run = run(LAND, &fake);

        let failed = tool_lines(&run.err);
        let asked = format!("{exactly:?}");
        assert_eq!(run.exit, Exit::ToolFailed, "{asked}");
        assert_eq!(run.out, Vec::<String>::new(), "{asked}");
        assert!(!fake.ran(key::MERGE), "{asked}");
        assert_eq!(failed.len(), 1, "{asked}");
        assert!(
            failed[0].starts_with("tool `git` failed: `git ") && failed[0].contains("fatal: "),
            "{}",
            failed[0]
        );
        if let Some(exactly) = exactly {
            assert_eq!(failed[0], exactly);
        }
    }
}
