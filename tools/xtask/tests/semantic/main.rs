// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask semantic`, end to end through `xtask::run`, on a machine that
//! holds a tree of rules and cases in memory and answers `cargo metadata`,
//! git and a fake perch as each test says, recording what it was asked:
//! the form of the rules and cases (`form`), each rule judged over its cases
//! and a change judged by every rule (`judged`), a change's issues read
//! from an answer recorded in perch's own shapes (`scanned`), and the guards
//! on perch's key and on what perch answers (`key`). The tree's own
//! `.perch/` is held by `tree`, which reads the repository.

mod form;
mod judged;
mod key;
mod scanned;
mod tree;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use xtask::finding::Exit;
use xtask::system::{Invocation, Output, RunError, System};

/// The workspace's metadata, as `cargo metadata` prints it at `/r`.
const METADATA: &str = r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","dependencies":[],"targets":[],"metadata":{"pins":{}}}],"workspace_root":"/r","target_directory":"/r/target","version":1}"#;

/// The sentinel that stands for perch's key in every test.
const KEY: &str = "sentinel-key-4f1c9e";

/// The perch that the tier starts, as the machine sees its command line.
const PERCH: &str = "/r/.perch/node_modules/@lakeday/perch/bin/perch.mjs";

/// A machine of files, variables and answers in memory, which records each
/// program it is asked to run.
struct Machine {
    files: Mutex<BTreeMap<PathBuf, String>>,
    vars: BTreeMap<String, String>,
    answers: Vec<(String, Output)>,
    ran: Mutex<Vec<Invocation>>,
    clock: Instant,
}

impl Machine {
    /// Returns a machine that holds `files`, under `/r`, and perch installed
    /// at its pin, with no key.
    fn new(files: &[(&str, &str)]) -> Self {
        let mut held: BTreeMap<PathBuf, String> = files
            .iter()
            .map(|(path, text)| (Path::new("/r").join(path), (*text).to_owned()))
            .collect();
        held.entry(PathBuf::from("/r/.perch/package.json"))
            .or_insert_with(|| r#"{"dependencies":{"@lakeday/perch":"0.5.2"}}"#.to_owned());
        held.entry(PathBuf::from(
            "/r/.perch/node_modules/@lakeday/perch/package.json",
        ))
        .or_insert_with(|| r#"{"version":"0.5.2"}"#.to_owned());
        Self {
            files: Mutex::new(held),
            vars: BTreeMap::new(),
            answers: Vec::new(),
            ran: Mutex::new(Vec::new()),
            clock: fixed_instant(),
        }
    }

    /// Returns this machine with perch's key set to the sentinel.
    fn keyed(mut self) -> Self {
        self.vars.insert("PERCH_API_KEY".to_owned(), KEY.to_owned());
        self
    }

    /// Returns this machine with a file at `path`, under `/r`.
    fn with_file(self, path: &str, text: &str) -> Self {
        if let Ok(mut files) = self.files.lock() {
            files.insert(Path::new("/r").join(path), text.to_owned());
        }
        self
    }

    /// Returns this machine answering a program whose command line holds
    /// `needle` with `code`, `stdout` and `stderr`; the first answer that
    /// matches wins.
    fn answering(mut self, needle: &str, (code, stdout, stderr): (i32, &str, &str)) -> Self {
        self.answers.push((
            needle.to_owned(),
            Output {
                code: Some(code),
                signal: None,
                stdout: stdout.to_owned(),
                stderr: stderr.to_owned(),
            },
        ));
        self
    }

    /// Returns every program the machine ran, in order.
    fn ran(&self) -> Vec<Invocation> {
        self.ran.lock().map_or_default(|ran| ran.clone())
    }

    /// Returns the command lines of every run of perch, as the tool shows
    /// them.
    fn perch(&self) -> Vec<String> {
        self.ran()
            .iter()
            .filter(|invocation| invocation.args.first().map(String::as_str) == Some(PERCH))
            .map(|invocation| invocation.args.get(1..).unwrap_or_default().join(" "))
            .collect()
    }
}

impl System for Machine {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        if let Ok(mut ran) = self.ran.lock() {
            ran.push(invocation.clone());
        }
        let shown = format!("{} {}", invocation.program, invocation.args.join(" "));
        if shown.starts_with("cargo metadata") {
            return Ok(Output {
                code: Some(0),
                signal: None,
                stdout: METADATA.to_owned(),
                stderr: String::new(),
            });
        }
        let answer = self
            .answers
            .iter()
            .find(|(needle, _)| shown.contains(needle.as_str()))
            .map(|(_, output)| output.clone());
        Ok(answer.unwrap_or(Output {
            code: Some(0),
            signal: None,
            stdout: String::new(),
            stderr: String::new(),
        }))
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        self.files
            .lock()
            .ok()
            .and_then(|files| files.get(path).cloned())
            .ok_or_else(|| "No such file or directory (os error 2)".to_owned())
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        if let Ok(mut files) = self.files.lock() {
            files.remove(path);
        }
        Ok(())
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        if let Ok(mut files) = self.files.lock() {
            files.insert(path.to_path_buf(), text.to_owned());
        }
        Ok(())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        let files = self.files.lock().map_or_default(|files| files.clone());
        let mut entries: Vec<PathBuf> = files
            .keys()
            .filter_map(|path| {
                let rest = path.strip_prefix(directory).ok()?;
                let first = rest.components().next()?;
                Some(directory.join(first))
            })
            .collect();
        entries.sort();
        entries.dedup();
        entries
    }

    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    fn now(&self) -> Instant {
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
    /// The exit it earned.
    exit: Exit,
    /// Its lines on standard output.
    out: Vec<String>,
    /// Its lines on standard error.
    err: Vec<String>,
}

/// Runs `cargo xtask <line>` on `machine`.
fn run(line: &str, machine: &Machine) -> Run {
    let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let exit = xtask::run(&args, machine, &mut out, &mut err);
    let lines = |bytes: &[u8]| -> Vec<String> {
        String::from_utf8_lossy(bytes)
            .lines()
            .map(str::to_owned)
            .collect()
    };
    Run {
        exit,
        out: lines(&out),
        err: lines(&err),
    }
}

/// A rule file of one rule named `name`, which gates unless `gate` is
/// `false`.
fn rule(name: &str, gate: &str) -> String {
    format!(
        "- name: {name}\n  each: method\n  where: \"tools/**/*.rs\"\n  min: 70\n  gate: {gate}\n  ensure: A comment says why.\n"
    )
}

/// A case of `label`, whose unit is the function `name` of `src/a.rs`.
fn case(label: &str, name: &str) -> String {
    format!(
        "label = \"{label}\"\nfrom = \"written\"\nwhy = \"Planted.\"\nunit = \"tools/a.rs::{name}\"\n\n[[file]]\npath = \"tools/a.rs\"\ntext = '''\nfn {name}() {{}}\n'''\n"
    )
}

/// The tree of one rule `why` with two cases, a breach `bad` and a hold
/// `good`.
fn tree() -> Vec<(&'static str, String)> {
    vec![
        (".perch/rules/why.yaml", rule("why", "false")),
        (".perch/cases/why/bad.toml", case("breach", "bad")),
        (".perch/cases/why/good.toml", case("holds", "good")),
    ]
}

/// A machine holding `files` given as owned texts.
fn holding(files: &[(&'static str, String)]) -> Machine {
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    Machine::new(&borrowed)
}

/// What `perch check` prints for a unit: how many rules it asked, and the
/// rule `why` broken at `sure`, or nothing broken.
fn checked(asked: u64, broken: Option<f64>) -> String {
    let broken = broken.map_or_else(String::new, |sure| {
        format!(r#"{{"rule":"why","said":"A comment says why.","broken":{sure},"floor":0.7}}"#)
    });
    format!(
        r#"{{"path":"tools/a.rs","name":"f","line":1,"checked":{asked},"broken":[{broken}],"issues":null,"note":null,"clean":false}}"#
    )
}
