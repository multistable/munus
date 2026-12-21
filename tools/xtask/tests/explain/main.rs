// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask explain`, end to end through `xtask::run`, on a machine that
//! holds nothing and records what it is asked: the answer for an id in each
//! format, the list of every id, the refusal of an id that no entry holds
//! and of a line the command does not take. The command answers from the
//! registry of lints alone, so it asks the machine nothing.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use xtask::finding::Exit;
use xtask::finding::lints::Lint;
use xtask::system::{Invocation, Output, RunError, System};

/// A machine that holds no file, starts no program, and keeps a line for
/// each thing it is asked.
struct Nothing {
    asked: Mutex<Vec<String>>,
    clock: Instant,
}

impl Nothing {
    /// Returns a machine that has been asked nothing.
    fn new() -> Self {
        Self {
            asked: Mutex::new(Vec::new()),
            clock: fixed_instant(),
        }
    }

    /// Keeps a line for one thing the machine is asked.
    fn ask(&self, what: String) {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(what);
        }
    }

    /// Returns every thing the machine was asked, in order.
    fn asked(&self) -> Vec<String> {
        self.asked.lock().map_or_default(|asked| asked.clone())
    }
}

impl System for Nothing {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        self.ask(format!("run {}", invocation.shown()));
        Err(RunError::NotFound)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        self.ask(format!("read {}", path.display()));
        Err("the machine holds no file".to_owned())
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        self.ask(format!("remove {}", path.display()));
        Err("the machine holds no file".to_owned())
    }

    fn write(&self, path: &Path, _text: &str) -> Result<(), String> {
        self.ask(format!("write {}", path.display()));
        Err("the machine holds no file".to_owned())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        self.ask(format!("list {}", directory.display()));
        Vec::new()
    }

    fn var(&self, name: &str) -> Option<String> {
        self.ask(format!("var {name}"));
        None
    }

    fn now(&self) -> Instant {
        self.ask("now".to_owned());
        self.clock
    }
}

/// The instant at which the machine's clock stands still.
#[expect(
    clippy::disallowed_methods,
    reason = "read once, and the machine's clock never moves from it"
)]
fn fixed_instant() -> Instant {
    Instant::now()
}

/// What one run printed, and the exit it earned.
struct Run {
    exit: Exit,
    out: Vec<String>,
    err: Vec<String>,
}

/// Runs `cargo xtask <line>` on `machine`.
fn run(line: &str, machine: &Nothing) -> Run {
    let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, machine, &mut out, &mut err);
    let lines = |bytes: Vec<u8>| {
        String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::to_owned)
            .collect()
    };
    Run {
        exit,
        out: lines(out),
        err: lines(err),
    }
}

/// `explain` alone lists every id, one a line, and exits zero without asking the machine anything.
///
/// Scenario: `cargo xtask explain`, with no id, on a machine that holds
/// nothing, beside the registry as it stands.
///
/// Expected behavior:
/// - it exits 0;
/// - it prints one line for each lint, in the registry's order, each
///   `cargo xtask explain <id>  # <rule>`;
/// - its first line is ``cargo xtask explain GUIDE-001  # Every link, path and code name a hub names resolves, every word of the house form whose family the registry holds names an entry, and every hub is reached from the root hub by links.``,
///   and its last names `uv`;
/// - it prints nothing on standard error;
/// - it asks the machine nothing, so it reads nothing of the workspace.
#[test]
fn explain_alone_lists_every_id_and_exits_zero_without_asking_the_machine() {
    let machine = Nothing::new();

    let run = run("explain", &machine);

    assert_eq!(run.exit, Exit::Clean);
    let every: Vec<String> = Lint::every()
        .map(|lint| format!("cargo xtask explain {}  # {}", lint.id(), lint.entry().rule))
        .collect();
    assert_eq!(run.out, every);
    assert_eq!(
        run.out.first().map(String::as_str),
        Some(
            "cargo xtask explain GUIDE-001  # Every link, path and code name a hub names resolves, every word of the house form whose family the registry holds names an entry, and every hub is reached from the root hub by links."
        )
    );
    assert!(
        run.out
            .last()
            .is_some_and(|line| line.starts_with("cargo xtask explain uv  # ")),
        "{:?}",
        run.out.last()
    );
    assert_eq!(run.err, Vec::<String>::new());
    assert_eq!(machine.asked(), Vec::<String>::new());
}

/// What `cargo xtask explain MAP-007` prints as text.
const MAP_007: &str = "[MAP-007] tools/xtask/src/map/judge.rs:1: Only a host imports `infrastructure`, save the tests of the plane's `application` and `api` layers and of `search`, which may depend on `store-embedded`, because infrastructure is the only way in for a supplier, one adapter each. Its case that must fail: `tools/xtask/tests/verify/cases/map/map-007.txt`. — fix: Depend on the port in place of the adapter, and let a host choose the adapter.";

/// An id is answered in the finding's form, in the format asked for, and exits zero.
///
/// Scenario: `cargo xtask explain MAP-007` on a machine that holds nothing,
/// then the same id with `--format json` after it and with `--format github`
/// before it.
///
/// Expected behavior:
/// - each exits 0 and prints nothing on standard error;
/// - as text it prints the one line of `MAP_007`: the lint's rule and
///   reason, its case that must fail and its fix, at the first file that
///   holds it;
/// - as JSON it prints one object of the same fields, whose `lint` is
///   `MAP-007`, whose `path` is `tools/xtask/src/map/judge.rs` and whose
///   `line` is 1;
/// - for GitHub it prints one annotation that opens with
///   `::error file=tools/xtask/src/map/judge.rs,line=1,title=MAP-007::`;
/// - none of them asks the machine anything.
#[test]
fn an_id_is_answered_in_the_finding_s_form_in_the_format_asked_and_exits_zero() {
    let machine = Nothing::new();

    let text = run("explain MAP-007", &machine);
    let json = run("explain MAP-007 --format json", &machine);
    let github = run("explain --format github MAP-007", &machine);

    for run in [&text, &json, &github] {
        assert_eq!(run.exit, Exit::Clean);
        assert_eq!(run.err, Vec::<String>::new());
    }
    assert_eq!(text.out, [MAP_007]);
    assert_eq!(json.out.len(), 1);
    let object: serde_json::Value =
        serde_json::from_str(&json.out[0]).expect("the answer is one JSON object");
    assert_eq!(object["lint"], "MAP-007");
    assert_eq!(object["path"], "tools/xtask/src/map/judge.rs");
    assert_eq!(object["line"], 1);
    assert_eq!(github.out.len(), 1);
    assert!(
        github.out[0]
            .starts_with("::error file=tools/xtask/src/map/judge.rs,line=1,title=MAP-007::"),
        "{:?}",
        github.out
    );
    assert_eq!(machine.asked(), Vec::<String>::new());
}

/// An id that names no lint is refused as a tool failure, exit 2, with the nearest ids named.
///
/// Scenario: `cargo xtask explain MAP-01` on a machine that holds nothing:
/// three ids are one edit from it.
///
/// Expected behavior:
/// - it exits 2 and prints nothing on standard output;
/// - its one line on standard error is
///   ``tool `xtask` failed: `MAP-01` names no lint of `cargo xtask explain`; `MAP-001`, `MAP-011` and `MAP-012` are nearest. — fix: Run `cargo xtask explain MAP-001`, `cargo xtask explain MAP-011` or `cargo xtask explain MAP-012`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.``;
/// - it asks the machine nothing.
#[test]
fn an_id_that_names_no_lint_exits_two_with_the_nearest_named() {
    let machine = Nothing::new();

    let run = run("explain MAP-01", &machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "tool `xtask` failed: `MAP-01` names no lint of `cargo xtask explain`; `MAP-001`, `MAP-011` and `MAP-012` are nearest. — fix: Run `cargo xtask explain MAP-001`, `cargo xtask explain MAP-011` or `cargo xtask explain MAP-012`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain."
        ]
    );
    assert_eq!(machine.asked(), Vec::<String>::new());
}

/// Two ids, or an option `explain` does not take, are refused as the other commands refuse them.
///
/// Scenario: on a machine that holds nothing, `cargo xtask explain` given
/// two ids, `MAP-001 MAP-002`; given an option it does not take, `--all`,
/// beside an id and beside a second id; and given a format that does not
/// exist. What varies is the line.
///
/// Expected behavior:
/// - each exits 2 and prints nothing on standard output;
/// - two ids are refused with
///   ``tool `xtask` failed: `explain` takes no argument `MAP-002`. — fix: Run `cargo xtask explain [ID] [--format text|json|github]`.``;
/// - `--all` is refused with `` `explain` takes no argument `--all`. `` and
///   the same fix, before the second id is read;
/// - `--format yaml` is refused with `` `--format yaml` names no format. ``
///   and the same fix.
#[test]
fn two_ids_or_an_option_explain_does_not_take_are_refused_as_other_commands_refuse_them() {
    let usage = " — fix: Run `cargo xtask explain [ID] [--format text|json|github]`.";
    let cases = [
        (
            "explain MAP-001 MAP-002",
            "`explain` takes no argument `MAP-002`.",
        ),
        (
            "explain MAP-001 --all",
            "`explain` takes no argument `--all`.",
        ),
        (
            "explain MAP-001 MAP-002 --all",
            "`explain` takes no argument `--all`.",
        ),
        (
            "explain --format yaml MAP-001",
            "`--format yaml` names no format.",
        ),
    ];
    for (line, refused) in cases {
        let run = run(line, &Nothing::new());

        assert_eq!(run.exit, Exit::ToolFailed, "{line}");
        assert_eq!(run.out, Vec::<String>::new(), "{line}");
        assert_eq!(
            run.err,
            [format!("tool `xtask` failed: {refused}{usage}")],
            "{line}"
        );
    }
}
