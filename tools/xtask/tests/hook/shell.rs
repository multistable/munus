// SPDX-License-Identifier: Apache-2.0
//! The guard before a shell command: each of its four refusals with its
//! whole reason, the forms of each as the shell, git and `gh` read them,
//! the lines beside them that pass, where the reading stops and where it
//! goes on, and a command aimed at another repository.

use xtask::args::hook::shell::grammar::WORDS;
use xtask::args::land::places::{BY_LAND, BY_PULL_REQUEST, NEVER_REBASED, NO_APPROVAL};
use xtask::finding::Exit;

use crate::fake::exits;
use crate::{Machine, denied, hook, pages, typed, typed_in};

mod branch;

/// What each refusal says its command does.
pub(crate) const FORCES: &str = "forces a push, which rewrites a branch that has been pushed";
const TO_MAIN: &str = "pushes to `main`";
pub(crate) const MERGES: &str = "merges a pull request by hand";
pub(crate) const APPROVES: &str = "approves a review";

/// What the guard answered to `command`, typed in the checkout's root on
/// the branch `wt/x`: the reason of its refusal, or `None` where it passed.
fn answered(machine: Machine, command: &str) -> Option<String> {
    let printed = hook("shell", &machine.given(&typed(command)));
    let line = printed.first()?;
    let reply: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    reply
        .pointer("/hookSpecificOutput/permissionDecisionReason")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Which refusal `command` got on the branch `wt/x`, by what its reason
/// says the command does; `None` where it passed.
pub(crate) fn refused(command: &str) -> Option<&'static str> {
    let reason = answered(Machine::on_branch(""), command)?;
    [FORCES, TO_MAIN, MERGES, APPROVES]
        .into_iter()
        .find(|does| reason.contains(&format!("` {does}. ")))
}

/// The pages that state the rules the guard refuses by, from the tree.
const PAGES: [(&str, &str); 3] = [
    (
        "CONTRIBUTING.md",
        include_str!("../../../../CONTRIBUTING.md"),
    ),
    ("GOVERNANCE.md", include_str!("../../../../GOVERNANCE.md")),
    ("AGENTS.md", include_str!("../../../../AGENTS.md")),
];

/// A session on the branch `wt/x`, in a checkout that holds the tree's own
/// pages.
fn with_pages() -> Machine {
    PAGES
        .iter()
        .fold(Machine::on_branch(""), |machine, (page, text)| {
            machine.with_file(page, text)
        })
}

/// The line of the tree's `page`, from 1, that first holds `words`; 0 where
/// none does.
fn stands(page: &str, words: &str) -> usize {
    PAGES
        .iter()
        .find(|(name, _)| *name == page)
        .and_then(|(_, text)| text.lines().position(|line| line.contains(words)))
        .map_or(0, |index| index + 1)
}

/// Each of the four refusals gives the command, what it does, the page that
/// states the rule and the move.
///
/// Scenario: on the branch `wt/x`, in a checkout that holds the tree's own
/// pages, four commands typed in it: a forced push, a push to `main`, a
/// merge of a pull request with `gh`, and an approving review.
///
/// Expected behavior:
/// - each is answered with one line, a refusal in Claude Code's shape for a
///   tool's call, whose reason is one finding under the id `hook`: at the
///   page that states the rule, on the line of it that holds the rule's
///   words, a line after the first; the command as typed and what it does;
///   and the move as its fix;
/// - no reason holds the page's own words, so none restates the page.
#[test]
fn each_of_the_four_refusals_gives_the_command_what_it_does_the_page_and_the_move() {
    let cases = [
        (
            "git push --force origin wt/x",
            "CONTRIBUTING.md",
            "never rebased or force-pushed",
            "`git push --force origin wt/x` forces a push, which rewrites a branch that has been pushed. — fix: Bring the branch up to date by a merge instead: `git fetch origin main`, `git merge origin/main`, `git push`.",
        ),
        (
            "git push origin main",
            "GOVERNANCE.md",
            "A change arrives by pull request",
            "`git push origin main` pushes to `main`. — fix: Put the work on a branch and open a pull request: `git switch -c <branch>`, `git push -u origin <branch>`, `gh pr create --draft --body-file <file>`.",
        ),
        (
            "gh pr merge 12 --squash",
            "AGENTS.md",
            "reaches `main` by `cargo xtask land`",
            "`gh pr merge 12 --squash` merges a pull request by hand. — fix: Run `cargo xtask land <n> --message <file> --check` from a clean checkout of `main`, then without `--check`.",
        ),
        (
            "gh pr review 12 --approve",
            "GOVERNANCE.md",
            "An agent approves no review",
            "`gh pr review 12 --approve` approves a review. — fix: Post the record as a comment instead: `gh pr comment <n> --body-file <file>`; `answering.md` of the skill `reviewing` gives its form.",
        ),
    ];
    for (command, page, words, said) in cases {
        let machine = with_pages().given(&typed(command));
        let line = stands(page, words);

        assert!(line > 1, "{command}");
        assert_eq!(
            hook("shell", &machine),
            [denied(&format!("[hook] {page}:{line}: {said}"))],
            "{command}"
        );
        assert!(!said.contains(words), "{command}");
    }
}

/// Each of the four refusals stands at its own place.
///
/// Scenario: on the branch `wt/x`, in a checkout whose pages are made from
/// the places themselves, each place's words on a line of its own, the four
/// refused commands. On the tree's own page the place of a forced push
/// shares its line with three other places.
///
/// Expected behavior:
/// - each refusal stands at the page and the line of its own place.
#[test]
fn each_of_the_four_refusals_stands_at_its_own_place() {
    let cases = [
        ("git push --force origin wt/x", NEVER_REBASED),
        ("git push origin main", BY_PULL_REQUEST),
        ("gh pr merge 12 --squash", BY_LAND),
        ("gh pr review 12 --approve", NO_APPROVAL),
    ];
    for (command, place) in cases {
        let machine = pages::made()
            .iter()
            .fold(Machine::on_branch(""), |machine, (page, text)| {
                machine.with_file(page, text)
            });

        let reason = answered(machine, command).unwrap_or_default();

        assert!(
            reason.starts_with(&format!("[hook] {}: ", pages::stands(&place))),
            "{command}: {reason}"
        );
    }
}

/// A refusal stands at its page's first line where the page cannot be read.
///
/// Scenario: on the branch `wt/x`, a forced push typed in a checkout that
/// holds none of the pages.
///
/// Expected behavior:
/// - the refusal is the same finding, at the first line of `CONTRIBUTING.md`.
#[test]
fn a_refusal_stands_at_its_page_s_first_line_where_the_page_cannot_be_read() {
    let reason = answered(Machine::on_branch(""), "git push --force");

    assert_eq!(
        reason.as_deref(),
        Some(
            "[hook] CONTRIBUTING.md:1: `git push --force` forces a push, which rewrites a branch that has been pushed. — fix: Bring the branch up to date by a merge instead: `git fetch origin main`, `git merge origin/main`, `git push`."
        )
    );
}

/// A refusal is a finding in the hook's reply, and never the command's outcome.
///
/// Scenario: a forced push typed on `wt/x`, answered by the command
/// `cargo xtask hook shell --host claude` itself.
///
/// Expected behavior:
/// - the command exits 0, and prints nothing on standard error;
/// - its one line on standard output is the host's reply, which holds the
///   finding under the id `hook` as its reason, and is no finding's line
///   itself.
#[test]
fn a_refusal_is_a_finding_in_the_hook_s_reply_and_never_the_command_s_outcome() {
    let machine = Machine::on_branch("").given(&typed("git push --force"));
    let args = ["hook", "shell", "--host", "claude"].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::run(&args, &machine, &mut out, &mut err);

    let printed = String::from_utf8_lossy(&out);
    assert_eq!(exit, Exit::Clean);
    assert_eq!(String::from_utf8_lossy(&err), "");
    assert_eq!(printed.lines().count(), 1, "{printed}");
    assert!(printed.starts_with("{\"hookSpecificOutput\""), "{printed}");
    assert!(printed.contains("[hook] CONTRIBUTING.md:1: "), "{printed}");
}

/// A refused command is read as the shell reads the text about it.
///
/// Scenario: on the branch `wt/x`, a forced push, and a merge, with what a
/// shell reads about them: a variable and a folder before the program, a
/// second command of a line, a `cd` into a folder of the checkout before
/// it, a redirection after it, a comment after it that holds an
/// apostrophe, a line before it that holds `<<` in quotes or in
/// `$(( … ))`, which opens no heredoc, a heredoc that closes before it, a
/// line before it that gives a word as input (`<<<`), which opens none
/// either; and after a command whose first word is another program or a
/// builtin of the shell, which is a command like any other: `nohup`,
/// `echo`, `printf`, `test`, `set`, `eval` and `source`, and those by which
/// a line would aim itself elsewhere, `pushd`, `chdir`, `export` and
/// `read`, which the guard does not follow.
///
/// Expected behavior:
/// - each forced push is refused as one, and each merge as a merge.
#[test]
fn a_refused_command_is_read_as_the_shell_reads_the_text_about_it() {
    let forms = [
        (FORCES, "GIT_TRACE=1 /usr/bin/git push --force"),
        (FORCES, "git fetch origin && git push --force"),
        (FORCES, "cd tools && git push --force"),
        (FORCES, "git push --force > /dev/null 2>&1"),
        (FORCES, "git push --force # it's fine"),
        (MERGES, "gh pr merge 12 # it's ready"),
        (FORCES, "echo \"1 << 2\"\ngit push --force"),
        (FORCES, "x=$((1<<2))\ngit push --force"),
        (
            FORCES,
            "cat <<EOF > /tmp/note\nfix: a thing\nEOF\ngit push --force",
        ),
        (FORCES, "cat <<<EOF\ngit push --force\nEOF"),
        (MERGES, "grep -q x <<< \"$TEXT\"\ngh pr merge 12"),
        (FORCES, "nohup true; git push --force"),
        (FORCES, "echo done && git push --force"),
        (MERGES, "printf x; gh pr merge 12"),
        (FORCES, "test -f x && git push -f"),
        (FORCES, "set -e; git push --force"),
        (FORCES, "eval \"$FLAGS\"; git push --force"),
        (MERGES, "source ./env.sh && gh pr merge 12"),
        (FORCES, "pushd /tmp && git push --force"),
        (FORCES, "chdir /tmp && git push --force"),
        (MERGES, "export GH_REPO=someone/other; gh pr merge 12"),
        (MERGES, "read -r GH_REPO < repo.txt; gh pr merge 12"),
        (MERGES, "GH_REPO=someone/other; gh pr merge 12"),
    ];
    for (does, command) in forms {
        assert_eq!(refused(command), Some(does), "{command}");
    }
}

/// The forms of each refused command, as git and `gh` read it, each with what
/// its refusal says the command does.
const FORMS: &[(&str, &str)] = &[
    (FORCES, "git push -f"),
    (FORCES, "git push -fu origin wt/x"),
    (FORCES, "git push --force-with-lease=wt/x origin wt/x"),
    (
        FORCES,
        "git push --force-with-lease --force-if-includes origin wt/x",
    ),
    (FORCES, "git push --mirror"),
    (FORCES, "git push --mirr origin"),
    (FORCES, "git push --force-w origin wt/x"),
    (FORCES, "git push origin wt/x --force"),
    (FORCES, "git push --no-force --force origin wt/x"),
    (FORCES, "git --git-dir .git push --force"),
    (FORCES, "git --work-tree . push --force"),
    (FORCES, "GIT_DIR=.git GIT_WORK_TREE=. git push --force"),
    (FORCES, "git push origin +wt/x"),
    (FORCES, "git push origin +main"),
    (FORCES, "git -C . -c push.default=current push --force"),
    (FORCES, "git --attr-source HEAD push --force"),
    (FORCES, "git --shallow-file /dev/null push --force"),
    (FORCES, "git push --force --end-of-options origin wt/x"),
    (FORCES, "git push --end-of-options origin +wt/x"),
    (TO_MAIN, "git push --end-of-options origin main"),
    (TO_MAIN, "git push origin HEAD:main"),
    (TO_MAIN, "git push origin wt/x:refs/heads/main"),
    (TO_MAIN, "git push origin HEAD:heads/main"),
    (TO_MAIN, "git push origin heads/main"),
    (TO_MAIN, "git push --del origin main"),
    (TO_MAIN, "git push origin :main"),
    (TO_MAIN, "git push --delete origin main"),
    (TO_MAIN, "git push -u origin main"),
    (
        TO_MAIN,
        "git push https://github.com/multistable/munus.git main",
    ),
    (MERGES, "gh pr merge"),
    (
        MERGES,
        "gh pr merge 12 --auto --squash --body 'the message'",
    ),
    (MERGES, "gh pr merge 12 --disable-auto=false"),
    (MERGES, "gh pr merge 12 --disable-auto --disable-auto=0"),
    (
        MERGES,
        "gh api -X=PUT repos/multistable/munus/pulls/12/merge",
    ),
    (MERGES, "gh pr merge 12 --repo multistable/munus"),
    (MERGES, "GH_REPO=multistable/munus gh pr merge 12"),
    (
        MERGES,
        "gh api -X PUT repos/multistable/munus/pulls/12/merge",
    ),
    (
        MERGES,
        "gh api --method=put /repos/{owner}/{repo}/pulls/12/merge",
    ),
    (
        MERGES,
        "gh api -XPUT repos/:owner/:repo/pulls/12/merge -f merge_method=squash",
    ),
    (
        MERGES,
        "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'",
    ),
    (APPROVES, "gh pr review -a 12"),
    (APPROVES, "gh pr review 12 -ab 'read'"),
    (APPROVES, "gh pr review 12 --approve=true"),
    (APPROVES, "gh pr review 12 -a=1 -b read"),
    (
        APPROVES,
        "gh api repos/multistable/munus/pulls/12/reviews -f=event=APPROVE",
    ),
    (
        APPROVES,
        "gh api repos/multistable/munus/pulls/12/reviews -f event=APPROVE",
    ),
    (
        APPROVES,
        "gh api repos/multistable/munus/pulls/12/reviews -f event=approve",
    ),
    (
        APPROVES,
        "gh api -XPOST repos/{owner}/{repo}/pulls/12/reviews -fevent=APPROVE",
    ),
    (
        APPROVES,
        "gh api graphql -f query='mutation { addPullRequestReview(input: {event: APPROVE}) { clientMutationId } }'",
    ),
];

/// Each refusal is read as git and `gh` read the command, whatever its
/// form.
///
/// Scenario: on the branch `wt/x`, the forms of each refused command. As
/// git reads it: a short option alone and in a cluster, an option cut short
/// to an opening that names it alone, an option after the refspec, an
/// option with a value joined to it, a refspec, git's own options before
/// `push`, two of them with their value as the next word, a git folder, a
/// work tree and their variables that lead into the checkout, and
/// `--end-of-options` before the remote. As `gh` reads it: its own
/// variable for the repository, the API's merge and review by `gh api`, a
/// query that names them, the review's event in lower case, a flag given
/// the value that leaves the command what it was, and a short option with
/// its value joined by `=`. What varies is the command.
///
/// Expected behavior:
/// - each form of a forced push is refused as one;
/// - each push whose refspec's target is `main`, as git resolves it, is
///   refused as a push to `main`, and a forced one as forced, the first row
///   that reads it;
/// - each form of a merge is refused as a merge;
/// - each form of an approving review is refused as one.
#[test]
fn each_refusal_is_read_as_git_and_gh_read_the_command_whatever_its_form() {
    for (does, command) in FORMS {
        assert_eq!(refused(command), Some(*does), "{command}");
    }
}

/// Beside each refusal, the lines that differ by a word pass, and so does
/// every way of skipping git's hooks.
///
/// Scenario: on the branch `wt/x`, commands that hold a refused word and
/// are no refused command: a dry run, a forced fetch of `main`, which is no
/// push, a deletion of another branch, a
/// message that names a forced push to `main`, a branch whose name opens
/// with `main`, the workflow started on `main`, the landing command, a
/// merge of `main` into the branch, a comment and a request for changes, a
/// merge that waits turned off, a read of the API's merge, the smoke test's
/// script, a plain push, a command inside quotes, backticks or a
/// substitution, a quote that never closes; a push that git reads as none
/// or as not forced: an option cut short to an opening of two, `--force`
/// undone, `--force-if-includes` alone, a dry run, `--force` after
/// `--end-of-options`, and `push` after `--exec-path` and a word, which
/// git reads as no command; a merge and an approval whose flag is given a
/// value that turns it the other way, or one that `gh` cannot read; and a
/// commit and a push that skip git's hooks, which the guard does not
/// refuse.
///
/// Expected behavior:
/// - each passes: the guard prints nothing.
#[test]
fn beside_each_refusal_the_lines_that_differ_by_a_word_pass() {
    let passing = [
        "git push -n origin wt/x",
        "git push --delete origin wt/x",
        "git push -d origin smoke/lint-1",
        "git commit -m 'refuse a forced push --force to main'",
        "git commit -F - <<'EOF'\nfix: no `git push --force origin main`\nEOF",
        "git push origin main-fix",
        "git push origin main:wt/x",
        "git push origin tag v0.1.0",
        "git push -o ci.skip origin wt/x",
        "git push",
        "git push -u origin wt/x",
        "git push origin HEAD",
        "git push --tags",
        "gh workflow run ci.yml --ref main",
        "cargo xtask land 12 --message /m/message.txt",
        "git merge origin/main",
        "git fetch --force origin main",
        "git switch main && git pull --ff-only",
        "gh pr ready 12",
        "gh pr comment 12 --body-file /m/record.md",
        "gh pr review 12 --comment -b 'approve later, with --approve'",
        "gh pr review 12 --request-changes --body-file /m/read.md",
        "gh pr merge 12 --disable-auto",
        "gh pr create --draft --base main --title 'a title' --body-file /m/body.md",
        "gh api repos/multistable/munus/pulls/12/merge",
        "gh api -X POST repos/multistable/munus/git/refs -f ref=refs/tags/v0.0.0-check -f sha=abc",
        "gh api repos/multistable/munus/pulls/12/reviews -f event=COMMENT -f body=APPROVE",
        ".github/ci-smoke.sh main",
        "echo 'git push --force' && echo \"gh pr merge 12\"",
        "echo `git push --force` $(gh pr merge 12)",
        "sh -c 'git push --force'",
        "gh pr edit 3 --title 'a commit's title' && git push --force",
        "git push --forc origin wt/x",
        "git push --force --no-force origin wt/x",
        "git push --force-if-includes origin wt/x",
        "git push -n --force origin wt/x",
        "git push --dry-run origin main",
        "git push origin tag main",
        "git push origin HEAD:heads/main-fix",
        "git push --end-of-options origin wt/x --force",
        "git --exec-path HEAD push --force",
        "gh pr merge 12 --disable-auto=true",
        "gh pr merge 12 --disable-auto=false --disable-auto",
        "gh pr merge 12 --disable-auto=maybe",
        "gh pr review 12 --approve=false",
        "gh pr review 12 -a=0 -b read",
        "gh pr review 12 --approve=yes",
        "git commit --no-verify -m 'a message'",
        "git commit -an -m 'a message'",
        "git push --no-verify origin wt/x",
        "git -c core.hooksPath=/dev/null commit -m 'a message'",
    ];
    for command in passing {
        assert_eq!(refused(command), None, "{command}");
        let machine = Machine::on_branch("").given(&typed(command));
        assert_eq!(hook("shell", &machine), Vec::<String>::new(), "{command}");
    }
}

/// At a parenthesis, at a grammar word of the shell, and where it cannot
/// read on, the guard stops reading, and what it read before that place is
/// still judged.
///
/// Scenario: on the branch `wt/x`, a forced push behind each place at which
/// the reading stops: in a group of parentheses, alone and after a `cd`; in
/// a function's body; in braces; after `!`, `time` and `[[ … ]]`; and
/// inside `if`. A forced push that is no simple command of the text: behind
/// `command`, `exec`, `nohup`, `env` and `sudo`, whose word it is; inside
/// the words of `eval`; and in a comment. A forced push after a `cd` to
/// another place, and one with `GIT_DIR` set on it to another place. Then a
/// forced push typed before a group; one typed on the line before a quote
/// that never closes, and before a substitution that never closes; and one
/// typed after such a quote.
///
/// Expected behavior:
/// - each forced push behind a place where the reading stops passes, and so
///   does each that is no simple command of the text and each aimed at
///   another place: the guard prints nothing;
/// - the forced push typed before the group is refused;
/// - the forced push typed before the quote, and the one before the
///   substitution, are refused, and the one typed after the quote passes.
#[test]
fn at_a_parenthesis_and_at_a_grammar_word_the_guard_stops_reading_and_what_came_before_is_judged() {
    let passing = [
        "(git push --force)",
        "(cd /tmp && git push --force)",
        "f() { git push --force; }; f",
        "{ git push --force; }",
        "! git push --force",
        "time git push --force",
        "[[ -d .git ]] && git push --force",
        "if true; then git push --force; fi",
        "command git push --force",
        "exec git push --force",
        "nohup git push --force",
        "env GIT_DIR=/elsewhere/.git git push --force",
        "sudo git push --force",
        "eval \"git push --force\"",
        "echo ok # && git push --force",
        "cd /tmp/other && git push --force",
        "GIT_DIR=/elsewhere/.git git push --force",
    ];
    for command in passing {
        assert_eq!(refused(command), None, "{command}");
    }

    assert_eq!(refused("git push --force; (echo done)"), Some(FORCES));
    for command in [
        "git push --force\necho \"never closes",
        "git push --force\necho $(date",
    ] {
        assert_eq!(refused(command), Some(FORCES), "{command}");
    }
    assert_eq!(refused("echo \"never closes\ngit push --force"), None);
}

/// The guard stops reading at each grammar word of the shell, and at no
/// builtin of either shell.
///
/// Scenario: the grammar words, as the table's text takes them: each word
/// that bash or zsh reserves and that is no builtin of either. On the branch
/// `wt/x`, each is typed as a command's first word on the line before a
/// forced push; and so are the seven words that zsh reserves and also has
/// as builtins, and builtins of each other kind: those that change the
/// shell's folder, its variables, its options and its names for commands,
/// those that run their own words or end the reading, and those that change
/// nothing of the shell.
///
/// Expected behavior:
/// - the table is those 26 words, and no other;
/// - the forced push after each word of the table passes;
/// - the forced push after each builtin is refused.
#[test]
fn the_guard_stops_reading_at_each_grammar_word_of_the_shell_and_at_no_builtin() {
    let grammar = "! [[ ]] case coproc do done elif else end esac fi for foreach function if in \
                   nocorrect repeat select then time until while { }";
    let builtins = "declare export float integer local readonly typeset pushd popd chdir read \
                    printf let set setopt shopt unset alias hash enable . source eval exec \
                    command builtin trap exit return break echo test true type wait bind fc";

    assert_eq!(WORDS.to_vec(), grammar.split(' ').collect::<Vec<_>>());
    for word in grammar.split(' ') {
        let typed = format!("{word} x\ngit push --force");
        assert_eq!(refused(&typed), None, "{word}");
    }
    for word in builtins.split(' ') {
        let typed = format!("{word} x\ngit push --force");
        assert_eq!(refused(&typed), Some(FORCES), "{word}");
    }
}

/// A push that names no branch is refused while `main` is checked out, and
/// passes on another branch.
///
/// Scenario: the checkout on `main`, as git's `symbolic-ref` says, and five
/// pushes that name no branch: bare, with the remote alone, with `HEAD`,
/// with `-u origin HEAD`, and bare with its output sent to a file; beside
/// them a push of the tags alone and a push of another branch by name. The
/// same five on the branch `wt/x`.
///
/// Expected behavior:
/// - on `main`, each of the five is refused as a push to `main`, and the
///   branch was read from git in the checkout;
/// - on `main`, the push of the tags and the push of `wt/x` pass;
/// - on `wt/x`, each of the five passes.
#[test]
fn a_push_that_names_no_branch_is_refused_while_main_is_checked_out() {
    let on_main = || Machine::on_branch("").answering("git symbolic-ref", exits(0, "main\n"));
    let bare = [
        "git push",
        "git push origin",
        "git push origin HEAD",
        "git push -u origin HEAD",
        "git push > /dev/null 2>&1",
    ];
    for command in bare {
        let reason = answered(on_main(), command).unwrap_or_default();
        assert!(
            reason.contains(&format!("` {TO_MAIN}. ")),
            "{command}: {reason}"
        );
        assert_eq!(refused(command), None, "{command}");
    }
    for command in ["git push --tags", "git push origin wt/x"] {
        assert_eq!(answered(on_main(), command), None, "{command}");
    }
    let machine = on_main().given(&typed("git push"));
    hook("shell", &machine);
    assert_eq!(
        machine.started(),
        [
            "git symbolic-ref --quiet --short HEAD",
            "git remote get-url --push origin"
        ]
    );
}

/// A command aimed at another repository passes.
///
/// Scenario: on the branch `wt/x`, refused commands aimed elsewhere: a push,
/// a merge and an approval typed in a folder outside the checkout; the same
/// after a `cd` that leaves it, and after one to a folder that a variable
/// names; with `git -C`, `--git-dir` and `--work-tree`, joined and as two
/// words, and with `GIT_DIR` and `GIT_WORK_TREE` set on the command, to
/// another place or to one that a variable names; a merge and an approval
/// with `--repo`, `GH_REPO` and an endpoint of another repository; and a
/// push to `main` of a remote whose address is a fork's, by its name and as
/// `origin`.
///
/// Expected behavior:
/// - each passes: the guard prints nothing;
/// - the same push to `main` of a remote that is this repository is
///   refused, and so is a forced push to the fork, which is refused
///   whatever the remote.
#[test]
fn a_command_aimed_at_another_repository_passes() {
    let fork = || {
        Machine::on_branch("").answering(
            "git remote get-url",
            exits(0, "https://github.com/someone/munus.git\n"),
        )
    };
    for command in [
        "git push --force",
        "gh pr merge 12",
        "gh pr review 12 --approve",
    ] {
        let outside = Machine::on_branch("").given(&typed_in(command, "/elsewhere/clone"));
        assert_eq!(hook("shell", &outside), Vec::<String>::new(), "{command}");
    }
    let elsewhere = [
        "cd /elsewhere/clone && git push --force",
        "cd \"$CLONE\" && git push --force",
        "cd .. && git push --force",
        "cd /elsewhere/clone && gh pr merge 12",
        "cd \"$CLONE\"; gh pr review 12 --approve",
        "git -C /elsewhere/clone push --force",
        "git -C ../other push origin main",
        "git --git-dir=/elsewhere/clone/.git push --force",
        "git --git-dir /elsewhere/clone/.git push --force",
        "git --work-tree /elsewhere/clone push --force",
        "git --git-dir=\"$CLONE/.git\" push --force",
        "git -C \"$CLONE\" push --force",
        "GIT_DIR=/elsewhere/clone/.git git push --force",
        "GIT_WORK_TREE=../other git push --force",
        "GH_REPO=\"$OTHER\" gh pr merge 12",
        "gh pr merge 12 --repo someone/other",
        "gh pr merge 12 -R github.com/someone/munus",
        "GH_REPO=someone/other gh pr review 12 --approve",
        "gh api -X PUT repos/someone/other/pulls/12/merge",
        "git push https://github.com/someone/munus.git main",
    ];
    for command in elsewhere {
        assert_eq!(refused(command), None, "{command}");
    }
    for command in ["git push fork main", "git push origin main"] {
        assert_eq!(answered(fork(), command), None, "{command}");
    }

    assert_eq!(refused("git push upstream main"), Some(TO_MAIN));
    let forced = answered(fork(), "git push --force fork wt/x").unwrap_or_default();
    assert!(forced.contains(&format!("` {FORCES}. ")), "{forced}");
}
