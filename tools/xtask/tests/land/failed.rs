// SPDX-License-Identifier: Apache-2.0
//! A `gh` that fails, an answer that cannot be read, and a command line or a
//! file that `land` cannot read: each is a tool's failure, exit 2, and
//! never a pass.

use xtask::finding::Exit;

use crate::fake::{Answer, exits, run, tool_lines};
use crate::{LAND, Viewed, key, landable};

/// Every call that only reads, by the key of its answer.
const READS: [&str; 8] = [
    key::MAIN,
    key::VIEW,
    key::FILES,
    key::RUNS,
    "actions/runs/101/jobs",
    key::BEHIND,
    key::THREADS,
    key::COMMITS,
];

/// A `gh` that is not on the machine is a tool's failure, and nothing merges.
///
/// Scenario: the machine on which the pull request merges, but no program
/// `gh` is on its `PATH`.
///
/// Expected behavior:
/// - `land` exits 2 and prints nothing on standard output;
/// - its one line on standard error is a failure of `gh` that says the
///   program was not found, with how to install it and the class of
///   `doctor` that checks it.
#[test]
fn a_gh_that_is_not_on_the_machine_is_a_tool_s_failure_and_nothing_merges() {
    let fake = landable().answering("gh ", Answer::Missing);

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "tool `gh` failed: The program `gh` was not found on `PATH`. — fix: Install `gh`, put it on `PATH`, and sign in with `gh auth login`; `cargo xtask doctor --land` checks that it starts."
        ]
    );
}

/// A read that fails is a tool's failure, whichever read it is, and never a pass.
///
/// Scenario: the machine on which the pull request merges, on which one
/// read of GitHub exits 1 with a reason on standard error. What varies is
/// the read: the commit of `main`, the pull request, its files, the runs of
/// its head, a run's jobs, how far it is behind, its review threads, and its
/// commits.
///
/// Expected behavior:
/// - each exits 2, with no line on standard output and one line of a
///   failed tool, `gh`, that gives the reason `gh` printed;
/// - none starts a merge.
#[test]
fn a_read_that_fails_is_a_tool_s_failure_whichever_read_it_is_and_never_a_pass() {
    for read in READS {
        let fake = landable().answering(
            read,
            Answer::Exits(1, String::new(), "HTTP 502: Bad Gateway\n".to_owned()),
        );

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{read}");
        assert_eq!(run.out, Vec::<String>::new(), "{read}");
        let failed = tool_lines(&run.err);
        assert_eq!(failed.len(), 1, "{read}");
        assert!(
            failed[0].starts_with("tool `gh` failed: ")
                && failed[0].contains("It printed: HTTP 502: Bad Gateway"),
            "{read}: {}",
            failed[0]
        );
        assert!(!fake.ran(key::MERGE), "{read}");
    }
}

/// An answer that is empty, or is not what the call asks for, is a tool's failure and never a pass.
///
/// Scenario: the machine on which the pull request merges, on which one
/// read of GitHub exits 0 with an answer that is not the call's. What
/// varies is the read and its answer: no commit for `main`; an empty object
/// for the pull request; no file, where the pull request changes two; an
/// empty object for a run; text that is no JSON for the jobs; nothing for
/// how far the head is behind; an empty object for the threads; one thread
/// listed of two; commits that do not end at the head; and a commit with no
/// parents listed.
///
/// Expected behavior:
/// - each exits 2, with no line on standard output and one line of a
///   failed tool, `gh`, that says the call answered what cannot be read;
/// - none starts a merge.
#[test]
fn an_answer_that_is_empty_or_not_the_call_s_is_a_tool_s_failure_and_never_a_pass() {
    let cut = "{\"data\":{\"repository\":{\"pullRequest\":{\"reviewThreads\":{\"totalCount\":2,\"nodes\":[{\"isResolved\":true,\"path\":\"docs/kit.md\",\"line\":1}]}}}}}";
    let elsewhere = "{\"message\":\"fix: one\",\"parents\":[\"6666666666666666666666666666666666666666\"],\"sha\":\"4444444444444444444444444444444444444444\",\"tree\":\"4ee4444444444444444444444444444444444444\"}\n";
    let parentless = "{\"message\":\"fix: one\",\"sha\":\"2222222222222222222222222222222222222222\",\"tree\":\"2ee2222222222222222222222222222222222222\"}\n";
    for (read, answer) in [
        (key::MAIN, ""),
        (key::VIEW, "{}"),
        (key::FILES, ""),
        (key::RUNS, "{}"),
        ("actions/runs/101/jobs", "not json"),
        (key::BEHIND, ""),
        (key::THREADS, "{}"),
        (key::THREADS, cut),
        (key::COMMITS, ""),
        (key::COMMITS, elsewhere),
        (key::COMMITS, parentless),
    ] {
        let fake = landable().answering(read, exits(0, answer));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{read}: {answer}");
        assert_eq!(run.out, Vec::<String>::new(), "{read}: {answer}");
        let failed = tool_lines(&run.err);
        assert_eq!(failed.len(), 1, "{read}: {answer}");
        assert!(
            failed[0].starts_with("tool `gh` failed: ")
                && failed[0].contains("answered what cannot be read as"),
            "{read}: {}",
            failed[0]
        );
        assert!(!fake.ran(key::MERGE), "{read}: {answer}");
    }
}

/// A list of files shorter than the pull request's count of them is a tool's failure.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request says it changes three files, and GitHub lists two.
///
/// Expected behavior:
/// - `land` exits 2;
/// - its one line on standard error is a failure of `gh` that gives both
///   counts;
/// - nothing is merged.
#[test]
fn a_list_of_files_shorter_than_the_pull_request_s_count_is_a_tool_s_failure() {
    let viewed = Viewed {
        changed: 3,
        ..Viewed::default()
    };
    let fake = landable().answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        run.err,
        [
            "tool `gh` failed: `gh api repos/{owner}/{repo}/pulls/12/files?per_page=100` answered what cannot be read as the files the pull request changes. It lists 2 file(s), and the pull request changes 3. — fix: Run `gh api repos/{owner}/{repo}/pulls/12/files?per_page=100` in the checkout to read what it prints; `cargo xtask doctor --land` checks that `gh` starts."
        ]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A merge whose outcome cannot be read is a tool's failure that says the outcome is not known.
///
/// Scenario: the machine on which the pull request merges, but once the
/// merge was asked for, the read of the pull request's state exits 1.
///
/// Expected behavior:
/// - `land` exits 2 and prints no merge's commit;
/// - its one line on standard error is a failure of `gh` that says the
///   merge was asked for and whether it merged is not known, with the
///   command that reads it.
#[test]
fn a_merge_whose_outcome_cannot_be_read_is_a_tool_s_failure_that_says_it_is_not_known() {
    let fake = landable().answering(
        key::MERGED,
        Answer::Exits(1, String::new(), "HTTP 502: Bad Gateway\n".to_owned()),
    );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "tool `gh` failed: The merge of the pull request #12 was asked for, and whether it merged is not known. `gh pr view 12` failed while the pull request's state after the merge was read. It printed: HTTP 502: Bad Gateway. — fix: Run `gh pr view 12 --json state,mergeCommit` to read whether it merged, before anything else."
        ]
    );
}

/// A message's file that cannot be read is a tool's failure before anything is asked of GitHub.
///
/// Scenario: the machine on which the pull request merges; `land` is given
/// a file for the merge's message that is not there.
///
/// Expected behavior:
/// - `land` exits 2;
/// - its one line on standard error is a failure of `xtask` that names the
///   file and says where a message's file lives;
/// - `gh` is never started.
#[test]
fn a_message_s_file_that_cannot_be_read_is_a_tool_s_failure_before_github_is_asked_anything() {
    let fake = landable();

    let run = run("land 12 --message /m/absent.txt", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        run.err,
        [
            "tool `xtask` failed: The file `/m/absent.txt`, the merge's message, cannot be read: No such file or directory. — fix: Write the merge's message to a file outside the checkout, and give its path to `--message`."
        ]
    );
    assert!(!fake.ran("gh "));
}

/// A command line of `land` that names no pull request, or no message, is refused with the usage.
///
/// Scenario: command lines of `land` that cannot be read. What varies is
/// the line: no number; a word that is no number; a negative number; two
/// numbers; no `--message`; and `--message` with no file.
///
/// Expected behavior:
/// - each exits 2 with one failure of `xtask`, whose fix is the usage of
///   `land`;
/// - the first says that `land` is given no pull request's number, and the
///   last that `--message` is given no file;
/// - none starts `gh`.
#[test]
fn a_command_line_of_land_that_names_no_pull_request_or_no_message_is_refused_with_the_usage() {
    let usage =
        " — fix: Run `cargo xtask land N --message FILE [--check] [--format text|json|github]`.";
    let lines = [
        "land --message /m/message.txt",
        "land twelve --message /m/message.txt",
        "land -12 --message /m/message.txt",
        "land 12 13 --message /m/message.txt",
        "land 12",
        "land 12 --message",
    ];
    let mut said = Vec::new();
    for line in lines {
        let fake = landable();

        let run = run(line, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{line}");
        let failed = tool_lines(&run.err);
        assert_eq!(failed.len(), 1, "{line}");
        assert!(
            failed[0].starts_with("tool `xtask` failed: ") && failed[0].ends_with(usage),
            "{line}: {}",
            failed[0]
        );
        assert!(!fake.ran("gh "), "{line}");
        said.push(failed[0].to_owned());
    }
    assert!(said[0].contains("`land` is given no pull request's number."));
    assert!(said[5].contains("`--message` is given no file."));
}

/// A git that does not answer in the checkout is git's failure, in the tool's one sentence.
///
/// Scenario: the machine on which the pull request merges, where in turn
/// `git status` fails with a line that opens with `fatal:`, and no `git`
/// is on `PATH`.
///
/// Expected behavior:
/// - each exits 2, prints nothing on standard output, and merges nothing;
/// - the first says what was asked by its first word, what was being read
///   and git's own line, with the whole command in its fix;
/// - the second says that the question did not run, and that the program
///   was not found.
#[test]
fn a_git_that_does_not_answer_in_the_checkout_is_git_s_failure_in_the_one_sentence() {
    let fatal = "fatal: not a git repository (or any of the parent directories): .git\n";
    let cases = [
        (
            "git status",
            Answer::Exits(128, String::new(), fatal.to_owned()),
            "tool `git` failed: `git status` failed while the checkout was read. It printed: fatal: not a git repository (or any of the parent directories): .git. — fix: Run `git status --porcelain --untracked-files=all` in the checkout to read its error; `land` runs from a checkout of the repository.",
        ),
        (
            "git rev-parse HEAD",
            Answer::Missing,
            "tool `git` failed: `git rev-parse` did not run while the checkout was read. The program `git` was not found on `PATH`. — fix: Run `git rev-parse HEAD` in the checkout to read its error; `land` runs from a checkout of the repository.",
        ),
    ];
    for (asked, answer, line) in cases {
        let fake = landable().answering(asked, answer);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{asked}");
        assert_eq!(run.out, Vec::<String>::new(), "{asked}");
        assert_eq!(tool_lines(&run.err), [line], "{asked}");
        assert!(!fake.ran(key::MERGE), "{asked}");
    }
}
