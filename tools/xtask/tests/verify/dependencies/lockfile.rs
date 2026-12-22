// SPDX-License-Identifier: Apache-2.0
//! `PIN-002`: the door `cargo xtask` is cargo's own `run --locked`; `verify`
//! asserts `Cargo.lock` before any stage starts and stops at one that does not
//! fit; and every cargo it starts asserts it too, but those whose module says
//! why they go without. The case under `cases/lockfile/` was recorded on a
//! scratch git repository, a copy of the tree with the fault planted, by a
//! recorder that calls the tool's own function, as the built tool does: the
//! door was not taken, since cargo stops there first.

use std::collections::BTreeSet;

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::finding::Exit;
use xtask::finding::lints::House;
use xtask::render::Format;
use xtask::stage::{Scope, Stage};
use xtask::stages::dependents::Dependents;
use xtask::stages::graph::Graph;

use super::with_a_published_crate;
use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::recorded;

/// A lockfile that does not fit is one `PIN-002` at the root manifest, and no stage runs.
///
/// Scenario: a recorded change puts a dependency of the tool's manifest back
/// to an older version and leaves `Cargo.lock` as it was; it is judged with
/// the tool's `verify --fast`, and cargo, asked with `--locked`, stops where it would
/// write the lockfile.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its one finding is `PIN-002` at `Cargo.toml:1`, whose fix quotes cargo's
///   `help:` line, and then says the registry's;
/// - the run starts the context's `cargo metadata --no-deps` and the
///   assertion, and nothing else.
#[test]
fn a_lockfile_that_does_not_fit_is_pin_002_at_the_root_manifest_and_no_stage_runs() {
    let (fake, args, printed) = recorded(include_str!("../cases/lockfile/stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.out, printed);
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[PIN-002] Cargo.toml:1"]);
    assert!(run.out.iter().all(|line| line.ends_with(&format!(
        " — fix: Cargo says `help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.` {}",
        House::Pin002.entry().fix.text()
    ))));
    assert_eq!(
        fake.lines(""),
        [
            "cargo metadata --format-version 1 --no-deps",
            "cargo metadata --format-version 1 --filter-platform host-tuple --locked"
        ]
    );
}

/// `PIN-002` keeps the format asked.
///
/// Scenario: the same recorded change as the case above, judged with
/// `verify --fast --format json`.
///
/// Expected behavior:
/// - it exits 1 and prints one line, a JSON object: lint `PIN-002`, path
///   `Cargo.toml`, line 1, and the fix the text form gives.
#[test]
fn a_lockfile_that_does_not_fit_is_given_in_the_format_asked() {
    let (fake, args, _) = recorded(include_str!("../cases/lockfile/stale.txt"));

    let run = run(&format!("{args} --format json"), &fake);

    assert_eq!(run.exit, Exit::Findings);
    let objects: Vec<serde_json::Value> = run
        .out
        .iter()
        .map(|line| serde_json::from_str(line).unwrap_or_default())
        .collect();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0]["lint"], "PIN-002");
    assert_eq!(objects[0]["path"], "Cargo.toml");
    assert_eq!(objects[0]["line"], 1);
    assert_eq!(
        objects[0]["fix"],
        format!(
            "Cargo says `help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.` {}",
            House::Pin002.entry().fix.text()
        )
    );
}

/// A workspace that cargo cannot resolve is cargo's failure, and no stage runs.
///
/// Scenario: on the clean machine, the assertion of the lockfile exits 101
/// with an error that is not `--locked`'s: a package that cargo cannot find.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding;
/// - its one failed tool is cargo's, with cargo's last words and the command
///   to run alone;
/// - the run starts the context's `cargo metadata --no-deps` and the
///   assertion, and nothing else.
#[test]
fn a_workspace_that_cargo_cannot_resolve_is_cargo_s_failure_and_no_stage_runs() {
    let fake = Fake::clean().answering(
        "cargo metadata --format-version 1 --filter-platform host-tuple --locked",
        Answer::Exits(
            101,
            String::new(),
            "error: no matching package named `gone` found\n".to_owned(),
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo` failed: `cargo metadata` ended with code 101 and reported no finding. It printed: error: no matching package named `gone` found. — fix: Run `cargo metadata --format-version 1 --filter-platform host-tuple --locked` alone to read the whole of its output, and correct what stops it."
        ]
    );
    assert_eq!(
        fake.lines(""),
        [
            "cargo metadata --format-version 1 --no-deps",
            "cargo metadata --format-version 1 --filter-platform host-tuple --locked"
        ]
    );
}

/// The door `cargo xtask` is cargo's own `run --locked`, so a lockfile that does not fit stops it.
///
/// Scenario: cargo's configuration as the tree holds it.
///
/// Expected behavior:
/// - it states the one alias `xtask`, which is `run --locked --quiet
///   --package xtask --`, and nothing else.
#[test]
fn the_door_is_cargo_s_own_run_locked_so_a_lockfile_that_does_not_fit_stops_it() {
    let stated: Vec<&str> = include_str!("../../../../../.cargo/config.toml")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();

    assert_eq!(
        stated,
        [
            "[alias]",
            "xtask = \"run --locked --quiet --package xtask --\""
        ]
    );
}

/// Every cargo that `verify` starts asserts the lockfile, but those whose module says why.
///
/// Scenario: over a workspace with a crate that may be published, four runs
/// that start every cargo of every stage between them: `verify --all` where a
/// feature is the tests' alone, cargo-deny reports, and packaging succeeds;
/// the same where packaging fails, so that the lockfile's crates are asked
/// for; `verify` of a change to that crate; and the stage `dependents`, which
/// is not among the stages, over a graph that could not be read.
///
/// Expected behavior:
/// - the cargo commands of the four are the whole list, each as it was
///   started: `--locked` in each, but for `cargo metadata --no-deps`,
///   `clippy`, `deny`, `fmt`, and the `cargo run` of the generators and of
///   the replayer.
#[test]
fn every_cargo_that_verify_starts_asserts_the_lockfile_but_those_whose_module_says_why() {
    let published =
        || Fake::clean().answering("cargo metadata", exits(0, &with_a_published_crate()));
    let full = published()
        .answering(
            "cargo tree -p munus-wire -e normal,build,dev",
            exits(0, "munus-wire v0.1.0 (/r/crates/wire) \nserde v1.0.0 derive\n"),
        )
        .answering(
            "cargo tree -p munus-wire -e normal,build -f",
            exits(0, "munus-wire v0.1.0 (/r/crates/wire) \nserde v1.0.0 \n"),
        )
        .answering(
            "cargo deny",
            Answer::Exits(
                1,
                String::new(),
                "{\"type\":\"diagnostic\",\"fields\":{\"severity\":\"error\",\"message\":\"a planted error\"}}\n".to_owned(),
            ),
        );
    let unpackaged = published().answering("cargo package", exits(101, ""));
    let crates = published().in_git("M\0crates/wire/src/lib.rs\0", "");
    let dependents = published().in_git("M\0crates/wire/src/lib.rs\0", "");

    run("verify --all", &full);
    run("verify --all", &unpackaged);
    run("verify", &crates);
    let mut context = Context::load(&dependents).expect("the fake answers `cargo metadata`");
    context.change =
        changed::read(&dependents, &context.root, &Base::Default).expect("the fake answers git");
    let stage: Box<dyn Stage> = Box::new(Dependents::new(&Graph::Unknown("planted".to_owned())));
    xtask::verify(
        &[stage],
        Scope::All,
        Format::Text,
        &context,
        &dependents,
        &mut Vec::new(),
        &mut Vec::new(),
    );

    let started: BTreeSet<String> = [full, unpackaged, crates, dependents]
        .iter()
        .flat_map(|fake| fake.lines("cargo "))
        .collect();
    assert_eq!(
        started.into_iter().collect::<Vec<_>>(),
        [
            "cargo build -p munus-kernel --lib --target wasm32v1-none --message-format json --locked",
            "cargo check --workspace --exclude munus-wire --all-targets --message-format json --locked",
            "cargo clippy --workspace --all-targets --message-format json -- -D warnings",
            "cargo clippy -p munus-wire --all-targets --message-format json -- -D warnings",
            "cargo deny --offline --format json --config deny.toml check licenses bans sources",
            "cargo doc --workspace --no-deps --message-format json --locked",
            "cargo doc -p munus-wire --no-deps --message-format json --locked",
            "cargo fetch --locked --offline",
            "cargo fmt --all --check -- --color never --config-path /r/target/xtask/rustfmt.toml",
            "cargo fmt -p munus-wire --check -- --color never --config-path /r/target/xtask/rustfmt.toml",
            "cargo metadata --format-version 1 --filter-platform host-tuple --locked",
            "cargo metadata --format-version 1 --no-deps",
            "cargo nextest run --workspace --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo nextest run -p munus-wire --no-tests warn --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo package -p munus-wire --list --offline --allow-dirty --locked",
            "cargo package -p munus-wire --offline --allow-dirty --locked",
            "cargo run --quiet --message-format json -p munus-api-a2a --example extensions -- --check",
            "cargo run --quiet --message-format json -p munus-api-a2a --example tables -- --check",
            "cargo run --quiet --message-format json -p munus-cli --example words -- --check",
            "cargo run --quiet --message-format json -p munus-wire --example reasons -- --check",
            "cargo run --quiet --message-format json -p munus-wire --example schemas -- --check",
            "cargo run --quiet --message-format json -p replay --example profile -- --check",
            "cargo run --quiet --message-format json -p replay --example schema -- --check",
            "cargo run --quiet --message-format json -p xtask --example copies -- --check",
            "cargo run --quiet --message-format json -p xtask --example hubs -- --check",
            "cargo run --quiet -p munus --locked -- config check --config /r/target/xtask/chart/directory-values.toml",
            "cargo run --quiet -p replay -- --passed spec/passed.txt spec/vectors",
            "cargo shear --offline --format json --locked",
            "cargo shear --offline --format json -p munus-wire --locked",
            "cargo test --doc --workspace --message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo test --doc -p munus-wire --message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo tree -p munus-wire -e features,normal,build,dev -i serde@1.0.0 -f {p} --prefix depth --locked",
            "cargo tree -p munus-wire -e normal,build -f {p} {f} --prefix none --locked",
            "cargo tree -p munus-wire -e normal,build,dev -f {p} {f} --prefix none --locked"
        ]
    );
}
