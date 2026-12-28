// SPDX-License-Identifier: Apache-2.0
//! The stop: the states in which it runs nothing, what it answers to
//! findings, to cargo's stop at a lockfile that does not fit, to a failed
//! tool, to a stage that could not reach its far side and to the limit, what
//! it remembers of a tree, and the next step it says of a green one.
//!
//! What `verify` prints here is what it printed in real runs of
//! `cargo xtask verify --fast` on a branch of the tree: a finding of
//! Clippy's and one of the guides', the line of a tool that is not on the
//! machine, and cargo's error at a stale `Cargo.lock`, as the door printed it.

use xtask::finding::lints::House;

use crate::fake::{Answer, exits};
use crate::{BLOB, CHANGED, HEAD, Machine, Turn, blocked, hook, root, stopping, told};

/// The change of every case: one file of the wire.
const TRACKED: &str = "M\0crates/wire/src/lib.rs\0";

/// The key of the lints' command line.
const LINTS: &str = "cargo xtask verify --fast";

/// Two findings, as `verify` prints them, one a line.
const FINDINGS: &str = "[clippy::unwrap_used] crates/wire/src/lib.rs:12: Used `unwrap()` on a `Result` value. — fix: Return the failure to the caller.\n[GUIDE-002] tools/AGENTS.md:1: The hub holds 2,410 tokens, past the 2,400 of a language hub. — fix: Bring the hub within its allowance without dropping a rule.\n";

/// The line of a tool that is not on the machine, as `verify` prints it on
/// standard error after its notes.
const NO_UVX: &str = "note: `reuse` ran in 0.00 s, with 0 finding(s) and 1 failed tool(s).\ntool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`.\n";

/// The lines of two stages that could not reach their far side, as `verify`
/// prints them on standard error after its notes.
const UNREACHED: &str = "note: `reuse` ran in 0.40 s, with 0 finding(s) and 0 failed tool(s). It could not reach its far side.\nstage `deny` could not reach its far side: `cargo deny --offline --format json --config deny.toml check licenses bans sources` says \"attempting to make an HTTP request, but --offline was specified\". Nothing it checks was judged. — fix: Run `cargo fetch --locked` with the network, then `cargo xtask verify --fast` again.\nstage `reuse` could not reach its far side: `uvx --from reuse[charset-normalizer]==6.3.0 reuse --root . lint --lines` says \"Packages were unavailable because the network was disabled\". Nothing it checks was judged. — fix: Run `cargo xtask verify --fast` again with the network.\n";

/// A branch whose tree is clean and pushed, and whose lints pass.
fn pushed() -> Machine {
    Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering("git status --porcelain", exits(0, ""))
        .answering("@{upstream}", exits(0, "origin/wt/x\n"))
        .answering("git rev-list --count", exits(0, "0\n"))
}

/// The tree's identity, as the stop remembers it, before what was said.
fn identity() -> String {
    format!(
        "checkout {}\nbase 0123456789ab\nhead {HEAD}\n{BLOB} {CHANGED}",
        root()
    )
}

/// In each state where the stop has nothing to judge, it says nothing and
/// the lints do not run.
///
/// Scenario: a branch with one changed file, and a stop in each of these
/// states: on `main`; on a detached head, where git names no branch, as
/// during a rebase; with nothing changed against the base; on a tree it
/// remembers as judged; and while another stop holds the lock.
///
/// Expected behavior:
/// - in each, the stop prints nothing, and `cargo xtask verify` does not
///   start;
/// - nothing is written.
#[test]
fn in_each_state_where_the_stop_has_nothing_to_judge_it_says_nothing_and_runs_no_lint() {
    let changed = || Machine::on_branch(TRACKED).given(&stopping(Turn::First));
    let states = [
        (
            "on main",
            changed().answering("git symbolic-ref", exits(0, "main\n")),
        ),
        (
            "detached",
            changed().answering("git symbolic-ref", exits(1, "")),
        ),
        (
            "nothing changed",
            Machine::on_branch("").given(&stopping(Turn::First)),
        ),
        (
            "already judged",
            changed().with_file(
                "target/xtask/hook/judged",
                &format!("{}\nsaid green\n", identity()),
            ),
        ),
        ("the lock is held", changed().held()),
    ];
    for (state, machine) in states {
        assert_eq!(hook("stop", &machine), Vec::<String>::new(), "{state}");
        assert!(!machine.fake.ran(LINTS), "{state}");
        assert_eq!(machine.written(), [], "{state}");
    }
}

/// A tree whose index holds an unmerged path is not judged, and a merge
/// whose conflict was added is.
///
/// Scenario: a branch with one changed file, three times with what
/// `git ls-files --unmerged` prints of a path left in three stages: a merge
/// that stopped at a conflict, a cherry-pick that stopped, and a stash
/// popped onto a conflict, each with the file git keeps for it, if any, in
/// its own folder. Then the same merge once its conflict was added: git's
/// file for the merge is still there, and no path is unmerged.
///
/// Expected behavior:
/// - in each of the first three the stop prints nothing, the lints do not
///   start, and nothing is written;
/// - the merge whose conflict was added is judged: the lints run once, and
///   the tree is remembered.
#[test]
fn a_tree_whose_index_holds_an_unmerged_path_is_not_judged_and_a_merge_whose_conflict_was_added_is()
{
    let unmerged = "100644 5626abf0f72e58d7a153368ba57db4c673c0e171 1\tcrates/wire/src/lib.rs\n100644 814f4a422927b82f5f8d7f9d7c5d5a3b2d7d0ae5 2\tcrates/wire/src/lib.rs\n100644 9c59e24b8393179a5d712de4f990178df5734d99 3\tcrates/wire/src/lib.rs\n";
    let stopped = |kept: Option<&str>| {
        let machine = Machine::on_branch(TRACKED)
            .given(&stopping(Turn::First))
            .answering("git ls-files --unmerged", exits(0, unmerged));
        match kept {
            Some(file) => machine.with_file(file, HEAD),
            None => machine,
        }
    };
    let states = [
        ("a merge", stopped(Some(".git/MERGE_HEAD"))),
        ("a cherry-pick", stopped(Some(".git/CHERRY_PICK_HEAD"))),
        ("a popped stash", stopped(None)),
    ];
    for (state, machine) in states {
        assert_eq!(hook("stop", &machine), Vec::<String>::new(), "{state}");
        assert!(!machine.fake.ran(LINTS), "{state}");
        assert_eq!(machine.written(), [], "{state}");
    }
    let added = pushed().with_file(".git/MERGE_HEAD", HEAD);

    hook("stop", &added);

    assert_eq!(added.fake.lines(LINTS).len(), 1);
    assert_eq!(
        added.written(),
        [(
            "target/xtask/hook/judged".to_owned(),
            format!("{}\nsaid green\n", identity())
        )]
    );
}

/// A stop of a turn that a hook already continued ends it, and asks git
/// nothing.
///
/// Scenario: a branch with one changed file whose lints would give
/// findings, and a stop whose payload says that a hook already continued
/// the turn.
///
/// Expected behavior:
/// - the stop prints nothing;
/// - no program starts, git among them.
#[test]
fn a_stop_of_a_turn_that_a_hook_already_continued_ends_it_and_asks_git_nothing() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::Continued))
        .answering(LINTS, exits(1, FINDINGS));

    assert_eq!(hook("stop", &machine), Vec::<String>::new());
    assert_eq!(machine.started(), Vec::<String>::new());
}

/// Findings are one more round that carries each, and the same tree is not
/// judged again.
///
/// Scenario: a branch with one changed file, on which
/// `cargo xtask verify --fast` exits 1 with two findings; then a second
/// stop of a later turn on the same tree.
///
/// Expected behavior:
/// - the first stop prints one line that continues the turn, whose reason
///   is, whole: how many findings, what to do, and each finding on a line
///   of its own, as `verify` printed it;
/// - the lints were run to a deadline 90 seconds away, as
///   `cargo xtask verify --fast` and no other words, with cargo's, uv's,
///   pnpm's and rustup's switches set, which tell it to work offline, and
///   with the checkout's own `target` as their build folder, though the
///   session names another;
/// - the tree's identity is written under that `target`, with `red 2`;
/// - the second stop prints nothing, and the lints ran once in all.
#[test]
fn findings_are_one_more_round_and_the_same_tree_is_not_judged_again() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .with_var("CARGO_TARGET_DIR", "/elsewhere/target")
        .answering(LINTS, exits(1, FINDINGS));

    let first = hook("stop", &machine);
    let second = hook("stop", &machine);

    assert_eq!(
        first,
        [blocked(&format!(
            "`cargo xtask verify --fast` found 2 finding(s) in what this branch changes. Mend each as its `fix:` says, then run `cargo xtask verify --fast` yourself: the next stop of this turn judges nothing.\n{}",
            FINDINGS.trim_end()
        ))]
    );
    assert_eq!(machine.bounded(), [(LINTS.to_owned(), 90)]);
    let target = format!("{}/target", root());
    for (name, value) in [
        ("CARGO_NET_OFFLINE", "true"),
        ("UV_OFFLINE", "1"),
        ("pnpm_config_offline", "true"),
        ("RUSTUP_AUTO_INSTALL", "0"),
        ("CARGO_TARGET_DIR", target.as_str()),
    ] {
        assert_eq!(
            machine.fake.found(LINTS, name),
            [Some(value.to_owned())],
            "{name}"
        );
    }
    assert_eq!(
        machine.written(),
        [(
            "target/xtask/hook/judged".to_owned(),
            format!("{}\nsaid red 2\n", identity())
        )]
    );
    assert_eq!(second, Vec::<String>::new());
    assert_eq!(machine.fake.lines(LINTS).len(), 1);
}

/// A round carries sixty findings at most, and says how to read the rest.
///
/// Scenario: a branch on which the lints exit 1 with seventy findings, and
/// with the line of a tool that failed beside them.
///
/// Expected behavior:
/// - the reason holds the opening line, which counts seventy, sixty
///   findings, then a line that says ten more are printed by the command,
///   then one line with the tool that failed;
/// - the tree is remembered with `red 70`.
#[test]
fn a_round_carries_sixty_findings_at_most_and_says_how_to_read_the_rest() {
    let many = (1..=70)
        .map(|line| format!("[rustc] crates/wire/src/lib.rs:{line}: A fault. — fix: Mend it.\n"))
        .collect::<Vec<_>>()
        .concat();
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(LINTS, Answer::Exits(1, many, NO_UVX.to_owned()));

    let printed = hook("stop", &machine);

    let reply: serde_json::Value =
        serde_json::from_str(printed.first().map_or("", String::as_str)).unwrap_or_default();
    let reason: Vec<&str> = reply["reason"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .collect();
    assert_eq!(reason.len(), 63);
    assert!(reason[0].starts_with("`cargo xtask verify --fast` found 70 finding(s)"));
    assert_eq!(
        reason[60],
        "[rustc] crates/wire/src/lib.rs:60: A fault. — fix: Mend it."
    );
    assert_eq!(
        reason[61],
        "and 10 more: `cargo xtask verify --fast` prints them all."
    );
    assert_eq!(
        reason[62],
        "1 tool(s) failed as well, so a stage did not run: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`."
    );
    assert_eq!(
        machine
            .written()
            .first()
            .map(|(_, text)| text.ends_with("\nsaid red 70\n")),
        Some(true)
    );
}

/// A failed tool, an exit of 1 with no finding and a `cargo` that is
/// missing are a line for the person, and the tree is not remembered.
///
/// Scenario: four branches with one changed file: on the first the lints
/// exit 2 with the line of a tool that is not on the machine; on the
/// second `cargo xtask` exits 101 with the compiler's last line, as when
/// the tool itself does not build; on the third the lints exit 1 and print
/// no finding, with one line on standard error; on the fourth no `cargo`
/// is on `PATH`.
///
/// Expected behavior:
/// - the first prints one line for the person, whole: the tool's own line,
///   and that it is no finding of the change;
/// - the second prints one with what cargo last said;
/// - the third prints one with what was last said, and is no round for the
///   agent: an exit of 1 judges a tree only with a finding printed;
/// - the fourth prints one that says the lints were not run, with the
///   tool's own sentence for a program that is not on `PATH`;
/// - none continues the turn, and nothing is written.
#[test]
fn a_failed_tool_is_a_line_for_the_person_and_the_tree_is_not_remembered() {
    let stop = |answer| {
        Machine::on_branch(TRACKED)
            .given(&stopping(Turn::First))
            .answering(LINTS, answer)
    };
    let cases = [
        (
            stop(Answer::Exits(2, String::new(), NO_UVX.to_owned())),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`. It is no finding of the change.",
        ),
        (
            stop(Answer::Exits(
                101,
                String::new(),
                "error: could not compile `xtask` (lib) due to 1 previous error\n".to_owned(),
            )),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: error: could not compile `xtask` (lib) due to 1 previous error It is no finding of the change.",
        ),
        (
            stop(Answer::Exits(
                1,
                String::new(),
                "error: process didn't exit successfully\n".to_owned(),
            )),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: error: process didn't exit successfully It is no finding of the change.",
        ),
        (
            stop(Answer::Missing),
            "munus: the stop's `cargo xtask verify --fast` was not run, so this tree was not judged. The program `cargo` was not found on `PATH`.",
        ),
    ];
    for (machine, line) in cases {
        assert_eq!(hook("stop", &machine), [told(line)]);
        assert_eq!(machine.written(), []);
    }
}

/// Cargo's stop at a `Cargo.lock` that does not fit is the change's
/// `PIN-002`: one more round, and the tree is remembered as red.
///
/// Scenario: a branch with one changed file whose manifest no longer fits
/// `Cargo.lock`; `cargo xtask verify --fast` exits 101 before the tool
/// starts, with cargo's error and `help:` line as cargo printed them at the
/// door, `run --locked`.
///
/// Expected behavior:
/// - the stop continues the turn with one round for the agent: the opening
///   line, which counts one finding, and the `PIN-002` line at
///   `Cargo.toml:1`, whose fix quotes cargo's `help:` line and then says the
///   registry's;
/// - the tree's identity is written with `red 1`.
#[test]
fn cargo_s_stop_at_a_lockfile_that_does_not_fit_is_pin_002_for_the_agent_and_the_tree_is_red() {
    let stopped = format!(
        "error: cannot update the lock file {}/Cargo.lock because --locked was passed to prevent this\nhelp: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.\n",
        root()
    );
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(LINTS, Answer::Exits(101, String::new(), stopped));

    let printed = hook("stop", &machine);

    assert_eq!(
        printed,
        [blocked(&format!(
            "`cargo xtask verify --fast` found 1 finding(s) in what this branch changes. Mend each as its `fix:` says, then run `cargo xtask verify --fast` yourself: the next stop of this turn judges nothing.\n[PIN-002] Cargo.toml:1: `Cargo.lock` does not fit the manifests of the workspace, so cargo would write it; `verify` asks cargo with `--locked`, which stopped it, and no stage ran. — fix: Cargo says `help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.` {}",
            House::Pin002.entry().fix.text()
        ))]
    );
    assert_eq!(
        machine.written(),
        [(
            "target/xtask/hook/judged".to_owned(),
            format!("{}\nsaid red 1\n", identity())
        )]
    );
}

/// Lints that pass their limit are a line for the person, and the tree is
/// not remembered.
///
/// Scenario: a branch with one changed file on which
/// `cargo xtask verify --fast` takes 120 seconds, past the limit of 90.
///
/// Expected behavior:
/// - the stop prints one line for the person, whole: the limit, that the
///   program was stopped, that the tree was not judged, and the command to
///   run;
/// - the turn is not continued, and nothing is written, so that the next
///   stop judges the tree.
#[test]
fn lints_that_pass_their_limit_are_a_line_for_the_person_and_the_tree_is_not_remembered() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .taking(LINTS, 120);

    assert_eq!(
        hook("stop", &machine),
        [told(
            "munus: the stop's `cargo xtask verify --fast` passed its limit of 90 seconds and was stopped, so this tree was not judged. Run `cargo xtask verify --fast` yourself."
        )]
    );
    assert_eq!(machine.bounded(), [(LINTS.to_owned(), 90)]);
    assert_eq!(machine.written(), []);
}

/// A green tree is told its next step once, from git alone.
///
/// Scenario: four branches whose lints pass: one whose tree holds work
/// that no commit holds; one clean, with two commits that its upstream
/// does not hold; one clean with no upstream; and one clean and pushed.
///
/// Expected behavior:
/// - the first continues the turn with the words on a commit, whole, and
///   remembers `commit`;
/// - the second, with the words on landing, which count the two commits,
///   and remembers `land`;
/// - the third, with the same words, which say that the branch has no
///   upstream;
/// - the fourth prints nothing, and remembers `green`;
/// - the pushed branch's stop started these programs and no other: git,
///   asked, and the lints;
/// - each git was started with its optional locks off, and the lints
///   without that variable.
#[test]
fn a_green_tree_is_told_its_next_step_once_from_git_alone() {
    let green = || Machine::on_branch(TRACKED).given(&stopping(Turn::First));
    let dirty = green().answering(
        "git status --porcelain",
        exits(0, " M crates/wire/src/lib.rs\n"),
    );
    let ahead = pushed().answering("git rev-list --count", exits(0, "2\n"));
    let alone = pushed().answering("@{upstream}", exits(128, ""));
    let done = pushed();
    let said = |machine: &Machine| machine.written().first().map(|(_, text)| text.clone());

    assert_eq!(
        hook("stop", &dirty),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and this tree holds work that no commit holds. If the change is finished, commit it as `to-a-pull-request.md` of the skill `shipping` says; if it is not, end the turn. This is said once for this tree."
        )]
    );
    assert_eq!(said(&dirty), Some(format!("{}\nsaid commit\n", identity())));
    assert_eq!(
        hook("stop", &ahead),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and the branch `wt/x` holds 2 commit(s) that its upstream does not hold. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(said(&ahead), Some(format!("{}\nsaid land\n", identity())));
    assert_eq!(
        hook("stop", &alone),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and the branch `wt/x` has no upstream. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(hook("stop", &done), Vec::<String>::new());
    assert_eq!(said(&done), Some(format!("{}\nsaid green\n", identity())));
    assert_eq!(
        done.started(),
        [
            "git symbolic-ref --quiet --short HEAD",
            "git ls-files --unmerged",
            "git rev-parse --show-toplevel",
            "git rev-parse --verify --quiet origin/main^{commit}",
            "git rev-parse --verify --quiet main^{commit}",
            "git merge-base 0123456789abcdef0123 HEAD",
            "git diff --name-status -z --no-renames --relative 0123456789abcdef0123",
            "git ls-files -z --others --exclude-standard",
            "git rev-parse HEAD",
            "git hash-object -- crates/wire/src/lib.rs",
            "cargo xtask verify --fast",
            "git status --porcelain --untracked-files=all",
            "git rev-parse --abbrev-ref --symbolic-full-name @{upstream}",
            "git rev-list --count @{upstream}..HEAD",
        ]
    );
    assert_eq!(
        done.fake.found("git ", "GIT_OPTIONAL_LOCKS"),
        vec![Some("0".to_owned()); 13]
    );
    assert_eq!(done.fake.found(LINTS, "GIT_OPTIONAL_LOCKS"), [None]);
}

/// A tree with a stage that could not reach its far side is judged: the stop names the stage, and gives the next step of a green tree, once.
///
/// Scenario: four branches on which the lints exit 3, with nothing on
/// standard output and the lines of two stages, `deny` and `reuse`, that
/// could not reach their far side: one whose tree holds work that no commit
/// holds; one clean, with two commits that its upstream does not hold; one
/// clean with no upstream; and one clean and pushed. The first then stops
/// again, on the tree it was told of.
///
/// Expected behavior:
/// - the first continues the turn with the two stages named, that they were
///   not judged and that CI judges them, then the words on a commit, whole,
///   and remembers `commit`;
/// - the second and the third do so with the words on landing, and the
///   second remembers `land`;
/// - the fourth is one line for the person, whole, which names the two
///   stages, and remembers `unreached`;
/// - the first's second stop prints nothing and runs no lint.
#[test]
fn a_tree_with_a_stage_not_reached_is_told_the_stage_and_the_next_step_once() {
    let unreached = || Answer::Exits(3, String::new(), UNREACHED.to_owned());
    let dirty = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(
            "git status --porcelain",
            exits(0, " M crates/wire/src/lib.rs\n"),
        )
        .answering(LINTS, unreached());
    let ahead = pushed()
        .answering("git rev-list --count", exits(0, "2\n"))
        .answering(LINTS, unreached());
    let alone = pushed()
        .answering("@{upstream}", exits(128, ""))
        .answering(LINTS, unreached());
    let done = pushed().answering(LINTS, unreached());
    let said = |machine: &Machine| machine.written().first().map(|(_, text)| text.clone());

    assert_eq!(
        hook("stop", &dirty),
        [blocked(
            "The lints of `cargo xtask verify --fast` that ran pass. These could not reach their far side here, so they were not judged: `deny`, `reuse`. CI judges them with its network. This tree holds work that no commit holds. If the change is finished, commit it as `to-a-pull-request.md` of the skill `shipping` says; if it is not, end the turn. This is said once for this tree."
        )]
    );
    assert_eq!(said(&dirty), Some(format!("{}\nsaid commit\n", identity())));
    assert_eq!(
        hook("stop", &ahead),
        [blocked(
            "The lints of `cargo xtask verify --fast` that ran pass. These could not reach their far side here, so they were not judged: `deny`, `reuse`. CI judges them with its network. The branch `wt/x` holds 2 commit(s) that its upstream does not hold. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(said(&ahead), Some(format!("{}\nsaid land\n", identity())));
    assert_eq!(
        hook("stop", &alone),
        [blocked(
            "The lints of `cargo xtask verify --fast` that ran pass. These could not reach their far side here, so they were not judged: `deny`, `reuse`. CI judges them with its network. The branch `wt/x` has no upstream. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(
        hook("stop", &done),
        [told(
            "munus: the stop's `cargo xtask verify --fast` found nothing in what ran. These could not reach their far side here, so they were not judged: `deny`, `reuse`. CI judges them with its network."
        )]
    );
    assert_eq!(
        said(&done),
        Some(format!("{}\nsaid unreached\n", identity()))
    );

    let again = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .with_file(
            "target/xtask/hook/judged",
            &said(&dirty).unwrap_or_default(),
        );
    assert_eq!(hook("stop", &again), Vec::<String>::new());
    assert!(!again.fake.ran(LINTS));
}

/// A round of findings names the stages that could not reach their far side, apart from the tools that failed.
///
/// Scenario: a branch on which the lints exit 1 with two findings, the line
/// of a tool that failed, and the lines of two stages, `deny` and `reuse`,
/// that could not reach their far side.
///
/// Expected behavior:
/// - the round's reason is the opening line, the two findings, the line of
///   the one tool that failed, and last the sentence that names the two
///   stages, that they were not judged and that CI judges them;
/// - the tree is remembered with `red 2`.
#[test]
fn a_round_names_the_stages_not_reached_apart_from_the_tools_that_failed() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(
            LINTS,
            Answer::Exits(1, FINDINGS.to_owned(), format!("{UNREACHED}{NO_UVX}")),
        );

    let printed = hook("stop", &machine);

    assert_eq!(
        printed,
        [blocked(&format!(
            "`cargo xtask verify --fast` found 2 finding(s) in what this branch changes. Mend each as its `fix:` says, then run `cargo xtask verify --fast` yourself: the next stop of this turn judges nothing.\n{}\n1 tool(s) failed as well, so a stage did not run: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`.\nThese could not reach their far side here, so they were not judged: `deny`, `reuse`. CI judges them with its network.",
            FINDINGS.trim_end()
        ))]
    );
    assert_eq!(
        machine
            .written()
            .first()
            .map(|(_, text)| text.ends_with("\nsaid red 2\n")),
        Some(true)
    );
}

/// An exit of 3 judges a tree only where it names a stage, and no failed tool.
///
/// Scenario: two branches with one changed file on which the lints exit 3:
/// the first with one line on standard error that names no stage; the second
/// with the lines of two stages and that of a tool that is not on the
/// machine.
///
/// Expected behavior:
/// - each prints one line for the person, whole, that the tree could not be
///   judged: the first with what was last said, the second with the tool's
///   own line;
/// - neither continues the turn, and nothing is written.
#[test]
fn an_exit_of_three_judges_a_tree_only_where_it_names_a_stage_and_no_failed_tool() {
    let cases = [
        (
            "error: something else ended with 3\n".to_owned(),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: error: something else ended with 3 It is no finding of the change.",
        ),
        (
            format!("{UNREACHED}{NO_UVX}"),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`. It is no finding of the change.",
        ),
    ];
    for (printed, line) in cases {
        let machine = Machine::on_branch(TRACKED)
            .given(&stopping(Turn::First))
            .answering(LINTS, Answer::Exits(3, String::new(), printed));

        assert_eq!(hook("stop", &machine), [told(line)]);
        assert_eq!(machine.written(), []);
    }
}
