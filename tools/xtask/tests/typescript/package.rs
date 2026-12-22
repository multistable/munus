// SPDX-License-Identifier: Apache-2.0
//! The member's last check, the package's: its `check.ts`, run by Node in its folder after the
//! compiler, the linter and the formatter (`lint`), each fault it prints read into a finding
//! under `package`. Each output here is what `check.ts` printed under Node 26.15.1 for the member
//! with faults planted, its folder written as the fake tree's `/r/sdk/typescript`
//! (`cases/check/`).

use xtask::finding::Exit;

use crate::fake::{Answer, exits, run, tool_lines};
use crate::lint::{found, member};

/// The package's check runs last, as `node check.ts` in the member's folder, without the
/// variables by which a caller's Node would load code of its own.
///
/// Scenario: in git, a change of the member's `src/index.ts`; every check passes, the package's
/// printing nothing, as it did for the member as committed.
///
/// Expected behavior:
/// - after Prettier, `node check.ts` starts once, by the program `node`, in `/r/sdk/typescript`;
/// - `NODE_OPTIONS` and `NODE_TEST_CONTEXT` are removed from its environment;
/// - `verify --fast` finds nothing in the member.
#[test]
fn the_package_check_runs_last_by_node_in_the_member_folder() {
    let fake = member().answering(
        "oxlint --config",
        exits(0, include_str!("cases/oxlint/clean.txt")),
    );

    let run = run("verify --fast", &fake);

    let order: Vec<String> = (fake.started("").into_iter())
        .filter(|invocation| invocation.cwd == std::path::Path::new("/r/sdk/typescript"))
        .map(|invocation| invocation.shown())
        .filter(|shown| !shown.starts_with("pnpm "))
        .collect();
    assert_eq!(
        order.last().map(String::as_str),
        Some("node check.ts"),
        "{order:#?}"
    );
    assert_eq!(fake.lines("node check.ts"), ["node check.ts"]);
    assert_eq!(
        fake.folders("node check.ts"),
        [std::path::PathBuf::from("/r/sdk/typescript")]
    );
    let started = fake.started("node check.ts");
    assert_eq!(
        started
            .iter()
            .map(|invocation| invocation.program.as_str())
            .collect::<Vec<_>>(),
        ["node"]
    );
    assert_eq!(started[0].unset, ["NODE_OPTIONS", "NODE_TEST_CONTEXT"]);
    assert_eq!(found(&run.out), Vec::<String>::new());
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// Each fault that the package's check prints is a finding under `package` at its file and
/// line, its message the checker's and what it said.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `node check.ts` exits 1, printing
/// what it printed for the member with three faults planted: a `dependencies` entry, at line 43
/// of `package.json`; `"./*"` in its exports, which let `tests/consumer/deep.ts`'s second deep
/// import resolve, under each configuration of the consumer; and an index of the wire's types
/// back to `Json`, said at line 1 of `src/wire/act.ts`, twice.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with five `package` findings, in the order of their paths: at
///   `sdk/typescript/package.json:43`, twice `sdk/typescript/src/wire/act.ts:1`, and twice
///   `sdk/typescript/tests/consumer/deep.ts:9`;
/// - each message opens with the checker's name quoted, `` `dependencies` `` or
///   `` `tsc (<configuration>)` ``, the compiler's code kept in it;
/// - each fix names the check's command, `node check.ts`, in `sdk/typescript`.
#[test]
fn each_fault_the_package_check_prints_is_a_finding_under_package_at_its_line() {
    let fake = member().answering(
        "node check.ts",
        exits(1, include_str!("cases/check/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let found: Vec<&String> = (run.out.iter())
        .filter(|line| line.starts_with("[package]"))
        .collect();
    let heads: Vec<&str> = (found.iter())
        .filter_map(|line| line.split(": ").next())
        .collect();
    assert_eq!(
        heads,
        [
            "[package] sdk/typescript/package.json:43",
            "[package] sdk/typescript/src/wire/act.ts:1",
            "[package] sdk/typescript/src/wire/act.ts:1",
            "[package] sdk/typescript/tests/consumer/deep.ts:9",
            "[package] sdk/typescript/tests/consumer/deep.ts:9",
        ]
    );
    assert!(
        found[0].starts_with("[package] sdk/typescript/package.json:43: `dependencies`: `dependencies` names a package"),
        "{}",
        found[0]
    );
    assert!(
        found[1].contains(": `tsc (tsconfig.default.json)`: in the package's `dist/wire/act.d.ts`, line 40: TS2411: "),
        "{}",
        found[1]
    );
    assert!(
        (found[3..].iter()).any(|line| line.starts_with("[package] sdk/typescript/tests/consumer/deep.ts:9: `tsc (tsconfig.strictest.json)`: TS2578: Unused '@ts-expect-error' directive.")),
        "{found:#?}"
    );
    assert!(
        (found.iter()).all(|line| line.ends_with(" — fix: Correct what the check names; `node check.ts` in `sdk/typescript` prints the package's whole check.")),
        "{found:#?}"
    );
}

/// What publint and attw find of the packed package is a finding under `package` at the line of
/// `package.json` that the check names.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `node check.ts` exits 1, printing
/// what it printed for the member whose exports name types at a file the build does not write:
/// publint's finding, and attw's two, under `node16-esm` and `bundler`, each at line 12.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with three `package` findings at `sdk/typescript/package.json:12`,
///   whose messages open with the checker quoted: `` `publint` `` once and `` `attw` `` twice.
#[test]
fn what_publint_and_attw_find_is_a_finding_under_package_at_the_manifest() {
    let fake = member().answering(
        "node check.ts",
        exits(1, include_str!("cases/check/missing.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let mut said: Vec<&str> = (run.out.iter())
        .filter_map(|line| line.strip_prefix("[package] sdk/typescript/package.json:12: "))
        .filter_map(|line| line.split(": ").next())
        .collect();
    said.sort_unstable();
    assert_eq!(said, ["`attw`", "`attw`", "`publint`"]);
}

/// A package's check that could not run a step of its own is a failed tool, quoting what it
/// said.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `node check.ts` exits 2, printing
/// on standard error what it printed where its install had no `attw`.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `check.ts` failed, `node check.ts` ended with
///   code 2, by which it says it could not do its work, quoting that `attw` could not run, with
///   the fix to run `node check.ts` in the member.
#[test]
fn a_package_check_that_could_not_run_a_step_is_a_failed_tool() {
    let fake = member().answering(
        "node check.ts",
        Answer::Exits(
            2,
            String::new(),
            include_str!("cases/check/stopped.txt").to_owned(),
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `check.ts` failed: `node check.ts` ended with code 2, by which it says it could not do its work. It printed: The package's check could not run: `/r/sdk/typescript/node_modules/.bin/attw` could not run: spawnSync /r/sdk/typescript/node_modules/.bin/attw ENOENT. — fix: Run `node check.ts` in the member to read the whole of its output, and correct what stops it."
        ]
    );
}

/// A Node that cannot start for the package's check is a failed tool that names the Node
/// pinned.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `node` names no file on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `check.ts` failed, `node` could not start for
///   it, with the fix to install Node 26.15.1, the version the fake pins.
#[test]
fn a_node_that_cannot_start_for_the_package_check_is_a_failed_tool() {
    let fake = member().answering("node check.ts", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `check.ts` failed: `node` could not start for `sdk/typescript`'s `check.ts`: it names no file. — fix: Install Node 26.15.1 and put it on `PATH`; `cargo xtask doctor` shows the version."
        ]
    );
}
