// SPDX-License-Identifier: Apache-2.0
//! The fake machine that every test of this binary runs on: it answers each
//! program from a table, reads files from a list, and lists two models.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use xtask::finding::Exit;
use xtask::system::{Invocation, Lock, Output, RunError, System};

#[path = "fake/changed.rs"]
pub mod changed;
#[path = "fake/chart.rs"]
pub mod chart;
#[path = "fake/copies.rs"]
pub mod copies;
#[path = "fake/release.rs"]
pub mod release;

/// What the fake machine answers to one program.
#[derive(Clone)]
pub enum Answer {
    Exits(i32, String, String),
    /// A signal ends it, having printed on standard error.
    Killed(i32, String),
    Missing,
}

/// What git prints outside a repository.
pub const NOT_A_REPOSITORY: &str =
    "fatal: not a git repository (or any of the parent directories): .git\n";

pub fn exits(code: i32, stdout: &str) -> Answer {
    Answer::Exits(code, stdout.to_owned(), String::new())
}

/// A machine that answers each program from a table, the first key that the
/// command line contains winning, and records every command line it was given.
pub struct Fake {
    pub answers: Vec<(String, Answer)>,
    pub files: Vec<(PathBuf, String)>,
    ran: Mutex<Vec<String>>,
    clock: Instant,
    /// The environment the tool was started with.
    vars: Vec<(String, String)>,
    /// Every program it was asked to start, whole.
    started: Mutex<Vec<Invocation>>,
    /// Answers given once each, in turn, before the table, to a command line holding the key.
    turns: Mutex<Vec<(String, Answer)>>,
    /// Answers given before the table to a command line holding the key that runs in the folder.
    within: Vec<(PathBuf, String, Answer)>,
    /// The copies of files it was asked for.
    copies: copies::Copies,
    /// The files it was asked to write or remove.
    changed: changed::Changed,
}

pub const MANIFEST: &str = "/r/tools/xtask/Cargo.toml";

/// What `cargo metadata --no-deps` prints of the tree: `xtask` alone, with
/// its library, its binary and its test binary, and `uv_pin` as `uv`'s pin
/// beside the others, Node's, pnpm's and Node's floor among them.
pub fn metadata(uv_pin: &str) -> String {
    format!(
        r#"{{"packages":[{{"name":"xtask","manifest_path":"{MANIFEST}","dependencies":[],"targets":[{{"name":"xtask","kind":["lib"]}},{{"name":"xtask","kind":["bin"]}},{{"name":"verify","kind":["test"]}}],"metadata":{{"pins":{{"ast-grep":"0.51.3","cargo-nextest":"0.9.152","uv":"{uv_pin}","reuse":"6.3.0","cargo-deny":"0.21.0","cargo-shear":"1.14.0","jscpd":"5.4.3","zizmor":"1.32.0","betterleaks":"1.10.0","helm":"4.3.3","node":"26.15.1","pnpm":"12.26.0","node-floor":"22.24.0"}}}}}}],"workspace_root":"/r","target_directory":"/r/target","version":1}}"#
    )
}

pub fn manifest(uv_pin: &str) -> String {
    format!(
        "[package]\nname = \"xtask\"\n\n[package.metadata.pins]\nast-grep = \"0.51.3\"\ncargo-nextest = \"0.9.152\"\nuv = \"{uv_pin}\"\nreuse = \"6.3.0\"\ncargo-deny = \"0.21.0\"\ncargo-shear = \"1.14.0\"\njscpd = \"5.4.3\"\nzizmor = \"1.32.0\"\nbetterleaks = \"1.10.0\"\nhelm = \"4.3.3\"\nnode = \"26.15.1\"\npnpm = \"12.26.0\"\nnode-floor = \"22.24.0\"\n"
    )
}

/// The root manifest and the map, as the tree holds them, which the map lint
/// reads.
pub const ROOT_MANIFEST: (&str, &str) = ("/r/Cargo.toml", include_str!("../../../../Cargo.toml"));
pub const MAP: (&str, &str) = (
    "/r/crates/map.toml",
    include_str!("../../../../crates/map.toml"),
);

/// The portal's manifest, as the tree holds it, which states no version of
/// Node or pnpm.
pub const SITE_MANIFEST: (&str, &str) = (
    "/r/site/package.json",
    include_str!("../../../../site/package.json"),
);

/// The hubs of the fake tree, each in the form the lints on hubs hold: the
/// root, and the members `tools`, `site` and `models` that the tree holds,
/// with the first doc line of `xtask`, which the tools' map takes.
pub const HUBS: [(&str, &str); 5] = [
    (
        "/r/AGENTS.md",
        "The fake tree.\n\n## Map\n\n<!-- begin generated map -->\n- [`models/`](models/AGENTS.md): the models.\n- [`site/`](site/AGENTS.md): the portal.\n- [`tools/`](tools/AGENTS.md): the tools.\n<!-- end generated map -->\n",
    ),
    (
        "/r/tools/AGENTS.md",
        "The tools.\n\n## Map\n\n<!-- begin generated map -->\n- `xtask/`: the tool.\n<!-- end generated map -->\n\n## Language\n\nIt owns no word.\n",
    ),
    ("/r/site/AGENTS.md", "The portal.\n"),
    (
        "/r/models/AGENTS.md",
        "The models.\n\n## Language\n\nIt owns no word.\n",
    ),
    ("/r/tools/xtask/src/lib.rs", "//! The tool.\n"),
];

/// The report that jscpd writes when it finds no clone, where the stage
/// `jscpd` reads it.
pub const JSCPD_REPORT: (&str, &str) = (
    "/r/target/xtask/jscpd/jscpd-report.json",
    r#"{"duplicates":[],"statistics":{}}"#,
);

/// The report of a model's suite that passed, with no case of its own: the
/// fake holds no test in the models' source.
pub const PYTEST_REPORT: &str = r#"<?xml version="1.0" encoding="utf-8"?><testsuites name="pytest tests"><testsuite name="pytest" errors="0" failures="0" skipped="0" tests="0" time="0.010"></testsuite></testsuites>"#;

/// The toolchain file, the compiler's one pin.
pub const TOOLCHAIN: &str = "/r/rust-toolchain.toml";

pub fn toolchain(channel: &str) -> String {
    format!(
        "# The compiler's pin.\n[toolchain]\nchannel = \"{channel}\"\ntargets = [\"wasm32v1-none\"]\n"
    )
}

/// The folder of the target's own crates, as the fake's `rustc` names it, and
/// one file in it: the target is installed.
pub const TARGET_LIBDIR: &str = "/sysroot/lib/rustlib/wasm32v1-none/lib";

/// The instant at which the fake's clock stands still. `Instant` has no other
/// constructor, and the value is never compared with the real time.
#[expect(
    clippy::disallowed_methods,
    reason = "read once, and the fake's clock never moves from it"
)]
fn fixed_instant() -> Instant {
    Instant::now()
}

impl Fake {
    /// A machine on which every tool is as pinned and finds nothing.
    pub fn clean() -> Self {
        let mut answers = vec![
            ("cargo metadata", exits(0, &metadata("0.13.6"))),
            // Outside a git repository, as `tree/` is: every stage runs.
            (
                "git rev-parse --show-toplevel",
                Answer::Exits(128, String::new(), NOT_A_REPOSITORY.to_owned()),
            ),
            (
                "rustc --version",
                exits(0, "rustc 1.100.0 (0ef1bc386 2026-11-09)\n"),
            ),
            (
                "nextest --version",
                exits(0, "cargo-nextest 0.9.152 (26ebeda79 2026-11-13)\n"),
            ),
            (
                "uv --version",
                exits(0, "uv 0.13.6 (329bf9448 2026-10-26)\n"),
            ),
            ("reuse --version", exits(0, "reuse, version 6.3.0\n")),
            ("ast-grep --version", exits(0, "ast-grep 0.51.3\n")),
            ("deny --version", exits(0, "cargo-deny 0.21.0\n")),
            ("shear --version", exits(0, "Version: 1.14.0\n\n")),
            ("jscpd --version", exits(0, "jscpd 5.4.3\n")),
            ("node --version", exits(0, "v26.15.1\n")),
            ("pnpm --version", exits(0, "12.26.0\n")),
            ("zizmor --version", exits(0, "zizmor 1.32.0\n")),
            ("betterleaks version", exits(0, "1.10.0\n")),
            // A model's suite that passes, and its last line of counts.
            ("uv run --locked pytest", exits(0, "1 passed in 0.01s\n")),
            (
                "--print target-libdir",
                exits(0, &format!("{TARGET_LIBDIR}\n")),
            ),
        ];
        answers.extend(release::answers().into_iter().chain(chart::answers()));
        // Anything else succeeds and prints nothing; it stays last.
        answers.push(("", exits(0, "")));
        Self {
            answers: answers
                .into_iter()
                .map(|(key, answer)| (key.to_owned(), answer))
                .collect(),
            files: [
                (PathBuf::from(MANIFEST), manifest("0.13.6")),
                (PathBuf::from(TOOLCHAIN), toolchain("1.100.0")),
                (PathBuf::from(ROOT_MANIFEST.0), ROOT_MANIFEST.1.to_owned()),
                (PathBuf::from(MAP.0), MAP.1.to_owned()),
                (PathBuf::from(SITE_MANIFEST.0), SITE_MANIFEST.1.to_owned()),
                (PathBuf::from(JSCPD_REPORT.0), JSCPD_REPORT.1.to_owned()),
                (PathBuf::from(chart::VALUES.0), chart::VALUES.1.to_owned()),
                (
                    PathBuf::from(release::RELEASE_HOME.0),
                    release::RELEASE_HOME.1.to_owned(),
                ),
                // The report a model's suite writes when it passes.
                (
                    PathBuf::from("/r/target/xtask/pytest/models-reference.xml"),
                    PYTEST_REPORT.to_owned(),
                ),
                (
                    PathBuf::from("/r/target/xtask/pytest/models-rebuild-1.xml"),
                    PYTEST_REPORT.to_owned(),
                ),
                (
                    PathBuf::from(format!("{TARGET_LIBDIR}/libcore.rlib")),
                    String::new(),
                ),
            ]
            .into_iter()
            .chain(
                HUBS.iter()
                    .map(|(path, text)| (PathBuf::from(path), (*text).to_owned())),
            )
            .collect(),
            ran: Mutex::new(Vec::new()),
            clock: fixed_instant(),
            vars: Vec::new(),
            started: Mutex::new(Vec::new()),
            turns: Mutex::new(Vec::new()),
            within: Vec::new(),
            copies: copies::Copies::default(),
            changed: changed::Changed::default(),
        }
    }

    /// The same machine, answering `answer` to every command line holding `key`.
    pub fn answering(mut self, key: &str, answer: Answer) -> Self {
        self.answers.insert(0, (key.to_owned(), answer));
        self
    }

    /// The same machine, answering each of `answers` once, in turn, to a command line holding
    /// `key`, and then as its table says.
    pub fn answering_in_turn(self, key: &str, answers: Vec<Answer>) -> Self {
        if let Ok(mut turns) = self.turns.lock() {
            turns.extend(answers.into_iter().map(|answer| (key.to_owned(), answer)));
        }
        self
    }

    /// The same machine, answering `answer` to every command line holding `key` that runs in
    /// `folder`.
    pub fn answering_within(mut self, folder: &str, key: &str, answer: Answer) -> Self {
        self.within
            .push((PathBuf::from(folder), key.to_owned(), answer));
        self
    }

    /// The folder each program whose command line holds `key` ran in, in order.
    pub fn folders(&self, key: &str) -> Vec<PathBuf> {
        self.started.lock().map_or_else(
            |_| Vec::new(),
            |started| {
                (started.iter())
                    .filter(|invocation| invocation.shown().contains(key))
                    .map(|invocation| invocation.cwd.clone())
                    .collect()
            },
        )
    }

    pub fn with_file(mut self, path: &str, text: &str) -> Self {
        self.files.insert(0, (PathBuf::from(path), text.to_owned()));
        self
    }

    /// The same machine inside a git repository on `main`, whose change
    /// against `main` is `tracked` (`git diff --name-status -z`) and whose
    /// untracked files are `untracked` (`git ls-files -z`).
    pub fn in_git(self, tracked: &str, untracked: &str) -> Self {
        self.answering("git rev-parse --show-toplevel", exits(0, "/r\n"))
            .answering("quiet origin/main", exits(1, ""))
            .answering("quiet main", exits(0, "0123456789abcdef0123\n"))
            .answering("git merge-base", exits(0, "0123456789abcdef0123\n"))
            .answering("git diff --name-status", exits(0, tracked))
            .answering("git ls-files", exits(0, untracked))
    }

    pub fn ran(&self, key: &str) -> bool {
        self.ran
            .lock()
            .is_ok_and(|ran| ran.iter().any(|line| line.contains(key)))
    }

    /// The same machine, with `name` set to `value` in the environment the
    /// tool is started with.
    pub fn with_var(mut self, name: &str, value: &str) -> Self {
        self.vars.push((name.to_owned(), value.to_owned()));
        self
    }

    /// What each program whose command line holds `key` found `name` set to
    /// in its environment, in the order they were started: what its
    /// invocation set, else nothing when its invocation took the variable
    /// away, else what the tool's own environment holds.
    pub fn found(&self, key: &str, name: &str) -> Vec<Option<String>> {
        self.started.lock().map_or_else(
            |_| Vec::new(),
            |started| {
                started
                    .iter()
                    .filter(|invocation| invocation.shown().contains(key))
                    .map(|invocation| {
                        let set = invocation.env.iter().rev().find(|(set, _)| set == name);
                        match set {
                            Some((_, value)) => Some(value.clone()),
                            None if invocation.unset.iter().any(|unset| unset == name) => None,
                            None => self.var(name),
                        }
                    })
                    .collect()
            },
        )
    }

    /// Every program it was asked to start whose path holds `key`, as the
    /// invocation named it, in order: a command line names it without its
    /// folder.
    pub fn programs(&self, key: &str) -> Vec<String> {
        self.started.lock().map_or_else(
            |_| Vec::new(),
            |started| {
                (started.iter())
                    .filter(|invocation| invocation.program.contains(key))
                    .map(|invocation| invocation.program.clone())
                    .collect()
            },
        )
    }

    /// Every command line it was given that holds `key`.
    pub fn lines(&self, key: &str) -> Vec<String> {
        self.ran.lock().map_or_else(
            |_| Vec::new(),
            |ran| {
                ran.iter()
                    .filter(|line| line.contains(key))
                    .cloned()
                    .collect()
            },
        )
    }
}

impl System for Fake {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let line = invocation.shown();
        if let Ok(mut ran) = self.ran.lock() {
            ran.push(line.clone());
        }
        if let Ok(mut started) = self.started.lock() {
            started.push(invocation.clone());
        }
        let turn = self.turns.lock().ok().and_then(|mut turns| {
            let at = turns
                .iter()
                .position(|(key, _)| line.contains(key.as_str()))?;
            Some(turns.remove(at).1)
        });
        let within = || {
            (self.within.iter())
                .find(|(folder, key, _)| *folder == invocation.cwd && line.contains(key.as_str()))
                .map(|(_, _, answer)| answer.clone())
        };
        let answer = turn.or_else(within).or_else(|| {
            self.answers
                .iter()
                .find(|(key, _)| line.contains(key.as_str()))
                .map(|(_, answer)| answer.clone())
        });
        match answer {
            Some(Answer::Exits(code, stdout, stderr)) => Ok(Output {
                code: Some(code),
                signal: None,
                stdout,
                stderr,
            }),
            Some(Answer::Killed(signal, stderr)) => Ok(Output {
                code: None,
                signal: Some(signal),
                stdout: String::new(),
                stderr,
            }),
            Some(Answer::Missing) | None => Err(RunError::NotFound),
        }
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        self.files
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, text)| text.clone())
            .ok_or_else(|| "No such file or directory".to_owned())
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        let ran = self.ran.lock().map_or(0, |ran| ran.len());
        self.changed.remove(path, ran);
        Ok(())
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        self.changed.write(path, text);
        Ok(())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = self
            .files
            .iter()
            .filter_map(|(file, _)| {
                let rest = file.strip_prefix(directory).ok()?;
                let first = rest.components().next()?;
                Some(directory.join(first))
            })
            .collect();
        entries.extend(models(directory));
        entries.sort();
        entries.dedup();
        entries
    }

    fn copy(&self, _root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
        self.copies.ask(files, folder)
    }

    fn var(&self, name: &str) -> Option<String> {
        self.vars
            .iter()
            .rev()
            .find(|(var, _)| var == name)
            .map(|(_, value)| value.clone())
    }

    fn make_folder(&self, folder: &Path) -> Result<(), String> {
        let ran = self.ran.lock().map_or(0, |ran| ran.len());
        self.changed.make(folder, ran);
        Ok(())
    }

    fn now(&self) -> Instant {
        self.clock
    }

    fn names(&self) -> Vec<String> {
        self.vars.iter().map(|(name, _)| name.clone()).collect()
    }
}

/// The folders of the models, and the project file of two of them.
fn models(directory: &Path) -> Vec<PathBuf> {
    match directory.to_str() {
        Some("/r/models") => vec![
            PathBuf::from("/r/models/notes"),
            PathBuf::from("/r/models/rebuild-1"),
            PathBuf::from("/r/models/reference"),
        ],
        Some("/r/models/reference") => {
            vec![PathBuf::from("/r/models/reference/pyproject.toml")]
        }
        Some("/r/models/rebuild-1") => {
            vec![PathBuf::from("/r/models/rebuild-1/pyproject.toml")]
        }
        _ => Vec::new(),
    }
}

/// What one run printed, and how it ended.
pub struct Run {
    pub exit: Exit,
    pub out: Vec<String>,
    pub err: Vec<String>,
}

pub fn run(line: &str, fake: &Fake) -> Run {
    let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, fake, &mut out, &mut err);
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

/// The start of a finding's line, up to the line number: `[ID] path:line`.
pub fn heads(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| line.split_once(": ").map(|(head, _)| head.to_owned()))
        .collect()
}

pub fn tool_lines(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("tool `"))
        .collect()
}
