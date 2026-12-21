// SPDX-License-Identifier: Apache-2.0
//! The member's checks, the stage named `typescript`: its install from its lock, then `tsc`,
//! oxlint and Prettier, each the member's own, run by pnpm. Each output here is what pnpm
//! 12.26.0, TypeScript 7.0.2, oxlint 1.96.0 with oxlint-tsgolint 7.0.2009, or Prettier 3.10.2
//! printed for a scratch member installed from the same lock, offline, with the network refused
//! (`cases/{pnpm,tsc,oxlint,prettier}/`).

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::{Member, tree};

/// The tree in git with a change of the member's module, and the member held.
fn member() -> Fake {
    tree("M\0sdk/typescript/src/index.ts\0", Member::Held)
}

/// The lines that the stage printed of its own: each finding whose path is in the member.
fn found(out: &[String]) -> Vec<String> {
    (out.iter())
        .filter(|line| line.contains("] sdk/typescript/"))
        .cloned()
        .collect()
}

/// The member's checks install it from its lock with no script, then run its compiler, linter
/// and formatter by pnpm in its folder, each given its configuration by path.
///
/// Scenario: in git, a change of the member's `src/index.ts`; every tool passes, as each did on a
/// clean scratch member.
///
/// Expected behavior:
/// - pnpm runs, in `/r/sdk/typescript`: `pnpm install --frozen-lockfile --prefer-offline
///   --ignore-scripts`, then `pnpm exec tsc --project /r/sdk/typescript/tsconfig.json --noEmit
///   --pretty false`, `pnpm exec oxlint --config /r/sdk/typescript/.oxlintrc.json --type-aware
///   --format json --deny-warnings .` and `pnpm exec prettier --config
///   /r/sdk/typescript/.prettierrc.json --list-different .`, in that order;
/// - `verify --fast` finds nothing in the member.
#[test]
fn the_member_is_installed_from_its_lock_then_each_tool_runs_with_its_configuration_by_path() {
    let fake = member().answering(
        "exec oxlint",
        exits(0, include_str!("cases/oxlint/clean.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(
        fake.lines("pnpm "),
        [
            "pnpm install --frozen-lockfile --prefer-offline --ignore-scripts",
            "pnpm exec tsc --project /r/sdk/typescript/tsconfig.json --noEmit --pretty false",
            "pnpm exec oxlint --config /r/sdk/typescript/.oxlintrc.json --type-aware --format json --deny-warnings .",
            "pnpm exec prettier --config /r/sdk/typescript/.prettierrc.json --list-different .",
        ]
    );
    assert_eq!(
        fake.folders("pnpm "),
        vec![std::path::PathBuf::from("/r/sdk/typescript"); 4]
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
    let fake = member().answering("exec tsc", exits(1, include_str!("cases/tsc/found.txt")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let fix = "fix: Correct the type, or the code it types; `pnpm exec tsc --project tsconfig.json --noEmit` in `sdk/typescript` prints the compiler's whole message.";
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
/// - `verify --fast` exits 1, with the one finding `TS5023` at `sdk/typescript/tsconfig.json:3`.
#[test]
fn an_option_the_compiler_does_not_know_is_a_finding_at_its_line() {
    let fake = member().answering("exec tsc", exits(1, include_str!("cases/tsc/config.txt")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let lines = found(&run.out);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with(
            "[TS5023] sdk/typescript/tsconfig.json:3: Unknown compiler option 'strictt'."
        ),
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
///   saying what the compiler said.
#[test]
fn an_error_of_the_compiler_at_no_file_is_a_finding_at_its_configuration() {
    let fake = member().answering("exec tsc", exits(1, include_str!("cases/tsc/noconfig.txt")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let lines = found(&run.out);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with(
            "[TS5058] sdk/typescript/tsconfig.json:1: The specified path does not exist: '/r/sdk/typescript/tsconfig.json'."
        ),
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
        "exec oxlint",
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
        "exec prettier",
        exits(1, include_str!("cases/prettier/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        found(&run.out),
        [
            "[prettier] sdk/typescript/src/ugly.ts:1: The file is not formatted as Prettier formats it under the member's `.prettierrc.json`. — fix: Run `pnpm exec prettier --config .prettierrc.json --write src/ugly.ts` in `sdk/typescript`, and keep what it writes."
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
            "exec oxlint",
            exits(1, include_str!("cases/oxlint/config.txt")),
        )
        .answering(
            "exec prettier",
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
        lines[0].starts_with("tool `oxlint` failed: `pnpm exec oxlint")
            && lines[0].contains("x Rule 'no-such-rule' not found in plugin 'typescript'"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with("tool `prettier` failed: `pnpm exec prettier")
            && lines[1].contains("ended with code 2"),
        "{}",
        lines[1]
    );
}

/// A lock that does not match the member's manifest, or that pnpm wrote under other settings,
/// is a finding at the lock, and no tool runs.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install exits 1, printing on
/// standard error what pnpm 12.26.0 did for a manifest naming another version of Prettier, then,
/// in a second run, what it did for a workspace setting `autoInstallPeers: false` the lock was
/// not written under.
///
/// Expected behavior:
/// - the first run finds ``[pnpm] sdk/typescript/pnpm-lock.yaml:1: The lockfile does not match
///   `package.json`.``, and runs no tool of the member;
/// - the second finds the lock written under other settings, quoting pnpm's reason.
#[test]
fn a_lock_that_does_not_match_the_manifest_or_the_settings_is_a_finding_at_the_lock() {
    let refused = |printed: &str| Answer::Exits(1, String::new(), printed.to_owned());
    let stale = member().answering(
        "pnpm install",
        refused(include_str!("cases/pnpm/stale.txt")),
    );
    let mismatch = member().answering(
        "pnpm install",
        refused(include_str!("cases/pnpm/mismatch.txt")),
    );

    let (stale_run, mismatch_run) = (
        run("verify --fast", &stale),
        run("verify --fast", &mismatch),
    );

    assert_eq!(
        found(&stale_run.out),
        [
            "[pnpm] sdk/typescript/pnpm-lock.yaml:1: The lockfile does not match `package.json`. — fix: Run `pnpm install` in `sdk/typescript/` and commit `pnpm-lock.yaml` with `package.json`."
        ]
    );
    assert_eq!(stale.lines("pnpm exec"), Vec::<String>::new());
    assert_eq!(
        found(&mismatch_run.out),
        [
            "[pnpm] sdk/typescript/pnpm-lock.yaml:1: The lockfile was written under other settings than the project gives: Cannot proceed with the frozen installation. The current \"settings.autoInstallPeers\" configuration doesn't match the value found in the lockfile. — fix: Run `pnpm install` in `sdk/typescript/`, which writes the lockfile again under the settings, and commit it with `pnpm-workspace.yaml`."
        ]
    );
}

/// A setting that pnpm does not read, though it installs, is a finding at the setting's line,
/// and the tools still run.
///
/// Scenario: in git, a change of the member's `src/index.ts`, whose `pnpm-workspace.yaml` names
/// `minimumReleaseAg` at line 2 and whose `package.json` holds a `pnpm` field at line 24; the
/// install exits 0, printing the two warnings that pnpm 12.26.0 printed for them.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with a `pnpm` finding at `sdk/typescript/package.json:24`, and one
///   at `sdk/typescript/pnpm-workspace.yaml:2` naming `minimumReleaseAg`;
/// - each of the member's three tools runs.
#[test]
fn a_setting_pnpm_does_not_read_is_a_finding_at_its_line() {
    let fake = member()
        .with_file(
            "/r/sdk/typescript/pnpm-workspace.yaml",
            include_str!("cases/pnpm/dropped-workspace.txt"),
        )
        .with_file(
            "/r/sdk/typescript/package.json",
            include_str!("cases/pnpm/dropped-package.txt"),
        )
        .answering(
            "pnpm install",
            Answer::Exits(
                0,
                include_str!("cases/pnpm/dropped-out.txt").to_owned(),
                include_str!("cases/pnpm/dropped.txt").to_owned(),
            ),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let lines = found(&run.out);
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(
        lines[0].starts_with("[pnpm] sdk/typescript/package.json:24: The `pnpm` field of `package.json` is no longer read by pnpm"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with("[pnpm] sdk/typescript/pnpm-workspace.yaml:2: The setting `minimumReleaseAg` is not one pnpm knows, and pnpm installed as if it were not there."),
        "{}",
        lines[1]
    );
    assert_eq!(fake.lines("pnpm exec").len(), 3);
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

/// The portal's install and the member's are each judged alone: a refusal of one is that
/// project's, and the other goes on.
///
/// Scenario: in git, a change of `site/sidebars.js` and of the member's `src/index.ts`; the
/// install in `/r/site` exits 1 with what pnpm 12.26.0 printed for a lock that does not match the
/// manifest, and the member's install passes.
///
/// Expected behavior:
/// - `verify --fast` finds the lock at `site/pnpm-lock.yaml`, and none at the member's;
/// - the portal's build does not run, and each of the member's three tools does.
#[test]
fn the_portal_s_install_and_the_member_s_are_each_judged_alone() {
    let stale = Answer::Exits(
        1,
        String::new(),
        include_str!("cases/pnpm/stale.txt").to_owned(),
    );
    let fake = tree(
        "M\0site/sidebars.js\0M\0sdk/typescript/src/index.ts\0",
        Member::Held,
    )
    .answering_within("/r/site", "pnpm install", stale);

    let run = run("verify --fast", &fake);

    let locks: Vec<&String> = (run.out.iter())
        .filter(|line| line.starts_with("[pnpm]"))
        .collect();
    assert_eq!(
        locks,
        [
            "[pnpm] site/pnpm-lock.yaml:1: The lockfile does not match `package.json`. — fix: Run `pnpm install` in `site/` and commit `pnpm-lock.yaml` with `package.json`."
        ]
    );
    assert!(!fake.ran("pnpm run build"));
    assert_eq!(fake.lines("pnpm exec").len(), 3);
}

/// A tool that the member's install did not bring is a failed tool that names its package.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `pnpm exec prettier` exits 1,
/// printing on standard error what pnpm 12.26.0 printed for a command no package of the member
/// brings: `Error: ERR_PNPM_RECURSIVE_EXEC_FIRST_FAIL`, then `Command "…" not found`.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `prettier` failed, found in no package of the
///   member, and its fix names `prettier` in the member's `devDependencies`.
#[test]
fn a_tool_the_install_did_not_bring_is_a_failed_tool_naming_its_package() {
    let missing = include_str!("cases/pnpm/exec-missing.txt").replace("no-such-tool", "prettier");
    let fake = member().answering("exec prettier", Answer::Exits(1, String::new(), missing));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `prettier` failed: `pnpm exec prettier` found no `prettier` in `sdk/typescript`, which the install did not bring. — fix: Name `prettier` in the `devDependencies` of `sdk/typescript/package.json`, run `pnpm install` there, and keep the lock in the change."
        ]
    );
}

/// With no pnpm, the member's checks stop at the install, as a failed tool that names the pins
/// and `cargo xtask doctor`.
///
/// Scenario: in git, a change of the member's `src/index.ts`; `pnpm` is not on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2, and its one tool line says that `pnpm` failed, its fix naming
///   `cargo xtask doctor`;
/// - no tool of the member runs.
#[test]
fn with_no_pnpm_the_member_s_checks_are_a_failed_tool_naming_doctor() {
    let fake = member().answering("pnpm install", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(
        lines[0].starts_with("tool `pnpm` failed:")
            && lines[0].contains("`cargo xtask doctor` shows the versions"),
        "{}",
        lines[0]
    );
    assert_eq!(fake.lines("pnpm exec"), Vec::<String>::new());
}

/// The portal's install reads the settings that pnpm did not read as the member's does, and its
/// build still runs.
///
/// Scenario: in git, a change of `site/sidebars.js` alone, in a tree with no member; the portal's
/// `pnpm-workspace.yaml` names `minimumReleaseAg` at line 2 and its `package.json` holds a `pnpm`
/// field at line 24; its install exits 0, printing the two warnings that pnpm 12.26.0 printed for
/// them.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with a `pnpm` finding at `site/package.json:24` and one at
///   `site/pnpm-workspace.yaml:2`;
/// - the portal's build runs.
#[test]
fn the_portal_s_install_finds_the_settings_pnpm_does_not_read() {
    let fake = tree("M\0site/sidebars.js\0", Member::Absent)
        .with_file(
            "/r/site/pnpm-workspace.yaml",
            include_str!("cases/pnpm/dropped-workspace.txt"),
        )
        .with_file(
            "/r/site/package.json",
            include_str!("cases/pnpm/dropped-package.txt"),
        )
        .answering(
            "pnpm install",
            Answer::Exits(
                0,
                include_str!("cases/pnpm/dropped-out.txt").to_owned(),
                include_str!("cases/pnpm/dropped.txt").to_owned(),
            ),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let places: Vec<&str> = (run.out.iter())
        .filter(|line| line.starts_with("[pnpm]"))
        .filter_map(|line| line.split(": ").next())
        .collect();
    assert_eq!(
        places,
        [
            "[pnpm] site/package.json:24",
            "[pnpm] site/pnpm-workspace.yaml:2"
        ]
    );
    assert!(fake.ran("pnpm run build"));
}
