// SPDX-License-Identifier: Apache-2.0
//! The contract: the exit codes, the one format of a finding, a failed tool,
//! a stage that could not reach its far side (`contract/unreached.rs`),
//! `doctor`, and a stage that a later piece registers. The fake machine is
//! outside a git repository here, so every stage runs.

use xtask::context::Context;
use xtask::finding::{Exit, Finding, Outcome};
use xtask::render::Format;
use xtask::stage::{Kind, Scope, Stage};
use xtask::stages::graph::Graph;
use xtask::system::System;

use crate::fake::{Answer, Fake, MANIFEST, exits, heads, manifest, metadata, run, tool_lines};

mod a2a_kit;
mod unreached;

/// `verify` on a clean tree exits zero and prints no finding.
///
/// Scenario: the fake machine stands outside a git repository, so every stage
/// runs, and each program it starts answers as it does on a clean tree; two
/// models of the tree have a project of their own.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - it prints nothing on standard output;
/// - every line it prints on standard error is a note;
/// - it runs a model's tests, through `uv run --locked pytest`.
#[test]
fn verify_on_a_clean_tree_exits_zero_and_prints_no_finding() {
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert!(run.err.iter().all(|line| line.starts_with("note: ")));
    assert!(
        fake.ran("uv run --locked pytest"),
        "the one model with a project is tested"
    );
}

const CLIPPY: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/lib.rs"},"message":{"level":"error","code":{"code":"clippy::map_identity"},"message":"unnecessary map of the identity function","spans":[{"file_name":"tools/xtask/src/lib.rs","line_start":11,"is_primary":true}],"children":[{"level":"help","message":"remove the call to `map`","spans":[]}]}}"#;
const RUSTDOC: &str = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"rustdoc::broken_intra_doc_links"},"message":"unresolved link to `Nope`","spans":[{"file_name":"tools/xtask/src/stage.rs","line_start":4,"is_primary":true}],"children":[]}}"#;
const NEXTEST_REPORT: &str = r#"<testsuite><testcase name="tests::fails" classname="xtask"><failure message="panicked">thread 'tests::fails' (7) panicked at tools/xtask/src/finding.rs:27:9:
assertion failed: false</failure></testcase></testsuite>"#;
const PYTEST_REPORT: &str = r#"<testcase classname="tests.test_a" name="test_planted" file="tests/test_a.py" line="3"><failure message="assert 1 == 2">tests/test_a.py:5: AssertionError</failure></testcase>"#;

fn faulty() -> Fake {
    Fake::clean()
        .answering(
            "cargo fmt",
            exits(1, "Diff in /r/tools/xtask/src/main.rs:3:\n-a\n+b\n"),
        )
        .answering("cargo clippy", exits(101, CLIPPY))
        .answering("cargo doc", exits(101, RUSTDOC))
        .answering(
            "reuse --root . lint",
            exits(1, "tools/xtask/src/planted.rs: no license identifier\n"),
        )
        .answering("nextest run", exits(100, ""))
        .with_file("/r/target/nextest/verify/junit.xml", NEXTEST_REPORT)
        .answering(
            "cargo test --doc",
            exits(
                101,
                "---- tools/xtask/src/finding.rs - finding::Finding::new (line 33) stdout ----\n",
            ),
        )
        .answering("models-reference.xml", exits(1, ""))
        .with_file("/r/target/xtask/pytest/models-reference.xml", PYTEST_REPORT)
}

/// A fault for each stage exits 1, with one line each in the one format.
///
/// Scenario: outside git, each stage's tool reports one fault as it prints it:
/// rustfmt a diff, clippy `map_identity`, rustdoc a broken link, `reuse lint` a
/// file with no licence, nextest a failed test in its report, a doc test that
/// fails, and the suite of `models/reference` a failed case in its report.
///
/// Expected behavior:
/// - `verify` exits 1;
/// - it gives seven findings, in order: `[pytest]` at
///   `models/reference/tests/test_a.py:5`, `[nextest]` at
///   `tools/xtask/src/finding.rs:27`, `[doctest]` at
///   `tools/xtask/src/finding.rs:33`, `[clippy::map_identity]` at
///   `tools/xtask/src/lib.rs:11`, `[rustfmt]` at `tools/xtask/src/main.rs:3`,
///   `[reuse]` at `tools/xtask/src/planted.rs:1` and
///   `[rustdoc::broken_intra_doc_links]` at `tools/xtask/src/stage.rs:4`;
/// - each finding carries a fix that opens with a capital and ends with a full
///   stop;
/// - it reports no tool failure.
#[test]
fn a_fault_for_each_stage_exits_one_with_one_line_each_in_the_format() {
    let run = run("verify", &faulty());

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        heads(&run.out),
        [
            "[pytest] models/reference/tests/test_a.py:5",
            "[nextest] tools/xtask/src/finding.rs:27",
            "[doctest] tools/xtask/src/finding.rs:33",
            "[clippy::map_identity] tools/xtask/src/lib.rs:11",
            "[rustfmt] tools/xtask/src/main.rs:3",
            "[reuse] tools/xtask/src/planted.rs:1",
            "[rustdoc::broken_intra_doc_links] tools/xtask/src/stage.rs:4",
        ]
    );
    for line in &run.out {
        let (_, fix) = line
            .split_once(" — fix: ")
            .expect("every finding carries its fix");
        assert!(
            fix.ends_with('.') && fix.starts_with(char::is_uppercase),
            "{line}"
        );
    }
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// A missing tool, alone, exits 2 and names the tool.
///
/// Scenario: outside git, `uv` is not on `PATH`, and every other tool is as
/// pinned and finds nothing.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - it prints nothing on standard output;
/// - its one tool line says that `uv` was not found on `PATH`, with the fix to
///   install `uv` at its pin, 0.13.6.
#[test]
fn a_missing_tool_alone_exits_two_and_names_the_tool() {
    let fake = Fake::clean().answering("uv run", Answer::Missing);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `uv` failed: The program `uv` was not found on `PATH`. — fix: Install `uv` 0.13.6, and put it on `PATH`."
        ]
    );
}

/// A missing `cargo` is named as `cargo`, with the toolchain's fix.
///
/// Scenario: outside git, the program that nextest's command line starts is
/// not found, as when `cargo` is not on `PATH`, and `verify --tests` runs.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - its one tool line says that `cargo` was not found on `PATH`, with the fix
///   to install the Rust toolchain with `rustup`.
#[test]
fn a_missing_cargo_is_named_as_cargo_with_the_toolchain_s_fix() {
    let fake = Fake::clean().answering("nextest run", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo` failed: The program `cargo` was not found on `PATH`. — fix: Install the Rust toolchain with `rustup`, and put `cargo` on `PATH`."
        ]
    );
}

/// A cargo command that cargo lacks is a tool that is not installed.
///
/// Scenario: outside git, `cargo nextest run` exits 101, and cargo says on
/// standard error that it has no command `nextest`.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - its one tool line says that `cargo-nextest` is not installed, with the
///   fix to install it at its pin, 0.9.152.
#[test]
fn a_cargo_command_that_cargo_lacks_is_a_tool_not_installed() {
    let broken = Answer::Exits(
        101,
        String::new(),
        "error: no such command: `nextest`\n\nhelp: find a package\n".to_owned(),
    );
    let fake = Fake::clean().answering("nextest run", broken);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo-nextest` failed: `cargo nextest run` is not a command that cargo has, so `cargo-nextest` is not installed. — fix: Install it with `cargo install --locked cargo-nextest --version 0.9.152`."
        ]
    );
}

/// A tool that crashes without a finding exits 2, with its last error.
///
/// Scenario: outside git, the suite of `models/reference` exits 2 and writes no
/// report; it prints two lines on standard error, the last an error that no
/// interpreter is found for the Python it asks for.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - it prints one tool line, which says that `uv run` ended with code 2 and
///   reported no finding, quotes the last error, and opens its fix with the
///   command that runs the suite.
#[test]
fn a_tool_that_crashes_without_a_finding_exits_two_with_its_last_error() {
    let broken = Answer::Exits(
        2,
        String::new(),
        "Using CPython\nerror: No interpreter found for Python >=3.15\n".to_owned(),
    );
    let fake = Fake::clean().answering("models-reference.xml", broken);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(
        "tool `uv` failed: `uv run` ended with code 2 and reported no finding. It printed: error: No interpreter found for Python >=3.15. — fix: Run `uv run --locked pytest -q"
    ));
}

/// A finding and a broken tool exit 1, and both are reported.
///
/// Scenario: outside git, rustfmt reports a diff in one file, and cargo has no
/// command `nextest`.
///
/// Expected behavior:
/// - `verify` exits 1, the finding outranking the failed tool;
/// - its one finding is `[rustfmt]` at `tools/xtask/src/main.rs:3`;
/// - it prints one tool line, a failure of `cargo-nextest`.
#[test]
fn a_finding_and_a_broken_tool_exit_one_and_both_are_reported() {
    let broken = Answer::Exits(
        101,
        String::new(),
        "error: no such command: `nextest`\n".to_owned(),
    );
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            exits(1, "Diff in /r/tools/xtask/src/main.rs:3:\n"),
        )
        .answering("nextest run", broken);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[rustfmt] tools/xtask/src/main.rs:3"]);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("tool `cargo-nextest` failed:"));
}

/// `--fast` runs the lints alone, and `--tests` runs the tests alone.
///
/// Scenario: two clean machines outside git; `verify --fast` runs on one, and
/// `verify --tests` on the other.
///
/// Expected behavior:
/// - `verify --fast` exits 0, and runs clippy but neither nextest nor a
///   model's suite;
/// - `verify --tests` exits 0, and runs nextest and the doc tests but not
///   clippy.
#[test]
fn fast_runs_the_lints_alone_and_tests_runs_the_tests_alone() {
    let fake = Fake::clean();
    assert_eq!(run("verify --fast", &fake).exit, Exit::Clean);
    assert!(fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("uv run"));

    let fake = Fake::clean();
    assert_eq!(run("verify --tests", &fake).exit, Exit::Clean);
    assert!(!fake.ran("cargo clippy") && fake.ran("nextest run") && fake.ran("cargo test --doc"));
}

/// `--format json` renders the same findings, one object a line.
///
/// Scenario: outside git, each stage's tool reports one fault, and `verify`
/// renders its findings as JSON.
///
/// Expected behavior:
/// - `verify --format json` exits 1;
/// - it prints seven lines, one for each finding;
/// - the first line is a JSON object whose `lint` is `pytest` and whose `line`
///   is 5.
#[test]
fn json_renders_the_same_findings_one_object_a_line() {
    let run = run("verify --format json", &faulty());

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out.len(), 7);
    let first: serde_json::Value = serde_json::from_str(&run.out[0]).expect("each line is JSON");
    assert_eq!(first["lint"], "pytest");
    assert_eq!(first["line"], 5);
}

/// A command line that cannot be read exits 2, naming the argument it does not take.
///
/// Scenario: `verify` is given an argument it does not take, `--slow`.
///
/// Expected behavior:
/// - `verify --slow` exits 2;
/// - it prints one tool line;
/// - its first line on standard error says that `verify` takes no argument
///   `--slow`.
#[test]
fn a_command_line_that_cannot_be_read_exits_two_with_the_usage() {
    let run = run("verify --slow", &Fake::clean());

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(tool_lines(&run.err).len(), 1);
    assert!(run.err[0].contains("`verify` takes no argument `--slow`."));
}

/// What `cargo xtask` prints for every command, one line each.
const LISTED: [&str; 10] = [
    "cargo xtask verify [--fast | --tests] [--all] [--base REF] [--format text|json|github]  # Judges the change, and exits 0 when it is clean, 1 with findings and 2 when a tool failed.",
    "cargo xtask gen [--check] [--format text|json|github]  # Writes every generated file, or with `--check` writes none and names each stale one.",
    "cargo xtask doctor [--release | --land] [--format text|json|github]  # Checks each pinned tool against the version in use, or with `--release` the tools that the release alone runs, or with `--land` that the programs `land` runs start.",
    "cargo xtask explain [ID] [--format text|json|github]  # Says what a lint holds, why, its fix, what holds it and its case that must fail, or with no id lists every id.",
    "cargo xtask ci COMMAND …  # Makes each decision of the workflow `.github/workflows/ci.yml`; `cargo xtask ci` alone names its commands.",
    "cargo xtask semantic [RULE …] [--base REF] [--format text|json|github]  # Judges each rule of the semantic tier over its labelled cases, or with `--base` asks perch every rule of the change's code, with perch's key, which only CI holds.",
    "cargo xtask land N --message FILE [--check] [--format text|json|github]  # Merges the pull request N by squash once each check that the text of `tools/xtask/src/args/land.rs` tables has passed, or refuses with the move that clears the refusal; `--check` merges nothing.",
    "cargo xtask remainder READ HEAD  # Shows all of the commit HEAD that a reader of the commit READ has not read: how HEAD differs from git's own merge, with no setting of the user's or of the system's (the checkout's own `.git/config` and `.git/info/attributes` count), of READ with the `main` that HEAD holds, or one line that says nothing does; then the message of each commit that HEAD holds and neither READ nor `main` holds.",
    "cargo xtask hook start|shell|stop --host claude  # Answers an agent's session at its start, before a shell command and at a stop, from the event's payload on standard input, and always exits 0.",
    "cargo xtask a2a-kit [--write | --munus <path>]  # Runs A2A's conformance kit, at its pinned commit and held to its digest, against the workspace's munus, in containers alone, prints each requirement's word on each binding, and fails where a word is `fail` or one `docs/a2a-kit.toml` does not hold, which `--write` writes instead; with `--munus` it runs against that Linux program of munus, a release's, in place of one built from the workspace; with no container runtime it refuses.",
];

/// The tool alone, and with `--help`, prints every command with its line and exits zero.
///
/// Scenario: a clean machine; `cargo xtask` is run with no command, and on
/// another clean machine with `--help` alone.
///
/// Expected behavior:
/// - both exit 0;
/// - both print, on standard output, the same eight lines, one for each
///   command: `verify`, `gen`, `doctor`, `explain`, `ci`, `semantic`,
///   `land` and `hook`, each with its usage and the sentence that says what
///   it does;
/// - neither prints anything on standard error;
/// - neither starts `cargo metadata`, so the list reads nothing of the
///   workspace.
#[test]
fn the_tool_alone_and_with_help_prints_every_command_and_exits_zero() {
    for line in ["", "--help"] {
        let fake = Fake::clean();

        let run = run(line, &fake);

        assert_eq!(run.exit, Exit::Clean, "{line}");
        assert_eq!(run.out, LISTED, "{line}");
        assert_eq!(run.err, Vec::<String>::new(), "{line}");
        assert!(!fake.ran("cargo metadata"), "{line}");
    }
}

/// A command that does not exist is refused, and exits 2, with the nearest commands named.
///
/// Scenario: on a clean machine, `cargo xtask verfy`, whose first letter
/// begins `verify` alone, and `cargo xtask fmt`, whose first letter begins
/// no command.
///
/// Expected behavior:
/// - both exit 2 and print nothing on standard output;
/// - `verfy` prints one tool line, which names `verify`:
///   ``tool `xtask` failed: `verfy` names no command of `cargo xtask`; `verify` begins with the same letter. — fix: Run `cargo xtask verify`; `cargo xtask` lists every command with what it does.``;
/// - `fmt` prints one tool line, which names every command:
///   ``tool `xtask` failed: `fmt` names no command of `cargo xtask`, and none begins with the same letter. — fix: Run `cargo xtask verify`, `cargo xtask gen`, `cargo xtask doctor`, `cargo xtask explain`, `cargo xtask ci`, `cargo xtask semantic`, `cargo xtask land`, `cargo xtask remainder`, `cargo xtask hook` or `cargo xtask a2a-kit`; `cargo xtask` lists every command with what it does.``.
#[test]
fn a_command_that_does_not_exist_is_refused_with_the_nearest_named() {
    let cases = [
        (
            "verfy",
            "tool `xtask` failed: `verfy` names no command of `cargo xtask`; `verify` begins with the same letter. — fix: Run `cargo xtask verify`; `cargo xtask` lists every command with what it does.",
        ),
        (
            "fmt",
            "tool `xtask` failed: `fmt` names no command of `cargo xtask`, and none begins with the same letter. — fix: Run `cargo xtask verify`, `cargo xtask gen`, `cargo xtask doctor`, `cargo xtask explain`, `cargo xtask ci`, `cargo xtask semantic`, `cargo xtask land`, `cargo xtask remainder`, `cargo xtask hook` or `cargo xtask a2a-kit`; `cargo xtask` lists every command with what it does.",
        ),
    ];
    for (line, refused) in cases {
        let run = run(line, &Fake::clean());

        assert_eq!(run.exit, Exit::ToolFailed, "{line}");
        assert_eq!(run.out, Vec::<String>::new(), "{line}");
        assert_eq!(run.err, [refused], "{line}");
    }
}

/// `doctor` exits zero when every tool is as pinned.
///
/// Scenario: every tool reports the version that its pin names.
///
/// Expected behavior:
/// - `doctor` exits 0;
/// - it prints no finding.
#[test]
fn doctor_exits_zero_when_every_tool_is_as_pinned() {
    let run = run("doctor", &Fake::clean());

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
}

/// `doctor` finds a changed pin at its line, with the fix.
///
/// Scenario: the tool's manifest pins `uv` at 0.13.5, as `cargo metadata`
/// reports it, and `uv --version` reports 0.13.6.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `tools/xtask/Cargo.toml:7`, the pin's
///   line, which says both versions, with the fix to install 0.13.5 or to set
///   the pin to 0.13.6 in the change that moves the tool.
#[test]
fn doctor_finds_a_changed_pin_at_its_line_with_the_fix() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &metadata("0.13.5")))
        .with_file(MANIFEST, &manifest("0.13.5"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:7: `uv --version` reports 0.13.6, and the pin is 0.13.5. — fix: Install `uv` 0.13.5, and put it on `PATH`. Or set the pin to 0.13.6 in the change that moves the tool to it."
        ]
    );
}

/// `doctor` exits 2 when a pinned tool is missing.
///
/// Scenario: `cargo-nextest` is not on `PATH`, and every other tool is as
/// pinned.
///
/// Expected behavior:
/// - `doctor` exits 2;
/// - it prints one tool line;
/// - its first line on standard error is a failure of `cargo-nextest`.
#[test]
fn doctor_exits_two_when_a_pinned_tool_is_missing() {
    let fake = Fake::clean().answering("nextest --version", Answer::Missing);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(tool_lines(&run.err).len(), 1);
    assert!(run.err[0].starts_with("tool `cargo-nextest` failed:"));
}

/// A stage that a later piece might add: it plants one finding.
struct Planted(&'static str);

impl Stage for Planted {
    fn name(&self) -> &'static str {
        self.0
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn run(&self, _context: &Context, _system: &dyn System) -> Outcome {
        Outcome::found(vec![Finding::new(
            xtask::finding::Code::foreign("FAKE-001"),
            "crates/planted.rs",
            3,
            "a planted fault was found",
            "remove the planted fault",
        )])
    }
}

/// A stage registered beside the standard ones is run, and its finding reported.
///
/// Scenario: the standard stages on the clean machine, and beside them a stage
/// `planted` that gives one finding, `FAKE-001` at `crates/planted.rs:3`;
/// `verify` runs every stage and renders text.
///
/// Expected behavior:
/// - `verify` exits 1;
/// - it prints that finding alone, its message and its fix each opened with a
///   capital and closed with a full stop;
/// - a note says that `planted` ran.
#[test]
fn a_stage_registered_beside_the_standard_ones_is_run_and_reported() {
    let fake = Fake::clean();
    let context = Context::load(&fake).expect("the fake answers cargo metadata");
    let mut stages = xtask::stages::standard(&context, &Graph::read(&context, &fake));
    stages.push(Box::new(Planted("planted")));
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::verify(
        &stages,
        Scope::All,
        Format::Text,
        &context,
        &fake,
        &mut out,
        &mut err,
    );

    assert_eq!(exit, Exit::Findings);
    assert_eq!(
        String::from_utf8_lossy(&out),
        "[FAKE-001] crates/planted.rs:3: A planted fault was found. — fix: Remove the planted fault.\n"
    );
    assert!(String::from_utf8_lossy(&err).contains("note: `planted` ran in"));
}

/// What clippy and rustdoc printed for a syntax error, a message with no code;
/// rustdoc adds a summary with neither a place nor a code.
const SYNTAX: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/main.rs"},"message":{"level":"error","code":null,"message":"unknown start of token: \\","spans":[{"file_name":"tools/xtask/src/main.rs","line_start":31,"is_primary":true}],"children":[]}}"#;
const ABORTED: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/main.rs"},"message":{"level":"error","code":null,"message":"Compilation failed, aborting rustdoc","spans":[],"children":[]}}"#;

/// A syntax error that clippy and rustdoc both report is one line, under one id.
///
/// Scenario: clippy reports a syntax error twice, a message with no code at
/// `tools/xtask/src/main.rs:31`, and rustdoc reports it once, with a summary
/// that has neither a place nor a code.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - its one finding is `[rustc]` at `tools/xtask/src/main.rs:31`, with the
///   compiler's message and the fix to read it whole with
///   `cargo clippy --workspace --all-targets`.
#[test]
fn a_syntax_error_that_clippy_and_rustdoc_both_report_is_one_line_under_one_id() {
    let fake = Fake::clean()
        .answering("cargo clippy", exits(101, &format!("{SYNTAX}\n{SYNTAX}")))
        .answering("cargo doc", exits(101, &format!("{SYNTAX}\n{ABORTED}")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/main.rs:31: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says."
        ]
    );
}

/// What `cargo fmt --check` printed on standard error for a module that does
/// not parse, and what clippy and rustdoc printed for it, cut to the fields
/// that are read; the repository's root is written `/r`.
const UNPARSED_FMT: &str = "error: unknown start of token: \\\n  --> /r/tools/xtask/src/stages/doc.rs:30:39\n   |\n30 |         let tool = Tool::new(\"cargo\", \\&CARGO_INSTALL);\n   |                                       ^\n\nError writing files: failed to resolve mod `doc`: cannot parse /r/tools/xtask/src/stages/doc.rs\n";
const UNPARSED: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/lib.rs"},"message":{"level":"error","code":null,"message":"unknown start of token: \\","spans":[{"file_name":"tools/xtask/src/stages/doc.rs","line_start":30,"is_primary":true}],"children":[]}}"#;

/// A file that does not parse is the compiler's one finding, and no tool failure.
///
/// Scenario: a module of the tool that the build compiles does not parse:
/// `cargo fmt --check` exits 1 with the parser's error on standard error, and
/// clippy and rustdoc report it as a message with no code, at its line 30.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - its one finding is `[rustc]` at `tools/xtask/src/stages/doc.rs:30`, with
///   the compiler's message and the fix to read it whole with
///   `cargo clippy --workspace --all-targets`;
/// - it reports no tool failure;
/// - the note of `rustfmt` says that it ran with 0 findings and 0 failed
///   tools.
#[test]
fn a_file_that_does_not_parse_is_the_compiler_s_one_finding_and_no_failed_tool() {
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            Answer::Exits(1, String::new(), UNPARSED_FMT.to_owned()),
        )
        .answering(
            "cargo clippy",
            exits(101, &format!("{UNPARSED}\n{UNPARSED}")),
        )
        .answering("cargo doc", exits(101, UNPARSED));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/stages/doc.rs:30: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says."
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert!(run.err.contains(
        &"note: `rustfmt` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s).".to_owned()
    ));
}

/// What `cargo fmt --check` printed on standard error for a module that `cfg`
/// leaves out of this machine's build, `#[cfg(windows)] mod win;` in the
/// tool's binary, which does not parse; Clippy printed no message for it.
const UNBUILT_FMT: &str = "error: unknown start of token: \\\n --> /r/tools/xtask/src/win.rs:4:18\n  |\n4 | fn f() { let a = \\&1; }\n  |                  ^\n\nError writing files: failed to resolve mod `win`: cannot parse /r/tools/xtask/src/win.rs\n";
const UNBUILT: &str = "[rustfmt] tools/xtask/src/win.rs:4: The file does not parse: unknown start of token: \\. — fix: Correct the code at that line as the message says; `cargo fmt --all --check` prints the whole of it.";

/// A file that does not parse, and that no build here compiles, is rustfmt's one finding.
///
/// Scenario: a module that `cfg` leaves out of this machine's build,
/// `#[cfg(windows)] mod win;` in the tool's binary, does not parse:
/// `cargo fmt --check` reports the parser's error, and clippy reports nothing.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - its one finding is `[rustfmt]` at `tools/xtask/src/win.rs:4`, which says
///   that the file does not parse, with the fix to correct the code at that
///   line;
/// - it reports no tool failure;
/// - the note of `rustfmt` says that it ran with 1 finding and 0 failed tools.
#[test]
fn a_file_that_does_not_parse_and_that_no_build_here_compiles_is_rustfmt_s_one_finding() {
    let fake = Fake::clean().answering(
        "cargo fmt",
        Answer::Exits(1, String::new(), UNBUILT_FMT.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [UNBUILT]);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert!(run.err.contains(
        &"note: `rustfmt` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s).".to_owned()
    ));
}

/// Two files that do not parse, one built and one not, are one line each.
///
/// Scenario: both modules at once: `cargo fmt --check` reports the parser's
/// error for each, and clippy and rustdoc report the built one alone.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it gives two findings, in order: `[rustc]` at
///   `tools/xtask/src/stages/doc.rs:30` and `[rustfmt]` at
///   `tools/xtask/src/win.rs:4`;
/// - it reports no tool failure.
#[test]
fn two_files_that_do_not_parse_one_built_and_one_not_are_one_line_each() {
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            Answer::Exits(1, String::new(), format!("{UNPARSED_FMT}{UNBUILT_FMT}")),
        )
        .answering(
            "cargo clippy",
            exits(101, &format!("{UNPARSED}\n{UNPARSED}")),
        )
        .answering("cargo doc", exits(101, UNPARSED));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/stages/doc.rs:30: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
            UNBUILT,
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// A formatter that fails on files that parse is still a tool failure.
///
/// Scenario: `cargo fmt` exits 1, saying that a package is not a member of the
/// workspace and printing its usage, with no error of the parser.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - it prints one tool line, which begins by saying that `rustfmt` failed
///   because `cargo fmt` ended with code 1.
#[test]
fn a_formatter_that_fails_on_a_file_that_parses_is_still_its_failure() {
    let refused = "package `nonexistent` is not a member of the workspace\nThis utility formats all bin and lib files of the current crate using rustfmt.\n";
    let fake = Fake::clean().answering(
        "cargo fmt",
        Answer::Exits(1, String::new(), refused.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("tool `rustfmt` failed: `cargo fmt` ended with code 1"));
}

/// A finding that two stages report is printed once, and counted once.
///
/// Scenario: two stages alone, `first` and `second`, each giving the same
/// finding, `FAKE-001` at `crates/planted.rs:3`; `verify` runs both and renders
/// text.
///
/// Expected behavior:
/// - `verify` exits 1;
/// - it prints one line on standard output;
/// - the note of `first` says that it ran with 1 finding;
/// - the note of `second` says that it ran with 0 findings.
#[test]
fn a_finding_that_two_stages_report_is_printed_once_and_counted_once() {
    let fake = Fake::clean();
    let context = Context::load(&fake).expect("the fake answers cargo metadata");
    let stages: Vec<Box<dyn Stage>> = vec![Box::new(Planted("first")), Box::new(Planted("second"))];
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::verify(
        &stages,
        Scope::All,
        Format::Text,
        &context,
        &fake,
        &mut out,
        &mut err,
    );

    assert_eq!(exit, Exit::Findings);
    assert_eq!(String::from_utf8_lossy(&out).lines().count(), 1);
    let err = String::from_utf8_lossy(&err);
    assert!(err.contains("note: `first` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s)."));
    assert!(err.contains("note: `second` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s)."));
}
