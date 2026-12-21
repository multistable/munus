// SPDX-License-Identifier: Apache-2.0
//! The member's install, which the stage `typescript` runs first, as the portal's stage runs its
//! own: from the lock alone, with no script, and its refusals read for every pnpm project alike.
//! Each output here is what pnpm 12.26.0 printed for a scratch member installed from the same
//! lock, offline, with the network refused (`cases/pnpm/`).

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, run, tool_lines};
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
