// SPDX-License-Identifier: Apache-2.0
//! A test or a lint switched off through configuration: a key of a crate's
//! manifest, refused by the stage whose tests it leaves out; and a
//! configuration of the lints or of the format below the root, refused by
//! its stage, which reads the root's alone. Each finding's text is what the
//! real run printed for the same file in a scratch repository, the root
//! written `/r`.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::finding::Exit;
use xtask::stages::nextest::switched;

use crate::fake::{Fake, MANIFEST, manifest, run};

/// The tool's manifest with `keys` added, changed against `main`.
fn manifest_changed(keys: &str) -> Fake {
    Fake::clean()
        .with_file(MANIFEST, &format!("{}{keys}", manifest("0.13.6")))
        .in_git("M\0tools/xtask/Cargo.toml\0", "")
}

/// The line of a manifest key's finding, as the stage `lint` prints it.
fn refused(id: &str, line: u32, key: &str, table: &str, does: &str) -> String {
    format!(
        "[{id}] tools/xtask/Cargo.toml:{line}: The manifest sets `{key} = false` in `{table}`, which {does}, in `verify` as everywhere. — fix: Remove the key so that the tests run; a crate whose tests must run another way is listed with the key in `ADMITTED` of `tools/xtask/src/stages/nextest/switched.rs`, which its owner reviews."
    )
}

/// A manifest that switches tests off is refused by the stage whose tests it leaves out.
///
/// Scenario: in git, a change to the tool's manifest adds `autotests = false`
/// under `[package.metadata.pins]`, where cargo does not read it,
/// `test = false` and `doctest = false` under `[lib]`, and `harness = false`
/// under a `[[test]]`.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives three findings, in order: `[nextest]` at
///   `tools/xtask/Cargo.toml:21`, for `test`; `[doctest]` at line 22, for
///   `doctest`; and `[nextest]` at line 26, for `harness`; each says what the
///   key leaves out, with the fix to remove it or to list it in `ADMITTED`, and
///   none is for `autotests`.
#[test]
fn a_manifest_that_switches_tests_off_is_refused_by_the_stage_whose_tests_it_leaves_out() {
    let fake = manifest_changed(
        "autotests = false\n\n[lib]\ntest = false\ndoctest = false\n\n[[test]]\nname = \"verify\"\nharness = false\n",
    );

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    // `autotests` here falls in `[package.metadata.pins]`, where cargo does
    // not read it, and is no finding.
    assert_eq!(
        run.out,
        [
            refused(
                "nextest",
                21,
                "test",
                "[lib]",
                "leaves the target's tests out of every run"
            ),
            refused(
                "doctest",
                22,
                "doctest",
                "[lib]",
                "leaves the examples in the target's documentation untested"
            ),
            refused(
                "nextest",
                26,
                "harness",
                "[[test]]",
                "runs the target without the test harness, so that its tests are not run as tests"
            ),
        ]
    );
}

/// `autotests` switched off in the package is refused, and a key set true is not.
///
/// Scenario: in git, two changes to the tool's manifest: one sets
/// `autotests = false` under `[package]`, and the other sets `test = true` and
/// `doctest = true` under `[lib]`.
///
/// Expected behavior:
/// - with `autotests` off, it prints one finding, `[nextest]` at
///   `tools/xtask/Cargo.toml:2`, which says that the key leaves the files under
///   `tests/` out of the crate's tests;
/// - with the keys set true, `verify --tests` exits 0 and prints no finding.
#[test]
fn autotests_switched_off_in_the_package_is_refused_and_a_key_set_true_is_not() {
    let switched_off = Fake::clean()
        .with_file(
            MANIFEST,
            &manifest("0.13.6").replace("[package]\n", "[package]\nautotests = false\n"),
        )
        .in_git("M\0tools/xtask/Cargo.toml\0", "");
    let switched_on = manifest_changed("\n[lib]\ntest = true\ndoctest = true\n");

    let off = run("verify --tests", &switched_off);
    let on = run("verify --tests", &switched_on);

    assert_eq!(
        off.out,
        [refused(
            "nextest",
            2,
            "autotests",
            "[package]",
            "leaves the files under `tests/` out of the crate's tests"
        )]
    );
    assert_eq!((on.exit, on.out), (Exit::Clean, Vec::<String>::new()));
}

/// A key that the held list admits is not refused, and another key is.
///
/// Scenario: in git, a change to the tool's manifest sets `test = false` under
/// `[lib]` and `harness = false` under a `[[test]]`; the keys `test` and
/// `harness` of `nextest` are judged against a held list that admits `test` in
/// `tools/xtask/Cargo.toml`.
///
/// Expected behavior:
/// - the one finding is `[nextest]` at `tools/xtask/Cargo.toml:24`, for
///   `harness`.
#[test]
fn a_key_that_the_held_list_admits_is_not_refused_and_another_key_is() {
    let fake =
        manifest_changed("\n[lib]\ntest = false\n\n[[test]]\nname = \"verify\"\nharness = false\n");
    let mut context = Context::load(&fake).expect("the fake answers `cargo metadata`");
    context.change = changed::read(&fake, &context.root, &Base::Default)
        .expect("the fake answers the changed set");

    let found = switched::refused(
        &context,
        &fake,
        xtask::finding::lints::Staged::Nextest,
        &["test", "harness"],
        &[("tools/xtask/Cargo.toml", "test")],
    );

    assert_eq!(
        found
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<String>>(),
        [refused(
            "nextest",
            24,
            "harness",
            "[[test]]",
            "runs the target without the test harness, so that its tests are not run as tests"
        )]
    );
}

/// The line of a configuration's finding below the root.
fn nested(lint: &str, path: &str, name: &str) -> String {
    format!(
        "[{lint}] {path}:1: The file `{name}` replaces the root's configuration for every crate below it, so a run by hand there judges by other rules than `verify`. — fix: Remove it, and change the root's `{name}`, which its owner reviews."
    )
}

/// A configuration of the lints or of the format below the root is refused, wherever it lies.
///
/// Scenario: in git, a change adds `clippy.toml` in `crates/wire`,
/// `.clippy.toml` in `crates`, `rustfmt.toml` in `docs` and `.rustfmt.toml`
/// in `tools/xtask/src`.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it gives four findings, in order: `[clippy]` at `crates/.clippy.toml:1`
///   and at `crates/wire/clippy.toml:1`, and `[rustfmt]` at
///   `docs/rustfmt.toml:1` and at `tools/xtask/src/.rustfmt.toml:1`, each
///   saying that the file replaces the root's configuration for every crate
///   below it;
/// - clippy ran over the whole workspace, and rustfmt over every crate.
#[test]
fn a_configuration_of_the_lints_or_the_format_below_the_root_is_refused_wherever_it_lies() {
    let fake = Fake::clean().in_git(
        "A\0crates/wire/clippy.toml\0A\0crates/.clippy.toml\0A\0docs/rustfmt.toml\0A\0tools/xtask/src/.rustfmt.toml\0",
        "",
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            nested("clippy", "crates/.clippy.toml", ".clippy.toml"),
            nested("clippy", "crates/wire/clippy.toml", "clippy.toml"),
            nested("rustfmt", "docs/rustfmt.toml", "rustfmt.toml"),
            nested("rustfmt", "tools/xtask/src/.rustfmt.toml", ".rustfmt.toml"),
        ]
    );
    assert!(fake.ran("cargo clippy --workspace") && fake.ran("cargo fmt --all"));
}

/// The root's configuration is not refused.
///
/// Scenario: in git, a change modifies the root's `clippy.toml` and adds a
/// `rustfmt.toml` at the root.
///
/// Expected behavior:
/// - `verify --fast` exits 0 and prints no finding.
#[test]
fn the_root_s_configuration_is_not_refused() {
    let fake = Fake::clean().in_git("M\0clippy.toml\0A\0rustfmt.toml\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!((run.exit, run.out), (Exit::Clean, Vec::<String>::new()));
}

/// Outside git, every file that git would track is read for a configuration below the root.
///
/// Scenario: outside a git repository, git lists as the files it would track
/// the root's `clippy.toml`, `crates/wire/rustfmt.toml` and `README.md`.
///
/// Expected behavior:
/// - it prints one finding alone, `[rustfmt]` at
///   `crates/wire/rustfmt.toml:1`.
#[test]
fn outside_git_every_file_git_would_track_is_read_for_a_configuration_below_the_root() {
    let fake = Fake::clean().answering(
        "git ls-files -z --cached --others --exclude-standard",
        crate::fake::exits(0, "clippy.toml\0crates/wire/rustfmt.toml\0README.md\0"),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(
        run.out,
        [nested(
            "rustfmt",
            "crates/wire/rustfmt.toml",
            "rustfmt.toml"
        )]
    );
}

/// clippy and rustfmt read the root's configuration alone.
///
/// Scenario: two trees outside git, one with no `rustfmt.toml` at the root and
/// one with one.
///
/// Expected behavior:
/// - without it, clippy found `CLIPPY_CONF_DIR` set to the root, `/r`;
/// - without it, rustfmt ran once, given the configuration that the tool
///   writes in its build folder;
/// - with it, rustfmt ran once, given the root's `rustfmt.toml`.
#[test]
fn clippy_and_rustfmt_read_the_root_s_configuration_alone() {
    let without = Fake::clean();
    let with_root = Fake::clean().with_file("/r/rustfmt.toml", "max_width = 100\n");

    run("verify --fast", &without);
    run("verify --fast", &with_root);

    assert_eq!(
        without.found("cargo clippy", "CLIPPY_CONF_DIR"),
        [Some("/r".to_owned())]
    );
    assert_eq!(
        without.lines("cargo fmt"),
        ["cargo fmt --all --check -- --color never --config-path /r/target/xtask/rustfmt.toml"]
    );
    assert_eq!(
        with_root.lines("cargo fmt"),
        ["cargo fmt --all --check -- --color never --config-path /r/rustfmt.toml"]
    );
}
