// SPDX-License-Identifier: Apache-2.0
//! The stages that hold the workspace's dependencies: `deny`, a licence, a
//! source and a supplier (`MAP-006`) that the policy does not allow; `shear`,
//! a declared dependency that nothing uses, tests' too; `package`, a published
//! crate whose package does not hold the licence and a tool that may be
//! published; and `features`, a dependency of tests that turns on a feature of
//! a crate the product ships, let in after `shear` as it goes when it is
//! switched on. Each case under `cases/deny/`, `cases/shear/`,
//! `cases/package/` and `cases/features/` was recorded on a
//! scratch git repository, a copy of the tree with one planted fault or its
//! control, run through `cargo xtask verify --fast`; it is read and replayed
//! as the known findings' cases are. `doctor` names each tool whose pin moves.

mod licences;
mod lockfile;
mod policy;
mod stopped;

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::finding::Exit;
use xtask::stage::{Decision, Stage};
use xtask::stages::dependencies::deny::Deny;

use crate::fake::{Fake, MANIFEST, exits, heads, manifest, metadata};
use crate::known::{NONE, recorded, replayed};

/// A dependency under a licence that the policy does not allow is rejected at its line.
///
/// Scenario: a recorded change makes the program `munus` depend on
/// `lazy_format`, whose licence, `MPL-2.0`, `deny.toml` does not allow; it is
/// judged with `verify --fast`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its one finding is `[rejected]` at `crates/hosts/munus/Cargo.toml:20`,
///   the dependency's line.
#[test]
fn a_dependency_under_a_licence_the_policy_does_not_allow_is_rejected_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-licence.txt")),
        ["[rejected] crates/hosts/munus/Cargo.toml:20"]
    );
}

/// A dependency from a git source is refused at its line.
///
/// Scenario: a recorded change makes the program `munus` depend on `gitdep`
/// from a git source, with no version; it is judged with `verify --fast`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two findings, in order: `[package]` at
///   `crates/hosts/munus/Cargo.toml:1`, since a dependency with no version
///   cannot be packaged, and `[source-not-allowed]` at line 20, the
///   dependency's line.
#[test]
fn a_dependency_from_a_git_source_is_refused_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-source.txt")),
        [
            "[package] crates/hosts/munus/Cargo.toml:1",
            "[source-not-allowed] crates/hosts/munus/Cargo.toml:20"
        ]
    );
}

/// A second crate that depends on a supplier is `MAP-006`, and its wrapper is not.
///
/// Scenario: two recorded changes in which `deny.toml` names `rusqlite` a
/// supplier, wrapped by `cli`, which depends on it: in the case, the program
/// `munus` depends on `rusqlite` directly too, and in the control it does not.
///
/// Expected behavior:
/// - the case's replay prints what the real run printed, and exits 1, with one
///   finding, `MAP-006` at `crates/hosts/munus/Cargo.toml:20`;
/// - the control's replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_second_crate_that_depends_on_a_supplier_is_map_006_and_its_wrapper_is_not() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier.txt")),
        ["[MAP-006] crates/hosts/munus/Cargo.toml:20"]
    );
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier-control.txt")),
        NONE
    );
}

/// SQLite's binding enters through the embedded store alone, and a second crate that depends on
/// it is `MAP-006`.
///
/// Scenario: two recorded changes that each write the two lines of `deny.toml` that name
/// `rusqlite` a supplier wrapped by `munus-store-embedded`, and its C binding one wrapped by
/// `rusqlite`, into a tree that lists no supplier: in the control, the tree as it is, where the
/// embedded store alone depends on `rusqlite`; in the case, a tree whose storage suite depends on
/// it too.
///
/// Expected behavior:
/// - the case's replay prints what the real run printed, and exits 1, with one finding,
///   `MAP-006` at `crates/contexts/plane/ports/store-suite/Cargo.toml:25`;
/// - the control's replay prints nothing, as the real run did, and exits 0.
#[test]
fn sqlite_s_binding_enters_through_the_embedded_store_alone_and_a_second_crate_is_map_006() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier-store.txt")),
        ["[MAP-006] crates/contexts/plane/ports/store-suite/Cargo.toml:25"]
    );
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier-store-control.txt")),
        NONE
    );
}

/// The policy runs for a manifest, the lockfile or itself, and for nothing else.
///
/// Scenario: in git, a change of one path, which is what varies: `deny.toml`,
/// `Cargo.lock`, the manifest of `wire`, or a source file of `wire`; the
/// stage `deny` decides whether it runs.
///
/// Expected behavior:
/// - `deny` runs for `deny.toml`, `Cargo.lock` and `crates/wire/Cargo.toml`;
/// - for `crates/wire/src/lib.rs` it does not run, saying that the change
///   touches no manifest, not `Cargo.lock` and not `deny.toml`.
#[test]
fn the_policy_runs_for_a_manifest_the_lockfile_or_itself_and_for_nothing_else() {
    let decide = |tracked: &str| {
        let fake = Fake::clean().in_git(tracked, "");
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change =
            changed::read(&fake, &context.root, &Base::Default).expect("the fake answers git");
        Deny.decide(&context)
    };

    for path in [
        "M\0deny.toml\0",
        "M\0Cargo.lock\0",
        "M\0crates/wire/Cargo.toml\0",
    ] {
        assert_eq!(decide(path), Decision::Run, "{path}");
    }
    assert_eq!(
        decide("M\0crates/wire/src/lib.rs\0"),
        Decision::Skip(
            "The change touches no manifest, not `Cargo.lock` and not `deny.toml`.".to_owned()
        )
    );
}

/// A dependency that only tests declare, and that nothing uses, is found.
///
/// Scenario: two recorded changes to `cli`: in the case, its tests declare
/// `foldhash` and nothing uses it; in the control, a test of `cli` uses it.
///
/// Expected behavior:
/// - the case's replay prints what the real run printed, and exits 1, with one
///   finding, `[shear/unused_dependency]` at `crates/cli/cli/Cargo.toml:28`;
/// - the control's replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_dependency_that_only_tests_declare_and_nothing_uses_is_found() {
    assert_eq!(
        replayed(include_str!("cases/shear/shear-unused.txt")),
        ["[shear/unused_dependency] crates/cli/cli/Cargo.toml:28"]
    );
    assert_eq!(
        replayed(include_str!("cases/shear/shear-control.txt")),
        NONE
    );
}

/// A dependency of the product that nothing uses is found at its line.
///
/// Scenario: a recorded change makes `cli` declare `foldhash` as a dependency
/// of the product, and nothing uses it.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its one finding is `[shear/unused_dependency]` at
///   `crates/cli/cli/Cargo.toml:26`.
#[test]
fn a_dependency_of_the_product_that_nothing_uses_is_found_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/shear/shear-normal.txt")),
        ["[shear/unused_dependency] crates/cli/cli/Cargo.toml:26"]
    );
}

/// A published crate whose package holds neither licence file is refused, once for each.
///
/// Scenario: a recorded change leaves `LICENSE` and `NOTICE` out of the package
/// of the published crate `munus-wire`; beside it, the recorded control of a
/// dependency that a test uses, whose packages hold both.
///
/// Expected behavior:
/// - the case's replay prints what the real run printed, and exits 1, with two
///   `[package]` findings at `crates/wire/Cargo.toml:1`, one for each file;
/// - the control prints no finding;
/// - in the control, the packages were listed four times.
#[test]
fn a_published_crate_whose_package_holds_neither_licence_file_is_refused_for_each() {
    assert_eq!(
        replayed(include_str!("cases/package/package-licence-left-out.txt")),
        [
            "[package] crates/wire/Cargo.toml:1",
            "[package] crates/wire/Cargo.toml:1"
        ]
    );
    let (fake, args, _) = recorded(include_str!("cases/shear/shear-control.txt"));
    let run = crate::fake::run(&args, &fake);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(fake.lines("--list").len(), 4);
}

/// A tool whose manifest drops `publish = false` is refused, in the rule's words.
///
/// Scenario: a recorded change drops `publish = false` from the manifest of
/// `xtask`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   finding, `[package]` at `tools/xtask/Cargo.toml:1`;
/// - the finding says that a member outside `crates/` states
///   `publish = false`.
#[test]
fn a_tool_whose_manifest_drops_publish_false_is_refused_in_the_rule_s_words() {
    let run = replayed(include_str!("cases/package/package-tool-published.txt"));

    assert_eq!(run, ["[package] tools/xtask/Cargo.toml:1"]);
    let (fake, args, _) = recorded(include_str!("cases/package/package-tool-published.txt"));
    let out = crate::fake::run(&args, &fake).out;
    assert!(out[0].contains("a member outside `crates/` states `publish = false`"));
}

/// A dependency of tests that turns on a feature of a shipped crate is found, with who asks.
///
/// Scenario: on a scratch repository of the tree with no row of `features`
/// in its list, `cli` gains for its tests `jsonschema-value` with the feature
/// that turns on `arbitrary_precision` of `serde_json`, recorded from a real
/// run of `verify --fast`.
///
/// Expected behavior:
/// - the run exits 1;
/// - the run prints what the real run printed: the tree's own finding at the
///   line of `jsonschema`, and the sixth at the line of `jsonschema-value`;
/// - the sixth names `jsonschema-value`, the feature, the package and `cli`;
/// - its fix names `jsonschema-value` as the dependency that brings it.
#[test]
fn a_dependency_of_tests_that_turns_on_a_feature_of_a_shipped_crate_is_found_with_who_asks() {
    let case = include_str!("cases/features/features-test-only.txt");

    assert_eq!(
        replayed(case),
        [
            "[features] crates/cli/cli/Cargo.toml:27",
            "[features] crates/cli/cli/Cargo.toml:28"
        ]
    );
    let (_, _, printed) = recorded(case);
    assert!(printed[1].contains(
        "`jsonschema-value` turns on the feature `arbitrary_precision` of `serde_json` 1.0.154 in the build of the tests of `munus-cli`"
    ));
    assert!(
        printed[1].contains(
            "— fix: Drop `jsonschema-value`, the dependency of the tests that brings it,"
        )
    );
}

/// The same dependency without the feature adds no finding.
///
/// Scenario: the same scratch repository, where `cli` gains
/// `jsonschema-value` for its tests with no feature.
///
/// Expected behavior:
/// - the run exits 1;
/// - the run prints what the real run printed: the tree's own finding alone,
///   at the line of `jsonschema`;
/// - the case names no `arbitrary_precision`.
#[test]
fn the_same_dependency_without_the_feature_adds_no_finding() {
    assert_eq!(
        replayed(include_str!("cases/features/features-control.txt")),
        ["[features] crates/cli/cli/Cargo.toml:27"]
    );
    assert!(!include_str!("cases/features/features-control.txt").contains("`arbitrary_precision`"));
}

/// The table of `features` in the tree's own list of known findings, its row of `jsonschema` at
/// the version that `case` pins, so that a bump of `jsonschema` in the tree moves no recorded case.
fn features_table(case: &str) -> String {
    let list = include_str!("../../../../known.toml");
    let table = list.split("\n[features]\n").nth(1).unwrap_or_default();
    let rows: Vec<&str> = table
        .lines()
        .take_while(|line| !line.starts_with('['))
        .collect();
    let table = format!("[features]\n{}\n", rows.join("\n"));
    match (pinned(&table, "\\\""), pinned(case, "\"")) {
        (Some(tree), Some(recorded)) => {
            table.replace(&format!("={tree}\\\""), &format!("={recorded}\\\""))
        }
        _ => table,
    }
}

/// The version that `text` first pins `jsonschema` at, exactly, where `quote` closes a string: `"`
/// in a manifest, `\"` in a key of `known.toml`.
fn pinned<'a>(text: &'a str, quote: &str) -> Option<&'a str> {
    let after = text
        .split_once(&format!("jsonschema = {{ version = {quote}="))?
        .1;
    after.split_once(quote).map(|(version, _)| version)
}

/// The features one dependency turns on in one package are one finding, which the tree's row admits.
///
/// Scenario: the control above, where `referencing`, through `jsonschema`,
/// turns on five features of `hashbrown`; it is replayed once more with the
/// tree's own table of `features` as the list, its row at the version of
/// `jsonschema` the case records, and so is the case of the sixth.
///
/// Expected behavior:
/// - the real run printed one finding naming the five features in sorted
///   order;
/// - with the tree's row, the control prints nothing;
/// - with the tree's row, the case of the sixth prints the sixth alone, at
///   the line of `jsonschema-value`.
#[test]
fn the_features_one_dependency_turns_on_in_one_package_are_one_finding_that_the_tree_s_row_admits()
{
    let case = include_str!("cases/features/features-control.txt");
    let (_, _, printed) = recorded(case);
    assert!(printed[0].contains(
        "`referencing`, which the tests reach through `jsonschema`, turns on the features `allocator-api2`, `default-hasher`, `equivalent`, `inline-more` and `raw-entry` of `hashbrown` 0.17.1"
    ));
    let (fake, args, _) = recorded(case);
    let fake = fake.with_file("/r/known.toml", &features_table(case));

    let admitted = crate::fake::run(&args, &fake);

    assert_eq!(admitted.out, Vec::<String>::new());
    let sixth_case = include_str!("cases/features/features-test-only.txt");
    let (fake, args, _) = recorded(sixth_case);
    let fake = fake.with_file("/r/known.toml", &features_table(sixth_case));

    let sixth = crate::fake::run(&args, &fake);

    assert_eq!(
        heads(&sixth.out),
        ["[features] crates/cli/cli/Cargo.toml:28"]
    );
}

/// `doctor` names each tool of the dependencies whose pin moves.
///
/// Scenario: three tools, `cargo-deny`, `cargo-shear` and `jscpd`, each
/// reporting its version; for each, its pin in the tool's manifest moves one
/// version below it, as `cargo metadata` reports it too. What varies is the
/// tool, its pin's line and the two versions.
///
/// Expected behavior:
/// - for each tool, `doctor` exits 1;
/// - for each tool, its one finding is `PIN-001` at the pin's line of
///   `tools/xtask/Cargo.toml`, 9, 10 or 11, which says both versions, with the
///   fix to install the pinned version with `cargo install --locked` or to set
///   the pin to the version in use in the change that moves the tool.
#[test]
fn doctor_names_each_dependency_tool_whose_pin_moves() {
    for (tool, line, reported) in [
        (
            "cargo-deny",
            9,
            "`cargo deny --version` reports 0.21.0, and the pin is 0.20.2.",
        ),
        (
            "cargo-shear",
            10,
            "`cargo shear --version` reports 1.14.0, and the pin is 1.13.5.",
        ),
        (
            "jscpd",
            11,
            "`jscpd --version` reports 5.4.3, and the pin is 5.4.2.",
        ),
    ] {
        let (pinned, moved) = match tool {
            "cargo-deny" => ("0.21.0", "0.20.2"),
            "cargo-shear" => ("1.14.0", "1.13.5"),
            _ => ("5.4.3", "5.4.2"),
        };
        let fake = Fake::clean()
            .answering(
                "cargo metadata",
                exits(
                    0,
                    &metadata("0.13.6").replace(
                        &format!("\"{tool}\":\"{pinned}\""),
                        &format!("\"{tool}\":\"{moved}\""),
                    ),
                ),
            )
            .with_file(
                MANIFEST,
                &manifest("0.13.6").replace(
                    &format!("{tool} = \"{pinned}\""),
                    &format!("{tool} = \"{moved}\""),
                ),
            );

        let run = crate::fake::run("doctor", &fake);

        assert_eq!(run.exit, Exit::Findings, "{tool}");
        assert_eq!(
            run.out,
            [format!(
                "[PIN-001] tools/xtask/Cargo.toml:{line}: {reported} — fix: Install it with `cargo install --locked {tool} --version {moved}`. Or set the pin to {pinned} in the change that moves the tool to it."
            )],
            "{tool}"
        );
    }
}

/// The fake's description of the workspace with one more member, `munus-wire`,
/// which may be published, beside `xtask`, which may not.
fn with_a_published_crate() -> String {
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        r#"{"packages":[{"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","publish":null,"description":"The wire.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":null,"dependencies":[],"targets":[{"name":"munus_wire","kind":["lib"]}]},"#,
    )
}

/// A dry run of publishing packages each published crate offline, and holds it to what a registry asks.
///
/// Scenario: in git, a change to a source file of `wire`; the workspace holds
/// `munus-wire`, which may be published and states no `readme`, beside
/// `xtask`, which may not; the package's listing holds `LICENSE` and `NOTICE`.
///
/// Expected behavior:
/// - `cargo package` ran twice, for `munus-wire` alone, offline and allowing
///   a dirty tree: once to build the package, and once with `--list`;
/// - its one finding is `[package]` at `crates/wire/Cargo.toml:1`, which says
///   that the crate states no `readme`.
#[test]
fn a_dry_run_of_publishing_packages_each_published_crate_offline_and_holds_what_a_registry_asks() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .answering("--list", exits(0, LISTED))
        .in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(
        fake.lines("cargo package"),
        [
            "cargo package -p munus-wire --offline --allow-dirty --locked",
            "cargo package -p munus-wire --list --offline --allow-dirty --locked"
        ]
    );
    assert_eq!(heads(&run.out), ["[package] crates/wire/Cargo.toml:1"]);
    assert!(run.out[0].contains("states no `readme`"));
}

/// A dry run that fails is Cargo's failure only where Cargo cannot give the lockfile's crates, by its own exit.
///
/// Scenario: in git, a change to a source file of `wire`; the workspace holds
/// `munus-wire`, which may be published and states everything a registry
/// shows. Twice, `cargo package` exits 101 with what Cargo prints when it
/// resolves offline and finds no crate of a name, its note of the offline
/// mode among it: once `cargo fetch --locked --offline` exits 101 too, as in
/// a run of the tree with Cargo's home empty; once it exits 0, as where a
/// published crate needs one that states `publish = false`.
///
/// Expected behavior:
/// - where the fetch fails, `verify --fast` exits 2 and prints no finding,
///   and its one failed tool is `cargo`, whose line, whole, names both
///   commands, what Cargo last printed and `cargo fetch --locked` as the fix;
/// - where the fetch passes, `verify --fast` exits 1 with the one finding
///   of `package` at the root manifest, whole, and no tool failed;
/// - each time Cargo was asked once, after the dry run, by
///   `cargo fetch --locked --offline` and nothing more.
#[test]
fn a_dry_run_that_fails_is_cargo_s_failure_only_where_cargo_cannot_give_the_lockfile_s_crates() {
    let unresolved = "error: no matching package named `serde_json` found\nlocation searched: crates.io index\nrequired by package `munus v0.1.0 (/r/crates/hosts/munus)`\nnote: offline mode (via `--offline`) can sometimes cause surprising resolution failures\nhelp: if this error is too confusing you may wish to retry without `--offline`\n";
    let stated = with_a_published_crate().replace(r#""readme":null"#, r#""readme":"README.md""#);
    let machine = |fetch: i32| {
        Fake::clean()
            .answering("cargo metadata", exits(0, &stated))
            .answering(
                "cargo package",
                crate::fake::Answer::Exits(101, String::new(), unresolved.to_owned()),
            )
            .answering(
                "cargo fetch",
                crate::fake::Answer::Exits(fetch, String::new(), unresolved.to_owned()),
            )
            .with_file(
                "/r/crates/wire/Cargo.toml",
                "[package]\nname = \"munus-wire\"\n\n[lints]\nworkspace = true\n",
            )
            .in_git("M\0crates/wire/src/lib.rs\0", "")
    };
    let (absent, own) = (machine(101), machine(0));

    let failed = crate::fake::run("verify --fast", &absent);
    let found = crate::fake::run("verify --fast", &own);

    assert_eq!(failed.exit, Exit::ToolFailed);
    assert_eq!(failed.out, Vec::<String>::new());
    assert_eq!(
        crate::fake::tool_lines(&failed.err),
        [
            "tool `cargo` failed: `cargo package` did not package, and `cargo fetch --locked --offline` fails too, so Cargo cannot give every crate that `Cargo.lock` names from this machine alone. It printed: error: no matching package named `serde_json` found. — fix: Run `cargo fetch --locked` with the network, then `cargo package -p munus-wire --offline --allow-dirty --locked` again."
        ]
    );
    assert_eq!(found.exit, Exit::Findings);
    assert_eq!(
        found.out,
        [
            "[package] Cargo.toml:1: `cargo package` refused `the workspace`: no matching package named `serde_json` found: location searched: crates.io index required by package `munus v0.1.0 (/r/crates/hosts/munus)` note: offline mode (via `--offline`) can sometimes cause surprising resolution failures help: if this error is too confusing you may wish to retry without `--offline`. — fix: Run `cargo package -p munus-wire --offline --allow-dirty --locked` to read Cargo's whole message, and correct what it names."
        ]
    );
    assert_eq!(crate::fake::tool_lines(&found.err), Vec::<&str>::new());
    for fake in [&absent, &own] {
        assert_eq!(
            fake.lines("cargo fetch"),
            ["cargo fetch --locked --offline"]
        );
    }
}

/// What `cargo package --list` prints for a crate whose package holds the
/// licence and the notice.
const LISTED: &str = "Cargo.toml\nCargo.toml.orig\nLICENSE\nNOTICE\nREADME.md\nsrc/lib.rs\n";

/// A published crate whose package holds no `NOTICE` is refused at its manifest.
///
/// Scenario: in git, a change to a source file of `wire`; `munus-wire` may be
/// published and states its `readme`, and its package's listing holds no
/// `NOTICE`.
///
/// Expected behavior:
/// - its one finding is `[package]` at `crates/wire/Cargo.toml:1`, which says
///   that the package holds no `NOTICE`.
#[test]
fn a_published_crate_whose_package_holds_no_notice_is_refused_at_its_manifest() {
    let fake = Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &with_a_published_crate().replace(r#""readme":null"#, r#""readme":"README.md""#),
            ),
        )
        .answering("--list", exits(0, &LISTED.replace("NOTICE\n", "")))
        .in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[package] crates/wire/Cargo.toml:1"]);
    assert!(run.out[0].contains("holds no `NOTICE`"));
}

/// A tool that does not state `publish = false` is refused, and not packaged.
///
/// Scenario: in git, a change to the manifest of `xtask`, which `cargo metadata`
/// describes with no `publish` setting.
///
/// Expected behavior:
/// - `cargo package` never ran;
/// - its one finding is `[package]` at `tools/xtask/Cargo.toml:1`, which says
///   that a member outside `crates/` states `publish = false`.
#[test]
fn a_tool_that_does_not_state_publish_false_is_refused_and_not_packaged() {
    let fake = Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace(
                    r#"{"packages":["#,
                    r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","publish":null,"dependencies":[],"targets":[{"name":"xtask","kind":["lib"]}]},"#,
                ),
            ),
        )
        .in_git("M\0tools/xtask/Cargo.toml\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(fake.lines("cargo package"), Vec::<String>::new());
    assert_eq!(heads(&run.out), ["[package] tools/xtask/Cargo.toml:1"]);
    assert!(run.out[0].contains("a member outside `crates/` states `publish = false`"));
}
