// SPDX-License-Identifier: Apache-2.0
//! The member's install, which the stage `typescript` runs first, as the portal's stage runs its
//! own: from the lock alone, with no script and no `.pnpmfile.mjs`, without the variables that
//! would preload a module into each run of Node, and its refusals read for every pnpm project
//! alike. Each output here is what pnpm 12.26.0 printed for a scratch member installed from the
//! same lock, offline, with the network refused (`cases/pnpm/`).

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::programs;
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

/// pnpm's refusal, printed on standard error, as an install's answer.
fn refused(printed: &str) -> Answer {
    Answer::Exits(1, String::new(), printed.to_owned())
}

/// The member's install, as the stage runs it.
const INSTALL: &str =
    "pnpm install --frozen-lockfile --prefer-offline --ignore-scripts --ignore-pnpmfile";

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
    assert_eq!(programs(&stale, "node_modules/.bin/"), Vec::<String>::new());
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
    assert_eq!(programs(&fake, "node_modules/.bin/").len(), 3);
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
    assert_eq!(programs(&fake, "node_modules/.bin/").len(), 3);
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
    assert_eq!(programs(&fake, "node_modules/.bin/"), Vec::<String>::new());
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

/// A project with no lock is a finding at the lock, and no tool runs.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install exits 1, printing on
/// standard error what pnpm 12.26.0 printed for a member whose `pnpm-lock.yaml` was removed:
/// `ERR_PNPM_NO_LOCKFILE`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with the one finding ``[pnpm] sdk/typescript/pnpm-lock.yaml:1: The
///   project has no lockfile, from which alone its install runs.``, whose fix writes the lock;
/// - no tool of the member runs, and no tool failed.
#[test]
fn a_project_with_no_lock_is_a_finding_at_the_lock() {
    let fake = member().answering(
        "pnpm install",
        refused(include_str!("cases/pnpm/nolock.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        found(&run.out),
        [
            "[pnpm] sdk/typescript/pnpm-lock.yaml:1: The project has no lockfile, from which alone its install runs. — fix: Run `pnpm install` in `sdk/typescript/` and commit the `pnpm-lock.yaml` it writes with `package.json`."
        ]
    );
    assert_eq!(programs(&fake, "node_modules/.bin/"), Vec::<String>::new());
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// Any other refusal of pnpm is its failure, which quotes pnpm's code and its first cause, and
/// whose fix runs the install where pnpm prints its whole message.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install exits 1, printing on
/// standard error what pnpm 12.26.0 printed with an empty store and the network refused:
/// `ERR_PNPM_TARBALL_FETCH_TARBALL`, then six causes, the first naming the package it failed to
/// fetch and the last only the lookup of an address.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one tool line: `pnpm` failed, quoting the code and the first
///   cause, `Failed to fetch https://registry.npmjs.org/skin-tone/-/skin-tone-2.0.0.tgz: …`;
/// - its fix is to run the stage's install in `sdk/typescript/` to read pnpm's whole message, and
///   says nothing of installing Node and pnpm;
/// - no tool of the member runs.
#[test]
fn any_other_refusal_of_pnpm_says_its_first_cause_and_how_to_read_it_whole() {
    let fake = member().answering(
        "pnpm install",
        refused(include_str!("cases/pnpm/nonet.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(
        lines[0].starts_with(
            "tool `pnpm` failed: `pnpm install` ended with code 1. It printed: ERR_PNPM_TARBALL_FETCH_TARBALL Failed to fetch https://registry.npmjs.org/skin-tone/-/skin-tone-2.0.0.tgz: error sending request"
        ) && lines[0].ends_with(&format!(
            " — fix: Run `{INSTALL}` in `sdk/typescript/` to read pnpm's whole message, and correct what it names."
        )),
        "{}",
        lines[0]
    );
    assert!(
        !lines[0].contains("Install the Node and pnpm"),
        "{}",
        lines[0]
    );
    assert_eq!(programs(&fake, "node_modules/.bin/"), Vec::<String>::new());
}

/// pnpm, and each tool, starts without the variables that would preload a module into each run
/// of Node, and with colour turned off.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the caller's environment sets
/// `NODE_OPTIONS` to a module to preload and `NODE_TEST_CONTEXT` to `child`; every tool passes.
///
/// Expected behavior:
/// - the install runs, by pnpm, and each of the three tools, one run each;
/// - none finds `NODE_OPTIONS` or `NODE_TEST_CONTEXT` set;
/// - each finds `NO_COLOR` set to `1`.
#[test]
fn pnpm_and_each_tool_start_without_node_s_options_and_with_no_colour() {
    let fake = member()
        .with_var("NODE_OPTIONS", "--require=/r/exits.js")
        .with_var("NODE_TEST_CONTEXT", "child")
        .answering(
            "oxlint --config",
            exits(0, include_str!("cases/oxlint/clean.txt")),
        );

    run("verify --fast", &fake);

    let runs = [
        "pnpm install",
        "tsc --project",
        "oxlint --config",
        "prettier --config",
    ];
    let found = |name: &str| runs.map(|key| fake.found(key, name));
    assert_eq!(found("NODE_OPTIONS"), [(); 4].map(|()| vec![None]));
    assert_eq!(found("NODE_TEST_CONTEXT"), [(); 4].map(|()| vec![None]));
    assert_eq!(
        found("NO_COLOR"),
        [(); 4].map(|()| vec![Some("1".to_owned())])
    );
}

/// Outside git, the licence stage leaves out the packages that the member's install wrote, as it
/// leaves out the portal's.
///
/// Scenario: outside git, where git lists no file, the tree holds the member's `package.json`, its
/// `src/index.ts`, and a link that its install wrote, `node_modules/.bin/tsc`, with no licence.
///
/// Expected behavior:
/// - `reuse` is given the member's `package.json` and `src/index.ts` to read, and nothing under
///   its `node_modules/`.
#[test]
fn outside_git_the_licence_check_leaves_out_what_the_member_s_install_wrote() {
    let fake = Fake::clean()
        .answering("git ls-files", exits(128, ""))
        .with_file("/r/sdk/typescript/package.json", "{}\n")
        .with_file("/r/sdk/typescript/src/index.ts", "")
        .with_file("/r/sdk/typescript/node_modules/.bin/tsc", "");

    run("verify --fast", &fake);

    let given: Vec<String> = (fake.copied().into_iter().flat_map(|(_, files)| files))
        .filter(|file| file.starts_with("sdk/typescript/"))
        .collect();
    assert_eq!(
        given,
        ["sdk/typescript/package.json", "sdk/typescript/src/index.ts"]
    );
}
