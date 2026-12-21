// SPDX-License-Identifier: Apache-2.0
//! The job `kept` lists with the stages' own command lines: what `REQUIRED`
//! states for its two listing steps is what `Nextest` and `Pytest` start,
//! read on a machine that records each invocation, with the stated swaps:
//! `list` for `run`, `--message-format json` for `--cargo-message-format
//! json`, no store's configuration, and `--collect-only` for the report.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use xtask::ci::shape::required::{Held, REQUIRED};
use xtask::context::{Change, Context, Reads};
use xtask::stage::Stage;
use xtask::stages::nextest::Nextest;
use xtask::stages::suites::pytest::Pytest;
use xtask::system::{Invocation, Output, RunError, System};

/// A machine that records each program it is asked to start, answers it
/// with success and nothing, and holds no file.
struct Recording {
    started: Mutex<Vec<Invocation>>,
    clock: Instant,
}

impl System for Recording {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        if let Ok(mut started) = self.started.lock() {
            started.push(invocation.clone());
        }
        Ok(Output {
            code: Some(0),
            signal: None,
            stdout: String::new(),
            stderr: String::new(),
        })
    }

    fn read(&self, _path: &Path) -> Result<String, String> {
        Err("No such file or directory".to_owned())
    }

    fn remove(&self, _path: &Path) -> Result<(), String> {
        Ok(())
    }

    fn write(&self, _path: &Path, _text: &str) -> Result<(), String> {
        Ok(())
    }

    fn list(&self, _directory: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn var(&self, _name: &str) -> Option<String> {
        None
    }

    fn now(&self) -> Instant {
        self.clock
    }
}

/// The program that `stage` starts first whose name is `program`, run over
/// the whole workspace at `/r`.
fn started(stage: &dyn Stage, program: &str) -> Option<Invocation> {
    let context = Context {
        root: PathBuf::from("/r"),
        target: PathBuf::from("/r/target"),
        cargo: "cargo".to_owned(),
        packages: Vec::new(),
        models: Vec::new(),
        node_projects: Vec::new(),
        pins: Vec::new(),
        home: "tools/xtask".to_owned(),
        change: Change::Unknown(String::new()),
        measured: None,
        reads: Reads::Unknown(String::new()),
    };
    let machine = Recording {
        started: Mutex::new(Vec::new()),
        clock: super::fixed_instant(),
    };
    let _ = stage.run(&context, &machine);
    let started = machine.started.lock().ok()?;
    started
        .iter()
        .find(|invocation| invocation.program == program)
        .cloned()
}

/// The lines of the job `kept`'s two listing steps, the base's then the
/// change's.
fn listing() -> Vec<Vec<&'static str>> {
    REQUIRED
        .iter()
        .filter(|(job, _)| *job == "kept")
        .flat_map(|(_, steps)| steps.iter())
        .filter(|step| step.name.starts_with("List the tests"))
        .map(|step| step.script.to_vec())
        .collect()
}

/// The words of a stated line: white space between them, single quotes
/// off, from `start` up to the first `)` or `>` that stands alone.
fn words(line: &str, start: &str) -> Vec<String> {
    line.split_once(start)
        .map_or("", |(_, rest)| rest)
        .split_whitespace()
        .take_while(|word| !word.starts_with(')') && !word.starts_with('>'))
        .map(|word| word.trim_end_matches(')').replace('\'', ""))
        .collect()
}

/// Returns the names `env -u` unsets, the names it sets with their values,
/// and the command after them.
fn env(words: &[String]) -> (Vec<String>, Vec<(String, String)>, Vec<String>) {
    let mut rest = words
        .iter()
        .skip(usize::from(words.first().is_some_and(|word| word == "env")));
    let (mut unset, mut set, mut command) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(word) = rest.next() {
        if word == "-u" {
            unset.extend(rest.next().cloned());
        } else if let Some((name, value)) = word.split_once('=').filter(|_| command.is_empty()) {
            set.push((name.to_owned(), value.trim_matches('"').to_owned()));
        } else {
            command.push(word.clone());
        }
    }
    (unset, set, command)
}

/// The job `kept` lists the Rust tests with the nextest stage's own command
/// line, at each side.
///
/// Scenario: the nextest stage run over the whole workspace at `/r` on a
/// machine that records what it starts, and the two listing steps of the
/// job `kept` as `REQUIRED` states them.
///
/// Expected behavior:
/// - each step has one line that runs `cargo nextest list`, the same in both;
/// - its command is the stage's, with `list` for `run`, `--message-format`
///   for `--cargo-message-format`, no `--tool-config-file`, and the
///   configuration's path from the root;
/// - it unsets each variable the stage starts nextest without.
#[test]
fn the_job_lists_rust_tests_with_the_nextest_stage_s_own_command_line() {
    let run = started(&Nextest, "cargo");
    let mut wanted: Vec<String> = Vec::new();
    let mut args = run.iter().flat_map(|run| run.args.iter());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "run" => wanted.push("list".to_owned()),
            "--cargo-message-format" => wanted.push("--message-format".to_owned()),
            "--tool-config-file" => {
                args.next();
            }
            other => wanted.push(other.trim_start_matches("/r/").to_owned()),
        }
    }
    let lines: Vec<Vec<String>> = listing()
        .iter()
        .map(|script| {
            script
                .iter()
                .filter(|line| line.contains("nextest list"))
                .flat_map(|line| words(line, ""))
                .collect()
        })
        .collect();

    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| *line == lines[0]), "{lines:?}");
    let (unset, set, command) = env(&lines[0]);
    assert_eq!(command.first().map(String::as_str), Some("cargo"));
    assert_eq!(command.get(1..).unwrap_or_default(), wanted.as_slice());
    assert_eq!(unset, run.map_or_else(Vec::new, |run| run.unset));
    assert_eq!(set, []);
}

/// The job `kept` collects each model's tests with the pytest stage's own
/// command line, at each side.
///
/// Scenario: the pytest stage of the model `models/m` run on a machine that
/// records what it starts, and the two listing steps of the job `kept`.
///
/// Expected behavior:
/// - each step has one line that runs `uv` in the model's folder, the same
///   in both;
/// - its command is the stage's, with `--collect-only` for `--junitxml` and
///   its report;
/// - it unsets each variable the stage starts pytest without, and sets each
///   it sets by name, `PYTHONDONTWRITEBYTECODE` to the stage's value.
#[test]
fn the_job_collects_each_model_with_the_pytest_stage_s_own_command_line() {
    let run = started(&Pytest::new("models/m"), "uv");
    let mut wanted = vec!["uv".to_owned()];
    let mut args = run.iter().flat_map(|run| run.args.iter());
    while let Some(arg) = args.next() {
        if arg == "--junitxml" {
            args.next();
            wanted.push("--collect-only".to_owned());
        } else {
            wanted.push(arg.clone());
        }
    }
    let lines: Vec<Vec<String>> = listing()
        .iter()
        .map(|script| {
            script
                .iter()
                .filter(|line| line.contains(" uv run "))
                .flat_map(|line| words(line, "(cd \"$model\" && "))
                .collect()
        })
        .collect();

    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| *line == lines[0]), "{lines:?}");
    let (unset, set, command) = env(&lines[0]);
    assert_eq!(command, wanted);
    assert_eq!(
        unset,
        run.as_ref().map_or_else(Vec::new, |run| run.unset.clone())
    );
    let names = |pairs: &[(String, String)]| -> Vec<String> {
        let mut names: Vec<String> = pairs.iter().map(|(name, _)| name.clone()).collect();
        names.sort();
        names
    };
    let stage = run.as_ref().map_or_else(Vec::new, |run| run.env.clone());
    assert_eq!(names(&set), names(&stage));
    assert_eq!(
        set.iter()
            .find(|(name, _)| name == "PYTHONDONTWRITEBYTECODE"),
        stage
            .iter()
            .find(|(name, _)| name == "PYTHONDONTWRITEBYTECODE")
    );
    assert_eq!(run.map(|run| run.cwd), Some(PathBuf::from("/r/models/m")));
}

/// Each listing step moves the checkout to its side before it records the
/// commit and lists, the base to the plan's base and the change to the
/// run's own commit.
///
/// Scenario: the two listing steps of the job `kept`, as `REQUIRED` states
/// them, each with its `env:`.
///
/// Expected behavior:
/// - the base's step opens with `git checkout --quiet --detach "$BASE"`,
///   and `BASE` is the plan's `against`;
/// - the change's opens with `git checkout --quiet --detach "$CHANGE"`, and
///   `CHANGE` is the run's `github.sha`;
/// - in each, the commit is recorded after the checkout and before nextest
///   lists.
#[test]
fn each_listing_step_moves_the_checkout_to_its_side_before_it_lists() {
    let steps: Vec<&Held> = REQUIRED
        .iter()
        .filter(|(job, _)| *job == "kept")
        .flat_map(|(_, steps)| steps.iter())
        .filter(|step| step.name.starts_with("List the tests"))
        .collect();
    let at = |script: &[&str], part: &str| script.iter().position(|line| line.contains(part));

    assert_eq!(
        steps
            .iter()
            .map(|step| (step.name, step.script.first().copied(), step.env.to_vec()))
            .collect::<Vec<_>>(),
        [
            (
                "List the tests at the base",
                Some("git checkout --quiet --detach \"$BASE\""),
                vec![("BASE", "${{ needs.plan.outputs.against }}")]
            ),
            (
                "List the tests in the change",
                Some("git checkout --quiet --detach \"$CHANGE\""),
                vec![("CHANGE", "${{ github.sha }}")]
            ),
        ]
    );
    for step in &steps {
        let (name, script) = (step.name, step.script);
        let (commit, listed) = (at(script, "git rev-parse HEAD"), at(script, "nextest list"));
        assert!(
            commit.is_some_and(|commit| commit > 0) && commit < listed,
            "{name}: {commit:?} {listed:?}"
        );
    }
}
