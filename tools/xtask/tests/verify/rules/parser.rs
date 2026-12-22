// SPDX-License-Identifier: Apache-2.0
//! What would change what ast-grep reads: a configuration of ast-grep beside
//! the tool's own, a tracked file that git's ignore rules hide, and a module
//! under a hidden folder, each with a case that must fail and a control.
//! Each case under `cases/parser/` was recorded from one real run of `cargo
//! xtask verify --fast` on a scratch branch, as `known.rs` reads it; the run
//! here must print what the real one printed.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, heads, run};
use crate::known::{NONE, recorded, replayed};

/// The three findings of `TEST-005` in the planted module of tests with no doc.
const NO_DOC: [&str; 3] = [
    "[TEST-005] tools/xtask/src/rules/planted/no_doc.rs:6",
    "[TEST-005] tools/xtask/src/rules/planted/no_doc.rs:12",
    "[TEST-005] tools/xtask/src/rules/planted/no_doc.rs:18",
];

/// A root configuration that reads Rust as another language is found, and blinds no scan.
///
/// Scenario: a recorded change adds at the root an `sgconfig.yml` whose
/// `languageGlobs` read every `*.rs` file as Python, the configuration that
/// once left three scans reading no Rust, beside a planted module of three
/// tests with no doc.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are the stage `ast-grep`'s at `sgconfig.yml:1`, then the
///   three `TEST-005` of the planted module, which the scan still reads as
///   Rust.
#[test]
fn a_root_configuration_that_reads_rust_as_another_language_is_found_and_blinds_no_scan() {
    let mut expected = vec!["[ast-grep] sgconfig.yml:1"];
    expected.extend(NO_DOC);

    assert_eq!(replayed(include_str!("../cases/parser/root.txt")), expected);
}

/// The same tests with no doc and no root configuration are found alone.
///
/// Scenario: the control of the case above: a recorded change adds the same
/// planted module, and no configuration of ast-grep.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with the three
///   `TEST-005` of the planted module and no finding of the stage `ast-grep`.
#[test]
fn the_same_tests_with_no_doc_and_no_root_configuration_are_found_alone() {
    assert_eq!(
        replayed(include_str!("../cases/parser/root-control.txt")),
        NO_DOC
    );
}

/// A configuration in a crate under ast-grep's other name is found.
///
/// Scenario: a recorded change adds `crates/wire/sgconfig.yaml`, the second
/// name ast-grep reads its configuration by.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   finding of the stage `ast-grep`, at `crates/wire/sgconfig.yaml:1`.
#[test]
fn a_configuration_in_a_crate_under_ast_grep_s_other_name_is_found() {
    assert_eq!(
        replayed(include_str!("../cases/parser/crate-yaml.txt")),
        ["[ast-grep] crates/wire/sgconfig.yaml:1"]
    );
}

/// A change to the tool's own configuration is no finding.
///
/// Scenario: a recorded change adds a comment to the tool's own
/// `tools/xtask/src/rules/ast-grep/sgconfig.yml`.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_change_to_the_tool_s_own_configuration_is_no_finding() {
    assert_eq!(replayed(include_str!("../cases/parser/own.txt")), NONE);
}

/// A tracked module that a crate's ignore pattern or the root's hides is found.
///
/// Scenario: a recorded change tracks two planted modules, `hidden.rs`, which
/// a new `tools/xtask/.gitignore` names, and `rooted.rs`, which a line added
/// to the root's `.gitignore` names; a scan that obeys git's ignore rules
/// passes over both.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   finding of the stage `ast-grep` at each module's first line.
#[test]
fn a_tracked_module_that_a_crate_s_ignore_pattern_or_the_root_s_hides_is_found() {
    assert_eq!(
        replayed(include_str!("../cases/parser/ignored.txt")),
        [
            "[ast-grep] tools/xtask/src/rules/planted/hidden.rs:1",
            "[ast-grep] tools/xtask/src/rules/planted/rooted.rs:1"
        ]
    );
}

/// A change to a `.gitignore` alone runs the stage, which finds the module it hides.
///
/// Scenario: the base tracks a planted module `kept.rs`, and a recorded
/// change adds to the root's `.gitignore` a pattern that names it, and
/// touches no crate.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   finding of the stage `ast-grep`, at `kept.rs:1`;
/// - the stage's note says it read no crate, since the change touches none,
///   and judged what would change what ast-grep reads.
#[test]
fn a_change_to_a_gitignore_alone_runs_the_stage_which_finds_the_module_it_hides() {
    let case = include_str!("../cases/parser/gitignore-only.txt");
    let (fake, args, _) = recorded(case);

    let found = replayed(case);
    let run = run(&args, &fake);

    assert_eq!(
        found,
        ["[ast-grep] tools/xtask/src/rules/planted/kept.rs:1"]
    );
    assert!(
        run.err
            .iter()
            .any(|note| note.starts_with("note: `ast-grep` ran in")
                && note.ends_with(xtask::rules::parser::ALONE)),
        "{:?}",
        run.err
    );
}

/// A pattern that names only a file git does not track is no finding.
///
/// Scenario: a recorded change adds to the root's `.gitignore` a pattern
/// that names `untracked.rs`, and the working tree holds such a file, which
/// git does not track.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0;
/// - git was asked once for the ignored files among those it tracks, and
///   never for the ignored files it does not track.
#[test]
fn a_pattern_that_names_only_a_file_git_does_not_track_is_no_finding() {
    let case = include_str!("../cases/parser/untracked.txt");
    let (fake, args, _) = recorded(case);

    let found = replayed(case);
    run(&args, &fake);

    assert_eq!(found, NONE);
    assert_eq!(
        fake.lines("--ignored"),
        ["git ls-files -z --cached --ignored --exclude-standard"]
    );
}

/// A change that only adds a configuration outside every crate runs the stage, which finds it.
///
/// Scenario: in git, the change against `main` adds `docs/sgconfig.yml` and
/// touches nothing else; no crate holds the folder `docs/`.
///
/// Expected behavior:
/// - `verify --fast` exits 1, with one finding, the stage `ast-grep`'s at
///   `docs/sgconfig.yml:1`;
/// - the stage's note says it read no crate, since the change touches none,
///   and judged what would change what ast-grep reads.
#[test]
fn a_change_that_only_adds_a_configuration_outside_every_crate_runs_the_stage() {
    let fake = Fake::clean().in_git("A\0docs/sgconfig.yml\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(
        (run.exit, heads(&run.out)),
        (
            Exit::Findings,
            vec!["[ast-grep] docs/sgconfig.yml:1".to_owned()]
        )
    );
    assert!(
        run.err
            .iter()
            .any(|note| note.starts_with("note: `ast-grep` ran in")
                && note.ends_with(xtask::rules::parser::ALONE)),
        "{:?}",
        run.err
    );
}

/// A change that touches no crate, no configuration and no `.gitignore` runs no stage `ast-grep`.
///
/// Scenario: the control of the case above: in git, the change against
/// `main` modifies `docs/kit.md` and touches nothing else.
///
/// Expected behavior:
/// - `verify --fast` gives no finding of the stage `ast-grep`;
/// - the stage's note says it did not run, since the change touches no Rust
///   crate, no TypeScript member, no file of the workspace's build, no
///   configuration of ast-grep and no `.gitignore`.
#[test]
fn a_change_that_touches_no_crate_no_configuration_and_no_gitignore_runs_no_stage_ast_grep() {
    let fake = Fake::clean().in_git("M\0docs/kit.md\0", "");

    let run = run("verify --fast", &fake);

    assert!(
        !run.out.iter().any(|line| line.starts_with("[ast-grep]")),
        "{:?}",
        run.out
    );
    assert!(
        run.err.contains(&"note: `ast-grep` did not run. The change touches no Rust crate, no TypeScript member, no file of the workspace's build, no configuration of ast-grep and no `.gitignore`.".to_owned()),
        "{:?}",
        run.err
    );
}

/// Outside a known change, a configuration anywhere in the tree is found.
///
/// Scenario: on the clean machine, outside git, so that the stage runs
/// whole, git lists among the files it tracks a root `sgconfig.yml`,
/// `crates/wire/sgconfig.yaml`, the tool's own configuration and a source
/// file.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - its findings are the stage `ast-grep`'s at `crates/wire/sgconfig.yaml:1`
///   and at `sgconfig.yml:1`, and no other.
#[test]
fn outside_a_known_change_a_configuration_anywhere_in_the_tree_is_found() {
    let fake = Fake::clean().answering(
        "git ls-files -z --cached --others --exclude-standard",
        exits(
            0,
            "sgconfig.yml\0crates/wire/sgconfig.yaml\0tools/xtask/src/rules/ast-grep/sgconfig.yml\0tools/xtask/src/lib.rs\0",
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        heads(&run.out),
        [
            "[ast-grep] crates/wire/sgconfig.yaml:1",
            "[ast-grep] sgconfig.yml:1"
        ]
    );
}

/// A fault in a module under a hidden folder is found.
///
/// Scenario: a recorded change adds the planted module of tests with no doc
/// under `tools/xtask/src/.planted/`, a folder whose name opens with a dot.
/// A real walk of ast-grep reads a hidden file, and passes over a hidden
/// folder unless it is told to enter it; the tool tells it to.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with the three
///   `TEST-005` of the module, at its path under the hidden folder.
#[test]
fn a_fault_in_a_module_under_a_hidden_folder_is_found() {
    assert_eq!(
        replayed(include_str!("../cases/parser/hidden-folder.txt")),
        NO_DOC.map(|line| line.replace("rules/planted/", ".planted/"))
    );
}
