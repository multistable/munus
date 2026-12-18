// SPDX-License-Identifier: Apache-2.0
//! `verify` rewrites no file: the stages that run tests start their programs
//! without the variables that tell a test to rewrite what it compares with,
//! pin each empty in cargo's configuration, and `verify` says so when one was
//! set; where the tree's own cargo configuration sets one, they start no
//! program, and the entry is a finding. The fake machine is outside a git
//! repository here, so every stage that the command line asks for runs.
//!
//! `cases/rewrite/` holds the `.cargo/config.toml` of two real runs in which
//! an edited snapshot was written again through it, before: the tree's own
//! file with an entry under `[env]`, as a string and as a forced table.

use xtask::finding::Exit;

use crate::fake::{Fake, run};

/// The tree's own cargo configuration, which sets no variable.
const OWN: &str = include_str!("../../../../../.cargo/config.toml");
/// The configuration whose `[env]` sets `SNAPSHOTS`, as a string, at line 7.
const PLAIN: &str = include_str!("../cases/rewrite/plain.toml");
/// The same, as a table that forces the value, at line 7.
const FORCED: &str = include_str!("../cases/rewrite/forced.toml");
/// Where the fake machine keeps the tree's cargo configuration.
const CONFIGURATION: &str = "/r/.cargo/config.toml";

/// The finding for an entry of `SNAPSHOTS` at `line` of the file `path`.
fn entry(path: &str, line: u32) -> String {
    format!(
        "[rewrite] {path}:{line}: `{path}` sets `SNAPSHOTS` for every program that cargo starts, and a test that finds it writes again the files it compares with, so no test was started. — fix: Remove the entry. To write the files again, run the test's own command with `SNAPSHOTS` set."
    )
}

/// The findings of `[rewrite]` among `out`, in order: a configuration of
/// `.cargo/` beyond its one table `alias` is also a finding of the stage
/// `release`, which these cases do not judge.
fn rewrites(out: &[String]) -> Vec<String> {
    out.iter()
        .filter(|line| line.starts_with("[rewrite]"))
        .cloned()
        .collect()
}

/// The note that `verify` adds when `SNAPSHOTS` was set and tests ran.
const NOTE: &str = "note: the tests ran without `SNAPSHOTS`, set in the environment, so that `verify` rewrites no file. To rewrite the files that a test compares with, run the test's own command.";

/// The entry of cargo's configuration that pins the variable empty, which
/// outranks an `[env]` of a configuration file.
const PINNED: &str = "--config env.SNAPSHOTS=\"\"";

/// A machine whose environment tells a snapshot test to rewrite its files.
fn rewriting() -> Fake {
    Fake::clean().with_var("SNAPSHOTS", "overwrite")
}

/// The stages that run tests start their programs without the variable, and pin it empty.
///
/// Scenario: outside git, the tool is started with `SNAPSHOTS` set to
/// `overwrite`, which tells a snapshot test to write its files again.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - nextest found `SNAPSHOTS` unset;
/// - the doc tests found `SNAPSHOTS` unset;
/// - nextest and the doc tests each ran once, each given
///   `--config env.SNAPSHOTS=""`.
#[test]
fn the_stages_that_run_tests_start_their_programs_without_the_variable_and_pin_it_empty() {
    let fake = rewriting();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.found("nextest run", "SNAPSHOTS"), [None]);
    assert_eq!(fake.found("cargo test --doc", "SNAPSHOTS"), [None]);
    for stage in ["nextest run", "cargo test --doc"] {
        let lines = fake.lines(stage);
        assert!(
            lines.len() == 1 && lines.iter().all(|line| line.contains(PINNED)),
            "{lines:?}"
        );
    }
}

/// Every other program, and every other variable, pass as they are.
///
/// Scenario: outside git, the tool is started with `SNAPSHOTS` set to
/// `overwrite` and `HOME` set to `/home`.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - rustfmt, clippy, rustdoc and `reuse lint` each found `SNAPSHOTS` as it was
///   set, and none was given the entry that pins it empty;
/// - nextest and the doc tests each found `HOME` as it was set;
/// - clippy found `CARGO_BUILD_WARNINGS` set to `deny`.
#[test]
fn every_other_program_and_every_other_variable_pass_as_they_are() {
    let fake = rewriting().with_var("HOME", "/home");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    for stage in [
        "cargo fmt",
        "cargo clippy",
        "cargo doc",
        "reuse --root . lint",
    ] {
        assert_eq!(
            fake.found(stage, "SNAPSHOTS"),
            [Some("overwrite".to_owned())],
            "{stage}"
        );
        assert!(
            fake.lines(stage).iter().all(|line| !line.contains(PINNED)),
            "{stage}"
        );
    }
    for stage in ["nextest run", "cargo test --doc"] {
        assert_eq!(
            fake.found(stage, "HOME"),
            [Some("/home".to_owned())],
            "{stage}"
        );
    }
    assert_eq!(
        fake.found("cargo clippy", "CARGO_BUILD_WARNINGS"),
        [Some("deny".to_owned())]
    );
}

/// `verify` says in its last note that the tests ran without a variable that was set.
///
/// Scenario: outside git, the tool is started with `SNAPSHOTS` set to
/// `overwrite`, and runs the tests.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - its last line on standard error is the note that the tests ran without
///   `SNAPSHOTS`, set in the environment, so that `verify` rewrites no file;
/// - that note is printed once.
#[test]
fn verify_says_in_its_last_note_that_the_tests_ran_without_a_variable_that_was_set() {
    let fake = rewriting();

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err.last().map(String::as_str), Some(NOTE));
    assert_eq!(run.err.iter().filter(|line| *line == NOTE).count(), 1);
}

/// With no such variable set, `verify` adds no note.
///
/// Scenario: outside git, the tool is started with `HOME` set, and no variable
/// that tells a test to rewrite its files.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - no line on standard error says that the tests ran without a variable;
/// - its last line on standard error is the note that `verify` ran.
#[test]
fn with_no_such_variable_set_verify_adds_no_note() {
    let fake = Fake::clean().with_var("HOME", "/home");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(run.err.iter().all(|line| !line.contains("ran without")));
    assert!(
        run.err
            .last()
            .is_some_and(|line| line.starts_with("note: `verify` ran "))
    );
}

/// With the variable set and no test run, `verify` adds no note.
///
/// Scenario: the tool is started with `SNAPSHOTS` set, and runs no test, two
/// ways, which is what varies: `verify --fast` outside git, and `verify` in git
/// with a change to `README.md` alone.
///
/// Expected behavior:
/// - in each case `verify` exits 0;
/// - in each case neither nextest nor `cargo test` ran;
/// - in each case no line on standard error says that the tests ran without a
///   variable.
#[test]
fn with_the_variable_set_and_no_test_run_verify_adds_no_note() {
    let lints_alone = rewriting();
    let a_document_alone = rewriting().in_git("M\0README.md\0", "");

    for (line, fake) in [
        ("verify --fast", &lints_alone),
        ("verify", &a_document_alone),
    ] {
        let run = run(line, fake);

        assert_eq!(run.exit, Exit::Clean, "{line}");
        assert!(
            !fake.ran("nextest run") && !fake.ran("cargo test"),
            "{line}"
        );
        assert!(
            run.err.iter().all(|line| !line.contains("ran without")),
            "{line}"
        );
    }
}

/// An entry for the variable in the tree's cargo configuration is a finding, and no test starts.
///
/// Scenario: the tree's `.cargo/config.toml` sets `SNAPSHOTS` under `[env]` at
/// its seventh line, as in two real runs in which an edited snapshot was
/// written again through it: as a string, or as a table that forces the value.
/// The tool is started with `SNAPSHOTS` unset or set. What varies is the
/// entry's form and the environment.
///
/// Expected behavior:
/// - in each case `verify --tests` exits 1;
/// - in each case it prints one finding of `[rewrite]`, at
///   `.cargo/config.toml:7`, which says that the file sets `SNAPSHOTS` for every
///   program that cargo starts, so no test was started;
/// - in each case neither nextest nor `cargo test` ran;
/// - in each case the note of `doctest` says that it started no test, and that
///   `[rewrite]` says where;
/// - in each case no line on standard error says that the tests ran without a
///   variable.
#[test]
fn an_entry_for_the_variable_in_the_tree_s_cargo_configuration_is_a_finding_and_no_test_starts() {
    for (form, configuration) in [("a string", PLAIN), ("a forced table", FORCED)] {
        for fake in [Fake::clean(), rewriting()] {
            let fake = fake.with_file(CONFIGURATION, configuration);

            let run = run("verify --tests", &fake);

            assert_eq!(run.exit, Exit::Findings, "{form}");
            assert_eq!(
                rewrites(&run.out),
                [entry(".cargo/config.toml", 7)],
                "{form}"
            );
            assert!(
                !fake.ran("nextest run") && !fake.ran("cargo test"),
                "{form}"
            );
            assert!(
                run.err.contains(&"note: `doctest` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s). It started no test: the tree's cargo configuration sets a variable that tells a test to rewrite what it compares with, and `[rewrite]` says where.".to_owned()),
                "{form}: {:?}",
                run.err
            );
            assert!(
                run.err.iter().all(|line| !line.contains("ran without")),
                "{form}"
            );
        }
    }
}

/// A configuration that sets no listed variable gives no finding.
///
/// Scenario: the tree's cargo configuration is either the tree's own, or the
/// tree's own with `SNAPSHOTS` set outside `[env]`, and `RUST_BACKTRACE`,
/// `SNAPSHOTS_DIR` and a lower-case `snapshots` set under it. What varies is
/// the configuration.
///
/// Expected behavior:
/// - with the tree's own, `verify --tests` exits 0 and prints no finding;
/// - in each case it prints no finding of `[rewrite]` (the other variables'
///   `[env]` is the stage `release`'s finding, which holds `.cargo/` to its
///   one table `alias`);
/// - in each case nextest ran once;
/// - in each case the doc tests ran once.
#[test]
fn a_configuration_that_sets_no_listed_variable_gives_no_finding() {
    let others = format!(
        "{OWN}SNAPSHOTS = \"overwrite\"\n\n[env]\nRUST_BACKTRACE = \"1\"\nSNAPSHOTS_DIR = \"overwrite\"\nsnapshots = {{ value = \"overwrite\", force = true }}\n"
    );
    for (which, configuration) in [("the tree's own", OWN), ("other variables", &others)] {
        let fake = Fake::clean().with_file(CONFIGURATION, configuration);

        let run = run("verify --tests", &fake);

        if configuration == OWN {
            assert_eq!(run.exit, Exit::Clean, "{which}");
            assert_eq!(run.out, Vec::<String>::new(), "{which}");
        }
        assert_eq!(rewrites(&run.out), Vec::<String>::new(), "{which}");
        assert_eq!(fake.lines("nextest run").len(), 1, "{which}");
        assert_eq!(fake.lines("cargo test --doc").len(), 1, "{which}");
    }
}

/// The older name of the configuration is read too.
///
/// Scenario: two trees: in one, the cargo configuration is `.cargo/config`, the
/// older name, setting `SNAPSHOTS` as a string at its seventh line; in the
/// other, `.cargo/config` beside a `.cargo/config.toml` that sets it as a
/// forced table at its seventh line.
///
/// Expected behavior:
/// - with the older name alone, `verify --tests` exits 1, with one finding
///   of `[rewrite]`, at `.cargo/config:7`;
/// - with the older name alone, neither nextest nor `cargo test` ran;
/// - with both files, it prints two findings of `[rewrite]`, in order: at
///   `.cargo/config:7` and at `.cargo/config.toml:7`.
#[test]
fn the_older_name_of_the_configuration_is_read_too() {
    let alone = Fake::clean().with_file("/r/.cargo/config", PLAIN);
    let both = Fake::clean()
        .with_file("/r/.cargo/config", PLAIN)
        .with_file(CONFIGURATION, FORCED);

    let older = run("verify --tests", &alone);
    let each = run("verify --tests", &both);

    assert_eq!(older.exit, Exit::Findings);
    assert_eq!(rewrites(&older.out), [entry(".cargo/config", 7)]);
    assert!(!alone.ran("nextest run") && !alone.ran("cargo test"));
    assert_eq!(
        rewrites(&each.out),
        [entry(".cargo/config", 7), entry(".cargo/config.toml", 7)]
    );
}

/// An entry in a file that the configuration includes is a finding too.
///
/// Scenario: the tree's `.cargo/config.toml` includes `more.toml`, which
/// includes `config.toml` back and sets `SNAPSHOTS` under `[env]`, at its third
/// line.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it prints one finding of `[rewrite]`, at `.cargo/more.toml:3`;
/// - neither nextest nor `cargo test` ran.
#[test]
fn an_entry_in_a_file_that_the_configuration_includes_is_a_finding_too() {
    let fake = Fake::clean()
        .with_file(CONFIGURATION, &format!("include = [\"more.toml\"]\n{OWN}"))
        .with_file(
            "/r/.cargo/more.toml",
            "include = \"config.toml\"\n[env]\nSNAPSHOTS = \"overwrite\"\n",
        );

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(rewrites(&run.out), [entry(".cargo/more.toml", 3)]);
    assert!(!fake.ran("nextest run") && !fake.ran("cargo test"));
}
