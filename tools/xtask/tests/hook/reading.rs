// SPDX-License-Identifier: Apache-2.0
//! The guard's reading at its edges: a grammar word typed plain and one
//! that is quoted, `cd` with the options both shells give it, the
//! repository that a `gh` command names as `gh` reads it, and the two
//! bounds that the guard's text states, each held as it is said.
//!
//! What each program does with these lines was tried with git 2.50, `gh`
//! 2.92, bash 3.2 and zsh 5.9, in a scratch repository with no remote and
//! by commands that change nothing.

use crate::shell::{APPROVES, FORCES, MERGES, refused};

/// A grammar word of the shell is one only where it is typed plain.
///
/// Scenario: on the branch `wt/x`, a forced push after a command whose
/// first word is a grammar word in double quotes, behind a backslash or in
/// single quotes, which both shells read as a command's name; after the
/// same word typed plain; and after the word behind an assignment, which
/// zsh still reserves and bash runs as a program.
///
/// Expected behavior:
/// - after each quoted word the reading goes on, and the push is refused;
/// - after the plain word, and after the one behind an assignment, the
///   reading stops, and the push passes.
#[test]
fn a_grammar_word_of_the_shell_is_one_only_where_it_is_typed_plain() {
    let forms = [
        ("\"if\" x; git push --force", Some(FORCES)),
        ("\\if x; git push --force", Some(FORCES)),
        ("'time' true; git push --force", Some(FORCES)),
        ("if x; git push --force", None),
        ("X=1 time true; git push --force", None),
    ];
    for (command, wanted) in forms {
        assert_eq!(refused(command), wanted, "{command}");
    }
}

/// `cd` is followed through the two options that both shells give it.
///
/// Scenario: on the branch `wt/x`, a forced push after `cd` into a folder
/// of the checkout with `-L`, with `-P`, with the two in one word either
/// way round, and with `--` after them; after `cd -P` to a folder outside
/// the checkout; and after `cd` with an option that zsh alone has.
///
/// Expected behavior:
/// - after each `cd` into the checkout the push is refused;
/// - led out of the checkout it passes, as a command aimed elsewhere does;
/// - at the other option the reading stops, and the push passes.
#[test]
fn cd_is_followed_through_the_two_options_that_both_shells_give_it() {
    let forms = [
        ("cd -L tools && git push --force", Some(FORCES)),
        ("cd -P tools && git push --force", Some(FORCES)),
        ("cd -LP tools && git push --force", Some(FORCES)),
        ("cd -PL -- tools && git push --force", Some(FORCES)),
        ("cd -P /tmp && git push --force", None),
        ("cd -q tools && git push --force", None),
    ];
    for (command, wanted) in forms {
        assert_eq!(refused(command), wanted, "{command}");
    }
}

/// The repository that a `gh` command names is read as `gh` reads it.
///
/// Scenario: on the branch `wt/x`, a merge of a pull request that names a
/// repository twice, this one last and this one first; that names an
/// empty one, by `-R`, by `--repo=` and by `GH_REPO` on the command; and
/// that names an empty one by `-R` beside another repository in `GH_REPO`.
///
/// Expected behavior:
/// - the last one named decides: this repository last is refused, and
///   another last passes;
/// - an empty one is none, so the command is aimed here and is refused;
/// - an empty `-R` leaves what `GH_REPO` names, and that command passes.
#[test]
fn the_repository_that_a_gh_command_names_is_read_as_gh_reads_it() {
    let forms = [
        (
            "gh pr merge 12 -R someone/other -R multistable/munus",
            Some(MERGES),
        ),
        ("gh pr merge 12 -R multistable/munus -R someone/other", None),
        ("gh pr merge 12 -R ''", Some(MERGES)),
        ("gh pr merge 12 --repo=", Some(MERGES)),
        ("GH_REPO= gh pr merge 12", Some(MERGES)),
        ("GH_REPO=someone/other gh pr merge 12 -R ''", None),
    ];
    for (command, wanted) in forms {
        assert_eq!(refused(command), wanted, "{command}");
    }
}

/// A line that git or `gh` itself refuses, or answers with its help, is refused all the same.
///
/// Scenario: on the branch `wt/x`, a forced push behind an own option of
/// git's that git refuses (a long option given its value by `=` that takes
/// the next word, a short one with its value joined, one git does not
/// have, and `--end-of-options` before the command); and a merge and an
/// approving review with `--help` or `-h`, for which `gh` prints the
/// command's help and does nothing.
///
/// Expected behavior:
/// - each push is refused as a forced push, each merge as a merge, and the
///   review as an approval: the bound that the guard's text states, a
///   wrong refusal of a line that does nothing, and never a pass.
#[test]
fn a_line_that_git_or_gh_itself_refuses_or_answers_with_its_help_is_refused_all_the_same() {
    let forms = [
        ("git --shallow-file=x push --force", FORCES),
        ("git -C. push --force", FORCES),
        ("git --no-such-option push --force", FORCES),
        ("git --end-of-options push --force", FORCES),
        ("gh pr merge 12 --help", MERGES),
        ("gh pr merge 12 -h", MERGES),
        ("gh pr review 12 --approve --help", APPROVES),
    ];
    for (command, wanted) in forms {
        assert_eq!(refused(command), Some(wanted), "{command}");
    }
}
