// SPDX-License-Identifier: Apache-2.0
//! The member's checks, the stage named `typescript`, after its install (`install`): `tsc`,
//! oxlint and Prettier, each the member's own, launched by its path in the member's install. Each
//! output
//! here is what TypeScript 7.0.2, oxlint 1.96.0 with oxlint-tsgolint 7.0.2009, or Prettier 3.10.2
//! printed for a scratch member installed by pnpm 12.26.0 from the same lock, offline, with the
//! network refused (`cases/{tsc,oxlint,prettier}/`).

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::{Member, tree};

/// The tree in git with a change of the member's module, and the member held.
fn member() -> Fake {
    tree("M\0sdk/typescript/src/index.ts\0", Member::Held)
}

/// The fix of an error of the compiler at the member's configuration.
const CONFIGURATION_FIX: &str = " — fix: Correct the member's configuration, `tsconfig.json`, or the path it is given by; `node_modules/.bin/tsc --project tsconfig.json --noEmit --pretty false` in `sdk/typescript` prints the compiler's whole message.";

/// The lines that the stage printed of its own: each finding whose path is in the member.
fn found(out: &[String]) -> Vec<String> {
    (out.iter())
        .filter(|line| line.contains("] sdk/typescript/"))
        .cloned()
        .collect()
}

/// The member's checks install it from its lock with no script, then launch its compiler, linter
/// and formatter by their paths in the install, in its folder, each given its configuration by
/// path.
///
/// Scenario: in git, a change of the member's `src/index.ts`; every tool passes, as each did on a
/// clean scratch member.
///
/// Expected behavior:
/// - pnpm runs once, in `/r/sdk/typescript`: `pnpm install --frozen-lockfile --prefer-offline
///   --ignore-scripts --ignore-pnpmfile`;
/// - then, in that folder and in that order, the programs `tsc`, `oxlint` and `prettier` of
///   `/r/sdk/typescript/node_modules/.bin/` start, by those paths: `tsc --project
///   /r/sdk/typescript/tsconfig.json --noEmit --pretty false`, `oxlint --config
///   /r/sdk/typescript/.oxlintrc.json --type-aware --format json --deny-warnings .` and
///   `prettier --config /r/sdk/typescript/.prettierrc.json --list-different .`;
/// - `verify --fast` finds nothing in the member.
#[test]
fn the_member_is_installed_from_its_lock_then_each_tool_runs_with_its_configuration_by_path() {
    let fake = member().answering(
        "oxlint --config",
        exits(0, include_str!("cases/oxlint/clean.txt")),
    );

    let run = run("verify --fast", &fake);

    let tools = [
        "tsc --project /r/sdk/typescript/tsconfig.json --noEmit --pretty false",
        "oxlint --config /r/sdk/typescript/.oxlintrc.json --type-aware --format json --deny-warnings .",
        "prettier --config /r/sdk/typescript/.prettierrc.json --list-different .",
    ];
    assert_eq!(
        fake.lines("pnpm "),
        ["pnpm install --frozen-lockfile --prefer-offline --ignore-scripts --ignore-pnpmfile"]
    );
    assert_eq!(
        fake.programs("node_modules/.bin/"),
        ["tsc", "oxlint", "prettier"]
            .map(|tool| format!("/r/sdk/typescript/node_modules/.bin/{tool}"))
    );
    assert_eq!(
        tools.map(|line| fake.lines(line)),
        tools.map(|line| vec![line.to_owned()])
    );
    let folders = ["pnpm install", tools[0], tools[1], tools[2]].map(|key| fake.folders(key));
    assert_eq!(
        folders,
        [(); 4].map(|()| vec![std::path::PathBuf::from("/r/sdk/typescript")])
    );
    assert_eq!(found(&run.out), Vec::<String>::new());
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// Each error of the compiler is a finding under its code at its file and line, the lines it
/// indents below joined to its message.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `tsc` exits 1, printing three
/// errors as TypeScript 7.0.2 did: `TS2322` at line 1 of `src/bad.ts`, `TS2345` at line 9 of
/// `src/chained.ts` with two lines below it, and `TS2362` at line 2 of `src/worse.ts`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the three findings, in the compiler's order;
/// - the second's message is its three lines, joined.
#[test]
fn each_error_of_the_compiler_is_a_finding_under_its_code_at_its_line() {
    let fake = member().answering(
        "tsc --project",
        exits(1, include_str!("cases/tsc/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let fix = "fix: Correct the type, or the code it types; `node_modules/.bin/tsc --project tsconfig.json --noEmit --pretty false` in `sdk/typescript` prints the compiler's whole message.";
    assert_eq!(
        found(&run.out),
        [
            format!(
                "[TS2322] sdk/typescript/src/bad.ts:1: Type 'string' is not assignable to type 'number'. — {fix}"
            ),
            format!(
                "[TS2345] sdk/typescript/src/chained.ts:9: Argument of type '{{ x: string; }}' is not assignable to parameter of type 'Point'. Types of property 'x' are incompatible. Type 'string' is not assignable to type 'number'. — {fix}"
            ),
            format!(
                "[TS2362] sdk/typescript/src/worse.ts:2: The left-hand side of an arithmetic operation must be of type 'any', 'number', 'bigint' or an enum type. — {fix}"
            ),
        ]
    );
}

/// An option of the compiler's configuration that it does not know is a finding at its line.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `tsc` exits 1, printing `TS5023`
/// at line 3 of `tsconfig.json`, as TypeScript 7.0.2 did for an option named `strictt`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the one finding `TS5023` at `sdk/typescript/tsconfig.json:3`,
///   whose fix speaks of the member's configuration, not of a type.
#[test]
fn an_option_the_compiler_does_not_know_is_a_finding_at_its_line() {
    let fake = member().answering(
        "tsc --project",
        exits(1, include_str!("cases/tsc/config.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let lines = found(&run.out);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with(
            "[TS5023] sdk/typescript/tsconfig.json:3: Unknown compiler option 'strictt'."
        ) && lines[0].ends_with(CONFIGURATION_FIX),
        "{}",
        lines[0]
    );
}

/// An error of the compiler that names no file is the configuration's, a finding at line 1 of
/// the member's `tsconfig.json`.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `tsc` exits 1, printing `TS5058`
/// with no file before it, as TypeScript 7.0.2 did when the configuration given by path was
/// missing.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the one finding `TS5058` at `sdk/typescript/tsconfig.json:1`,
///   saying what the compiler said, whose fix speaks of the member's configuration, not of a
///   type.
#[test]
fn an_error_of_the_compiler_at_no_file_is_a_finding_at_its_configuration() {
    let fake = member().answering(
        "tsc --project",
        exits(1, include_str!("cases/tsc/noconfig.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let lines = found(&run.out);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with(
            "[TS5058] sdk/typescript/tsconfig.json:1: The specified path does not exist: '/r/sdk/typescript/tsconfig.json'."
        ) && lines[0].ends_with(CONFIGURATION_FIX),
        "{}",
        lines[0]
    );
}

/// Each diagnostic of the linter is a finding under its rule, at the line its label marks, with
/// what the label says, and the rule's help as its fix.
///
/// Scenario: in git, a change of the member's `src/index.ts`; oxlint exits 1, its JSON report as
/// oxlint 1.96.0 wrote it with oxlint-tsgolint 7.0.2009: a `debugger` at line 2 of
/// `src/debug.ts`, and a floating promise, a type-aware rule, at line 6 of `src/promise.ts`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the two findings, the first under `eslint(no-debugger)`, the
///   second under `typescript(no-floating-promises)` saying the promise's type.
#[test]
fn each_diagnostic_of_the_linter_is_a_finding_under_its_rule_at_its_line() {
    let fake = member().answering(
        "oxlint --config",
        exits(1, include_str!("cases/oxlint/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        found(&run.out),
        [
            "[eslint(no-debugger)] sdk/typescript/src/debug.ts:2: `debugger` statement is not allowed. — fix: Remove the debugger statement.",
            "[typescript(no-floating-promises)] sdk/typescript/src/promise.ts:6: Promises must be awaited, add void operator to ignore. This unhandled promise-like value has type `Promise<number>`. — fix: The promise must end with a call to .catch, or end with a call to .then with a rejection handler, or be explicitly marked as ignored with the `void` operator.",
        ]
    );
}

/// A file that the formatter would change is a finding at the file.
///
/// Scenario: in git, a change of the member's `src/index.ts`; Prettier exits 1, listing
/// `src/ugly.ts`, as Prettier 3.10.2 did.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the one finding `prettier` at `sdk/typescript/src/ugly.ts:1`,
///   whose fix writes the file.
#[test]
fn a_file_the_formatter_would_change_is_a_finding_at_the_file() {
    let fake = member().answering(
        "prettier --config",
        exits(1, include_str!("cases/prettier/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        found(&run.out),
        [
            "[prettier] sdk/typescript/src/ugly.ts:1: The file is not formatted as Prettier formats it under the member's `.prettierrc.json`. — fix: Run `node_modules/.bin/prettier --config .prettierrc.json --write src/ugly.ts` in `sdk/typescript`, and keep what it writes."
        ]
    );
}

/// A configuration that the linter or the formatter refuses is a failed tool that quotes it.
///
/// Scenario: in git, a change of the member's `src/index.ts`; oxlint exits 1, printing that it
/// failed to parse its configuration, which names a rule it does not have; Prettier exits 2,
/// printing on standard error that its configuration is no JSON; each as it did.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with no finding in the member;
/// - one tool line says that `oxlint` failed, quoting its last line, and one that `prettier`
///   failed, quoting its own.
#[test]
fn a_configuration_the_linter_or_the_formatter_refuses_is_a_failed_tool() {
    let fake = member()
        .answering(
            "oxlint --config",
            exits(1, include_str!("cases/oxlint/config.txt")),
        )
        .answering(
            "prettier --config",
            Answer::Exits(
                2,
                String::new(),
                include_str!("cases/prettier/config.txt").to_owned(),
            ),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(found(&run.out), Vec::<String>::new());
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(
        lines[0].starts_with("tool `oxlint` failed: `node_modules/.bin/oxlint`")
            && lines[0].contains("x Rule 'no-such-rule' not found in plugin 'typescript'"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with("tool `prettier` failed: `node_modules/.bin/prettier`")
            && lines[1].contains("ended with code 2"),
        "{}",
        lines[1]
    );
}

/// A change outside the member does not run its checks, and the note says why.
///
/// Scenario: in git, a change of `crates/a.rs` alone, beside the member.
///
/// Expected behavior:
/// - pnpm does not run;
/// - the note of the stage `typescript` says that nothing under `sdk/typescript/` changed.
#[test]
fn a_change_outside_the_member_does_not_run_its_checks() {
    let fake = tree("M\0crates/a.rs\0", Member::Held);

    let run = run("verify --fast", &fake);

    assert_eq!(fake.lines("pnpm "), Vec::<String>::new());
    assert!(
        (run.err.iter()).any(|line| line.starts_with("note: `typescript` did not run")
            && line.contains("nothing under `sdk/typescript/`")),
        "{:#?}",
        run.err
    );
}

/// A tool that the member's install did not link is a failed tool that names its package, and no
/// program of its name elsewhere runs in its place.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the member's install linked `tsc`
/// and `oxlint` but no `prettier`; a program `prettier` elsewhere would pass, listing no file.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `prettier` failed, not linked by the install,
///   and its fix names `prettier` in the member's `devDependencies`;
/// - no program `prettier` runs, and the member's two other tools do, by their paths.
#[test]
fn a_tool_the_install_did_not_link_is_a_failed_tool_and_nothing_runs_in_its_place() {
    let fake = tree(
        "M\0sdk/typescript/src/index.ts\0",
        Member::Unlinked("prettier"),
    )
    .answering(
        "oxlint --config",
        exits(0, include_str!("cases/oxlint/clean.txt")),
    )
    .answering("prettier --config", exits(0, ""));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `prettier` failed: The install of `sdk/typescript` linked no `node_modules/.bin/prettier`: it did not bring `prettier`, and no program of that name elsewhere is run in its place. — fix: Name `prettier` in the `devDependencies` of `sdk/typescript/package.json`, run `pnpm install` there, and keep the lock in the change."
        ]
    );
    assert_eq!(fake.lines("prettier --config"), Vec::<String>::new());
    assert_eq!(fake.programs("node_modules/.bin/").len(), 2);
}

/// A linked tool whose program cannot start is a failed tool, and no program of its name
/// elsewhere is run in its place.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install linked each tool, and
/// `node_modules/.bin/prettier` cannot start, as a folder or a link to nothing cannot.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `prettier` failed, its program in the install
///   could not start, with the fix to install again;
/// - every program started is one of the install's, by its path: none is a bare `prettier`.
#[test]
fn a_linked_tool_that_cannot_start_is_a_failed_tool_and_nothing_runs_in_its_place() {
    let fake = member()
        .answering(
            "oxlint --config",
            exits(0, include_str!("cases/oxlint/clean.txt")),
        )
        .answering("prettier --config", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `prettier` failed: The program `node_modules/.bin/prettier` of `sdk/typescript`'s install could not start: it names no file. — fix: Run `pnpm install` in `sdk/typescript` again, which links each program afresh."
        ]
    );
    assert_eq!(
        fake.programs("prettier"),
        ["/r/sdk/typescript/node_modules/.bin/prettier"]
    );
}

/// oxlint is given the install's type-aware linter by its path, and its type-aware finding stands.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install linked each tool and
/// `tsgolint`; oxlint exits 1 with its report of a scratch member's `debugger` statement and
/// floating promise, as recorded with `OXLINT_TSGOLINT_PATH` set to the install's `tsgolint`.
///
/// Expected behavior:
/// - oxlint finds `OXLINT_TSGOLINT_PATH` set to `/r/sdk/typescript/node_modules/.bin/tsgolint`;
/// - the findings are the two of the report, `typescript(no-floating-promises)` among them.
#[test]
fn the_install_s_type_aware_linter_is_given_to_oxlint_by_its_path_and_its_finding_stands() {
    let fake = member().answering(
        "oxlint --config",
        exits(1, include_str!("cases/oxlint/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(
        fake.found("oxlint --config", "OXLINT_TSGOLINT_PATH"),
        [Some(
            "/r/sdk/typescript/node_modules/.bin/tsgolint".to_owned()
        )]
    );
    let lines = found(&run.out);
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(
        lines[1].starts_with("[typescript(no-floating-promises)] sdk/typescript/src/"),
        "{lines:#?}"
    );
}

/// A type-aware linter that the install did not link, or whose entry is a folder or names
/// nothing, is a failed tool: oxlint is never left to look one up elsewhere.
///
/// Scenario: in git, a change of the member's `src/index.ts`, which varies three ways: the
/// install linked no `tsgolint`; its `tsgolint` is a folder; its `tsgolint` is a link to nothing.
/// In the last two, oxlint, given that path, exits 1 with what it printed for it, as recorded,
/// the scratch member's folder made the fake's.
///
/// Expected behavior:
/// - with no link, oxlint does not run, and the one tool line names `oxlint-tsgolint` in the
///   member's `devDependencies`;
/// - with a folder or a link to nothing, the one tool line is oxlint's failure, quoting what it
///   printed of the path it was given;
/// - each exits 2 with no finding of the member's.
#[test]
fn a_type_aware_linter_not_linked_or_that_is_no_program_is_a_failed_tool() {
    let cases = [
        (
            None,
            "The install of `sdk/typescript` linked no `node_modules/.bin/tsgolint`: it did not bring `oxlint-tsgolint`",
        ),
        (
            Some(include_str!("cases/oxlint/tsgolint-folder.txt")),
            "`node_modules/.bin/oxlint` ended with code 1 and reported no finding. It printed: Failed to find type-aware linter executable: OXLINT_TSGOLINT_PATH points to directory",
        ),
        (
            Some(include_str!("cases/oxlint/tsgolint-dangling.txt")),
            "`node_modules/.bin/oxlint` ended with code 1 and reported no finding. It printed: Failed to find type-aware linter executable: OXLINT_TSGOLINT_PATH points to '/r/sdk/typescript/node_modules/.bin/tsgolint' which does not exist",
        ),
    ];
    for (printed, said) in cases {
        let fake = match printed {
            None => tree(
                "M\0sdk/typescript/src/index.ts\0",
                Member::Unlinked("tsgolint"),
            ),
            Some(printed) => member().answering("oxlint --config", exits(1, printed)),
        };

        let run = run("verify --fast", &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{said}");
        let lines = tool_lines(&run.err);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with(&format!("tool `oxlint` failed: {said}")),
            "{lines:#?}"
        );
        assert_eq!(found(&run.out), Vec::<String>::new());
        assert_eq!(
            fake.lines("oxlint --config").len(),
            usize::from(printed.is_some())
        );
    }
}

/// The caller's own type-aware linter is not the one oxlint is given: the install's replaces it.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the caller's environment sets
/// `OXLINT_TSGOLINT_PATH` to `/r/stub`, a program that would find nothing; oxlint answers with its
/// recorded report of a floating promise, as the install's linter finds it.
///
/// Expected behavior:
/// - oxlint finds `OXLINT_TSGOLINT_PATH` set to the install's `tsgolint`, not to `/r/stub`;
/// - the finding `typescript(no-floating-promises)` stands.
#[test]
fn the_caller_s_own_type_aware_linter_is_replaced_by_the_install_s() {
    let fake = member()
        .with_var("OXLINT_TSGOLINT_PATH", "/r/stub")
        .answering(
            "oxlint --config",
            exits(1, include_str!("cases/oxlint/found.txt")),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(
        fake.found("oxlint --config", "OXLINT_TSGOLINT_PATH"),
        [Some(
            "/r/sdk/typescript/node_modules/.bin/tsgolint".to_owned()
        )]
    );
    assert!(
        found(&run.out)
            .iter()
            .any(|line| line.starts_with("[typescript(no-floating-promises)]")),
        "{:#?}",
        run.out
    );
}

/// A diagnostic of the linter's own, under no rule, is a finding under `oxlint` at its line.
///
/// Scenario: in git, a change of the member's `src/index.ts`; oxlint exits 1, its JSON report as
/// oxlint 1.96.0 wrote it under `--deny-warnings` for a disable directive at line 1 of
/// `src/unused.ts` that silences nothing: a diagnostic with no `code` and no `help`; in a second
/// run, the same diagnostic with an empty `code` and a `help`.
///
/// Expected behavior:
/// - the first run exits 1, with the one finding `oxlint` at `sdk/typescript/src/unused.ts:1`,
///   saying oxlint's words, whose fix runs oxlint in the member to read its whole report;
/// - the second's one finding is under `oxlint` too, whose fix is the help;
/// - neither prints a finding under an empty id, and no tool failed.
#[test]
fn a_diagnostic_of_the_linter_under_no_rule_is_a_finding_under_oxlint() {
    let unused = include_str!("cases/oxlint/unused.txt");
    let helped = unused.replacen(
        "\"message\":",
        "\"code\": \"\", \"help\": \"Remove the directive.\", \"message\":",
        1,
    );
    let (first, second) = (
        run(
            "verify --fast",
            &member().answering("oxlint --config", exits(1, unused)),
        ),
        run(
            "verify --fast",
            &member().answering("oxlint --config", exits(1, &helped)),
        ),
    );

    assert_eq!(first.exit, Exit::Findings);
    assert_eq!(
        found(&first.out),
        [
            "[oxlint] sdk/typescript/src/unused.ts:1: Unused oxlint-disable directive (no problems were reported). — fix: Run `node_modules/.bin/oxlint --config .oxlintrc.json --type-aware --format json --deny-warnings .` in `sdk/typescript` to read oxlint's whole report."
        ]
    );
    assert_eq!(
        found(&second.out),
        [
            "[oxlint] sdk/typescript/src/unused.ts:1: Unused oxlint-disable directive (no problems were reported). — fix: Remove the directive."
        ]
    );
    for run in [&first, &second] {
        assert!(
            !run.out.iter().any(|line| line.starts_with("[]")),
            "{:#?}",
            run.out
        );
        assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    }
}

/// A warning of the linter is a finding, as an error is.
///
/// Scenario: in git, a change of the member's `src/index.ts`; oxlint exits 1, its JSON report as
/// oxlint 1.96.0 wrote it under `--deny-warnings` for a configuration that names
/// `eslint/no-debugger` a warning: a `debugger` at line 2 of `src/debug.ts`, of severity
/// `warning`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the one finding `eslint(no-debugger)` at
///   `sdk/typescript/src/debug.ts:2`, and no tool failed.
#[test]
fn a_warning_of_the_linter_is_a_finding_as_an_error_is() {
    let fake = member().answering(
        "oxlint --config",
        exits(1, include_str!("cases/oxlint/warn.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        found(&run.out),
        [
            "[eslint(no-debugger)] sdk/typescript/src/debug.ts:2: `debugger` statement is not allowed. — fix: Remove the debugger statement."
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// An option of the formatter's configuration that it does not know is a finding at the
/// configuration, and any other warning it prints is one at the member, each said once.
///
/// Scenario: in git, a change of the member's `src/index.ts`; Prettier exits 0, listing no file,
/// printing on standard error what Prettier 3.10.2 printed for a configuration naming
/// `printWidht`, once for each file it read; in a second run, what it printed for a
/// configuration naming `jsxBracketSameLine`, an option it no longer reads.
///
/// Expected behavior:
/// - the first run exits 1, with the one finding `prettier` at
///   `sdk/typescript/.prettierrc.json:1`, quoting `Ignored unknown option { printWidht: 100 }`;
/// - the second exits 1, with the one finding `prettier` at `sdk/typescript:1`, quoting
///   `jsxBracketSameLine is deprecated.`.
#[test]
fn an_option_the_formatter_does_not_know_is_a_finding_at_its_configuration() {
    let warned = |printed: &str| Answer::Exits(0, String::new(), printed.to_owned());
    let unknown = member().answering(
        "prettier --config",
        warned(include_str!("cases/prettier/unknown.txt")),
    );
    let deprecated = member().answering(
        "prettier --config",
        warned(include_str!("cases/prettier/deprecated.txt")),
    );

    let (unknown_run, deprecated_run) = (
        run("verify --fast", &unknown),
        run("verify --fast", &deprecated),
    );

    assert_eq!(unknown_run.exit, Exit::Findings);
    assert_eq!(
        found(&unknown_run.out),
        [
            "[prettier] sdk/typescript/.prettierrc.json:1: Prettier does not know an option of the configuration, and formats as if it were not there. It printed: Ignored unknown option { printWidht: 100 }. Did you mean printWidth? — fix: Name an option that Prettier reads, as its line says, or remove it."
        ]
    );
    assert_eq!(deprecated_run.exit, Exit::Findings);
    let said: Vec<&String> = (deprecated_run.out.iter())
        .filter(|line| line.starts_with("[prettier] sdk/typescript:1: "))
        .collect();
    assert_eq!(said.len(), 1, "{:#?}", deprecated_run.out);
    assert!(
        said[0].starts_with(
            "[prettier] sdk/typescript:1: Prettier printed: jsxBracketSameLine is deprecated."
        ),
        "{}",
        said[0]
    );
}

/// A formatter that ends with the code by which it says it could not do its work is a failed
/// tool, beside the files it listed.
///
/// Scenario: in git, a change of the member's `src/index.ts`; Prettier exits 2, as Prettier
/// 3.10.2 did, listing `src/ugly.ts` and printing on standard error that it could not parse
/// `src/syntax.ts`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, as a run with a finding does, whatever tool failed beside it;
/// - its one `prettier` finding is at `sdk/typescript/src/ugly.ts:1`: the error is not said twice;
/// - one tool line says that `prettier` failed with code 2, quoting its first error, the syntax
///   error of `src/syntax.ts`.
#[test]
fn a_formatter_that_could_not_do_its_work_is_a_failed_tool_beside_its_list() {
    let fake = member().answering(
        "prettier --config",
        Answer::Exits(
            2,
            include_str!("cases/prettier/syntax-out.txt").to_owned(),
            include_str!("cases/prettier/syntax.txt").to_owned(),
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let found: Vec<&String> = (run.out.iter())
        .filter(|line| line.starts_with("[prettier]"))
        .collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].starts_with("[prettier] sdk/typescript/src/ugly.ts:1: "),
        "{}",
        found[0]
    );
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(
        lines[0].starts_with("tool `prettier` failed: `node_modules/.bin/prettier`")
            && lines[0].contains("ended with code 2, by which it says it could not do its work. It printed: src/syntax.ts: SyntaxError: Variable declaration expected. (1:14)"),
        "{}",
        lines[0]
    );
}

/// An error of the compiler in a file outside the member is a finding at that file's own path.
///
/// Scenario: in git, a change of the member's `src/index.ts`, whose configuration takes in
/// `../shared/*.ts`; `tsc` exits 1, printing two errors at line 1 of `../shared/far.ts`, as
/// TypeScript 7.0.2 did.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with `TS1287` and `TS2322`, each at `sdk/shared/far.ts:1`.
#[test]
fn an_error_of_the_compiler_outside_the_member_is_a_finding_at_its_own_path() {
    let fake = member().answering("tsc --project", exits(1, include_str!("cases/tsc/far.txt")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let heads: Vec<String> = (run.out.iter())
        .filter(|line| line.starts_with("[TS"))
        .filter_map(|line| line.split(": ").next().map(str::to_owned))
        .collect();
    assert_eq!(
        heads,
        [
            "[TS1287] sdk/shared/far.ts:1",
            "[TS2322] sdk/shared/far.ts:1"
        ]
    );
}
