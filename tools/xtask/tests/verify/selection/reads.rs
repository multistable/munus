// SPDX-License-Identifier: Apache-2.0
//! A file outside a crate that the crate's source reads affects that crate.
//! `cases/selection/reads-scan.txt` is what ast-grep printed, with the rules
//! that find such reads, over the tree's six crates, cut to the fields
//! `verify` reads. Before, a change to `crates/map.toml` alone ran no test,
//! though the tool's tests read the map; a real run now runs them.

use xtask::change::reads;
use xtask::context::{Context, Reads};
use xtask::finding::Exit;
use xtask::system::{Invocation, OsSystem, Parser, System};

use crate::fake::{Fake, exits, metadata, run};

/// The rule of `TEST-028` for a unit test module of its own file, which knows
/// such a file by its name.
const UNIT_FILES: &str = include_str!("../../../src/rules/ast-grep/rules/test-028-unit-files.yml");

/// What finds each module that a `cfg` for the tests alone declares with no
/// body, however the attribute is written (`cfg-test`), whose source is a file
/// of its own.
const OWN_FILE_TEST_MODULES: &str = r"id: own-file-test-module
language: Rust
rule:
  kind: mod_item
  not: { has: { kind: declaration_list } }
  follows:
    matches: cfg-test
    stopBy: { not: { kind: attribute_item } }
";

/// What ast-grep printed for the tree's crates.
const SCANNED: &str = include_str!("../cases/selection/reads-scan.txt");

/// The tool, the kernel and the command line, as `cargo metadata --no-deps`
/// printed them, cut to their names and manifests.
fn three_crates() -> String {
    metadata("0.13.6").replace(
        "],\"workspace_root\"",
        r#",{"name":"munus-kernel","manifest_path":"/r/crates/contexts/plane/domain/kernel/Cargo.toml","dependencies":[],"targets":[{"name":"munus_kernel","kind":["lib"]}]},{"name":"munus-cli","manifest_path":"/r/crates/cli/cli/Cargo.toml","dependencies":[],"targets":[{"name":"munus_cli","kind":["lib"]}]}],"workspace_root""#,
    )
}

/// The tree with `tracked` changed against `main`, whose crates' sources
/// read what `scanned` says.
fn reading(tracked: &str, scanned: &str) -> Fake {
    Fake::clean()
        .answering("cargo metadata", exits(0, &three_crates()))
        .answering("id: reads-include", exits(0, scanned))
        .in_git(tracked, "")
}

/// The nextest line that runs every test of the crates `chosen` choose.
fn nextest(chosen: &str) -> String {
    format!(
        "cargo nextest run {chosen} --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\""
    )
}

/// A change to the map alone runs the tests of the tool that reads it.
///
/// Scenario: in git, a workspace of the tool, the kernel and the command line,
/// in whose sources ast-grep finds the files outside each crate that it reads,
/// as it found them in the tree's crates; the change touches
/// `crates/map.toml` alone, which the tool's tests read.
///
/// Expected behavior:
/// - `verify --tests --base main` exits 0;
/// - nextest ran once, on `xtask` alone with `--no-tests warn`, and the tool's
///   own configuration;
/// - no note says that `nextest` did not run.
#[test]
fn a_change_to_the_map_alone_runs_the_tests_of_the_tool_that_reads_it() {
    let fake = reading("M\0crates/map.toml\0", SCANNED);

    let run = run("verify --tests --base main", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p xtask --no-tests warn")]
    );
    assert!(
        run.err
            .iter()
            .all(|line| !line.starts_with("note: `nextest` did not run")),
        "{:?}",
        run.err
    );
}

/// A change to the specification runs the tests of each crate that reads it, and no other.
///
/// Scenario: in git, the same workspace and reads; the change touches
/// `docs/spec/kernel.md` alone, which the command line and the kernel read.
///
/// Expected behavior:
/// - nextest ran once, on `munus-cli` and `munus-kernel` alone.
#[test]
fn a_change_to_the_specification_runs_the_tests_of_each_crate_that_reads_it_and_no_other() {
    let fake = reading("M\0docs/spec/kernel.md\0", SCANNED);

    run("verify --tests --base main", &fake);

    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p munus-cli -p munus-kernel --no-tests warn")]
    );
}

/// A file of one crate that another reads runs the tests of both.
///
/// Scenario: in git, the same workspace and reads; the change touches the
/// kernel's `lib.rs`, which the tool's tests read too.
///
/// Expected behavior:
/// - nextest ran once, on `munus-kernel` and `xtask`.
#[test]
fn a_file_of_one_crate_that_another_reads_runs_the_tests_of_both() {
    let fake = reading(
        "M\0crates/contexts/plane/domain/kernel/src/lib.rs\0",
        SCANNED,
    );

    run("verify --tests --base main", &fake);

    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p munus-kernel -p xtask --no-tests warn")]
    );
}

/// A file that no crate reads runs no test.
///
/// Scenario: in git, the same workspace and reads; the change touches
/// `docs/AGENTS.md`, which no crate reads.
///
/// Expected behavior:
/// - nextest did not run.
#[test]
fn a_file_that_no_crate_reads_runs_no_test() {
    let fake = reading("M\0docs/AGENTS.md\0", SCANNED);

    run("verify --tests --base main", &fake);

    assert!(!fake.ran("nextest run"));
}

/// When the sources cannot be read, a change affects every crate.
///
/// Scenario: in git, the same workspace; the change touches `docs/AGENTS.md`,
/// and ast-grep's scan for the files that the sources read exits 2.
///
/// Expected behavior:
/// - nextest ran once, over the whole workspace.
#[test]
fn when_the_sources_cannot_be_read_a_change_affects_every_crate() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &three_crates()))
        .answering("id: reads-include", exits(2, ""))
        .in_git("M\0docs/AGENTS.md\0", "");

    run("verify --tests --base main", &fake);

    assert_eq!(fake.lines("nextest run"), [nextest("--workspace")]);
}

/// Each read of the tree's crates outside their folders, by crate and path,
/// sorted by path: a new one is added here as it is written.
const TREE_READS: [(&str, &str); 128] = [
    ("xtask", ".cargo/config.toml"),
    ("xtask", ".claude/settings.json"),
    ("xtask", ".env"),
    ("xtask", ".github/CODEOWNERS"),
    ("xtask", ".github/actions/release-tool/action.yml"),
    ("xtask", ".github/ci-images.sh"),
    ("xtask", ".github/ci-images.txt"),
    ("xtask", ".github/workflows/ci-images.yml"),
    ("xtask", ".github/workflows/ci.yml"),
    ("xtask", ".github/workflows/image.yml"),
    ("xtask", ".github/workflows/release.yml"),
    ("xtask", ".github/workflows/semantic.yml"),
    ("xtask", ".perch"),
    ("xtask", ".perch/package.json"),
    ("xtask", "AGENTS.md"),
    ("xtask", "CONTRIBUTING.md"),
    ("xtask", "Cargo.lock"),
    ("xtask", "Cargo.toml"),
    ("xtask", "GOVERNANCE.md"),
    ("munus-cli", "README.md"),
    ("munus", "charts/munus"),
    ("xtask", "charts/munus/ci/directory-values.yaml"),
    ("munus-cli", "charts/munus/values.schema.json"),
    ("xtask", "clippy.toml"),
    ("munus-kernel", "crates/cli/cli/tests/cli/spec.rs"),
    ("munus-cli", "crates/cli/client/README.md"),
    ("munus-cli", "crates/cli/client/tests/client/scripted.rs"),
    ("munus-cli", "crates/cli/kit/README.md"),
    ("munus-cli", "crates/connectors/a2a/README.md"),
    ("munus-cli", "crates/contexts/plane/api/api-a2a/README.md"),
    (
        "munus-cli",
        "crates/contexts/plane/api/api-a2a/tests/a2a-v1.0.1/README.md",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/bindings.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/callers.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/cancels.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/conforms.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/hidden.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/sends.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/streams.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/tasks.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/tasks/lists.rs",
    ),
    (
        "a2a-kit",
        "crates/contexts/plane/api/api-a2a/tests/api-a2a/types.rs",
    ),
    ("munus-cli", "crates/contexts/plane/api/api-http/README.md"),
    (
        "munus-cli",
        "crates/contexts/plane/application/machine/README.md",
    ),
    (
        "munus-store-embedded",
        "crates/contexts/plane/application/machine/tests/machine/spell/spelling-1.txt",
    ),
    (
        "munus-store-postgres",
        "crates/contexts/plane/application/machine/tests/machine/spell/spelling-1.txt",
    ),
    ("munus-cli", "crates/contexts/plane/domain/kernel/README.md"),
    ("munus-machine", "crates/contexts/plane/domain/kernel/src"),
    ("xtask", "crates/contexts/plane/domain/kernel/src/lib.rs"),
    (
        "replay",
        "crates/contexts/plane/domain/kernel/tests/kernel/ledger/properties.rs",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/anchor-file/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/anchor-object/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/door-http/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/identity-oidc/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/store-embedded/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/store-postgres/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/infrastructure/store-postgres/src/operator.rs",
    ),
    ("munus-cli", "crates/contexts/plane/ports/door/README.md"),
    (
        "munus-cli",
        "crates/contexts/plane/ports/identity/README.md",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/ports/store-suite/README.md",
    ),
    ("munus-cli", "crates/contexts/plane/ports/store/README.md"),
    (
        "munus-cli",
        "crates/contexts/plane/ports/store/src/kept/anchor.rs",
    ),
    (
        "munus-cli",
        "crates/contexts/plane/ports/store/src/kept/export.rs",
    ),
    ("munus-cli", "crates/hosts/munus/README.md"),
    ("xtask", "crates/map.toml"),
    ("munus-cli", "crates/utils/egress/README.md"),
    (
        "munus-client",
        "crates/utils/egress/tests/egress/private.txt",
    ),
    ("munus-cli", "crates/utils/listen/README.md"),
    ("munus-cli", "crates/utils/postgres-address/README.md"),
    ("munus-cli", "crates/wire/README.md"),
    ("munus", "crates/wire/fixtures/act/newer.json"),
    ("munus-api-http", "crates/wire/fixtures/act/newer.json"),
    ("munus", "crates/wire/fixtures/advance/newer.json"),
    ("munus-api-http", "crates/wire/fixtures/advance/newer.json"),
    ("munus-client", "crates/wire/fixtures/problem/newer.json"),
    ("munus-client", "crates/wire/fixtures/problem/valid.ndjson"),
    ("munus", "crates/wire/fixtures/read/newer.json"),
    ("munus-api-http", "crates/wire/fixtures/read/newer.json"),
    ("munus-client", "crates/wire/fixtures/retry/invalid.json"),
    ("munus-client", "crates/wire/fixtures/retry/newer.json"),
    ("munus-client", "crates/wire/fixtures/retry/servers.json"),
    ("munus-client", "crates/wire/fixtures/retry/valid.ndjson"),
    ("munus", "crates/wire/fixtures/signal/newer.json"),
    ("munus-api-http", "crates/wire/fixtures/signal/newer.json"),
    ("munus-api-a2a", "crates/wire/tests/wire/compat.rs"),
    ("xtask", "deny.toml"),
    ("munus-cli", "docs"),
    ("munus-wire", "docs"),
    ("munus-api-a2a", "docs/a2a"),
    ("xtask", "docs/a2a"),
    ("a2a-kit", "docs/a2a-kit.toml"),
    ("a2a-kit", "docs/a2a.md"),
    ("munus-api-a2a", "docs/a2a.md"),
    ("xtask", "docs/review.md"),
    ("munus-cli", "docs/spec/kernel.md"),
    ("munus-kernel", "docs/spec/kernel.md"),
    ("munus-kit", "docs/spec/kernel.md"),
    ("munus-wire", "docs/spec/kernel.md"),
    ("replay", "docs/spec/kernel.md"),
    ("munus-cli", "examples/a2a-agent/README.md"),
    ("munus-cli", "examples/a2a-client/README.md"),
    ("xtask", "known.toml"),
    ("munus-cli", "models/reference/README.md"),
    ("munus-cli", "packaging/approval.py"),
    ("xtask", "packaging/musl/uv.txt"),
    ("xtask", "packaging/npm/munus.js"),
    ("xtask", "packaging/package.py"),
    ("xtask", "packaging/published.py"),
    ("xtask", "packaging/release.toml"),
    ("xtask", "packaging/wheel/build.txt"),
    ("xtask", "perch.yaml"),
    ("xtask", "rust-toolchain.toml"),
    ("munus-cli", "sdk/python/README.md"),
    ("munus-cli", "sdk/typescript/README.md"),
    ("xtask", "sdk/typescript/package.json"),
    ("xtask", "site/package.json"),
    ("munus", "spec/machine-passed.txt"),
    ("replay", "spec/machine-passed.txt"),
    ("replay-machine", "spec/machine-passed.txt"),
    ("munus", "spec/passed.txt"),
    ("replay", "spec/passed.txt"),
    ("replay-machine", "spec/passed.txt"),
    ("munus", "spec/vectors"),
    ("replay", "spec/vectors"),
    ("replay-machine", "spec/vectors"),
    (
        "replay",
        "spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl",
    ),
    (
        "replay",
        "spec/vectors/test_budgets__test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget.jsonl",
    ),
    (
        "replay",
        "spec/vectors/test_rules_held_by_one_test_each__test_taking_on_or_completing_a_task_one_does_not_hold_is_refused.jsonl",
    ),
    ("xtask", "tools/a2a-kit/src/run.rs"),
];

/// The rules that find what a crate's source reads find each read of the
/// tree's own crates outside their folders.
///
/// Scenario: the workspace as `cargo metadata` describes it, and its sources
/// as the tree holds them, scanned by ast-grep with the rules of
/// `change::reads`: every form a test may climb out of its crate by, an
/// include alone or inside another macro, a module's `#[path]` and a path
/// joined to the crate's folder in one call.
///
/// Expected behavior:
/// - the sources can be read;
/// - the reads are, by crate and path, exactly the tree's: each file or
///   folder outside its crate that a test or a source of it names.
#[test]
fn the_rules_find_each_read_of_the_tree_s_crates_outside_their_folders() {
    let context =
        Context::load(&OsSystem::default()).unwrap_or_else(|failure| panic!("{failure:?}"));

    let found = reads::read(&context, &OsSystem::default());

    let Reads::Known(found) = found else {
        panic!("the sources could not be read: {found:?}");
    };
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|read| (read.package.as_str(), read.path.as_str()))
        .collect();
    assert_eq!(found, TREE_READS);
}

/// Each unit test module of its own file in the tree is one whose file the
/// rule of `TEST-028` for such files reads, by its name. A file that marks
/// itself `#![cfg(test)]` needs no such name: `in-a-unit-test` holds all of
/// it, whatever its name.
///
/// Scenario: the sources of the tree's crates, as the tree holds them,
/// scanned by ast-grep for each module that a `cfg` for the tests alone
/// declares in `src/` with no body; and the files that `test-028-unit-files.yml` names.
///
/// Expected behavior:
/// - the sources can be read, and some such modules are found;
/// - each module's name is one of those files' names, `tests`, `kills` or
///   `scratch`, and the rule names a file of each.
#[test]
fn each_unit_test_module_of_its_own_file_is_one_that_test_028_reads() {
    let context =
        Context::load(&OsSystem::default()).unwrap_or_else(|failure| panic!("{failure:?}"));
    let args = [
        "--inline-rules",
        OWN_FILE_TEST_MODULES,
        "--json=stream",
        "crates",
        "tools",
    ];
    let invocation = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);

    let output = OsSystem::default()
        .run(&invocation)
        .unwrap_or_else(|failure| panic!("{failure:?}"));

    assert!(output.succeeded(), "{}", output.last_words());
    let names: Vec<String> = output
        .stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|found| {
            found
                .pointer("/file")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|file| file.contains("/src/"))
        })
        .filter_map(|found| {
            let text = found.pointer("/text")?.as_str()?;
            let name = text.trim_end_matches(';').split_whitespace().last()?;
            Some(name.to_owned())
        })
        .collect();
    assert_ne!(names, Vec::<String>::new());
    for name in &names {
        assert!(
            ["tests", "kills", "scratch"].contains(&name.as_str()),
            "{name}"
        );
        assert!(
            UNIT_FILES.contains(&format!("\"**/src/**/{name}.rs\"")),
            "{name}"
        );
    }
}
