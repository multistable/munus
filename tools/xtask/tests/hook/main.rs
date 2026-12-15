// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask hook`, end to end through `xtask::run`, over the fake
//! machine of `verify`'s tests: no program starts, no file is touched, no
//! clock runs, and no session of an agent is started. Each event both
//! ways: the guard's refusals and what passes beside them (`shell`), every
//! command line the guides give (`corpus`), the stop's states (`stop`), the
//! start (`start`), what holds of every event (`host`), and the settings
//! that wire the three (`wiring`).
//!
//! [`Machine`] wraps that fake and gives what a hook asks beside it: a
//! payload on standard input, a clock that moves by what a program is said
//! to take, what was written, each program run to a deadline, a lock that
//! another holds, and the time a file was written. The session it stands
//! for is started in the workspace this test's tool was built from, since
//! the tool answers for no other.
//!
//! What git answers here is what git prints for the same calls; the payloads
//! are in the shape that Claude Code's published reference for hooks gives.

#[expect(
    dead_code,
    reason = "the fake machine serves several test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

#[path = "../land/pages.rs"]
mod pages;

mod corpus;
mod host;
mod reading;
mod shell;
mod start;
mod stop;
mod wiring;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde_json::json;
use xtask::args::hook::built;
use xtask::finding::Exit;
use xtask::system::{Ended, Invocation, Lock, Output, RunError, System};

use fake::{Answer, Fake, exits};

/// The commit at the head of the branch.
const HEAD: &str = "2222222222222222222222222222222222222222";

/// The id that git gives the content of the one changed file.
const BLOB: &str = "3333333333333333333333333333333333333333";

/// The path that every change of the stop's tests holds.
const CHANGED: &str = "crates/wire/src/lib.rs";

/// The folder the session started in: the workspace the tool was built from.
fn root() -> String {
    built::workspace().to_string_lossy().into_owned()
}

/// The fake machine, with what a hook asks beside it.
struct Machine {
    fake: Fake,
    input: String,
    taking: Vec<(String, Duration)>,
    passed: Mutex<Duration>,
    written: Mutex<Vec<(PathBuf, String)>>,
    bounded: Mutex<Vec<(String, Duration)>>,
    held: bool,
    times: Vec<(PathBuf, u64)>,
    nowhere: bool,
}

impl Machine {
    /// A session started in the tool's workspace, in git on the branch
    /// `wt/x`, whose change against `main` is `tracked`, as
    /// `git diff --name-status -z` prints it.
    fn on_branch(tracked: &str) -> Self {
        let fake = Fake::clean()
            .with_var("CLAUDE_PROJECT_DIR", &root())
            .in_git(tracked, "")
            .answering("git symbolic-ref", exits(0, "wt/x\n"))
            .answering("git rev-parse HEAD", exits(0, &format!("{HEAD}\n")))
            .answering("git hash-object", exits(0, &format!("{BLOB}\n")))
            .answering(
                "git remote get-url",
                exits(0, "git@github.com:multistable/munus.git\n"),
            )
            .with_file(
                &format!("{}/Cargo.toml", root()),
                include_str!("../../../../Cargo.toml"),
            );
        Self {
            fake,
            input: String::new(),
            taking: Vec::new(),
            passed: Mutex::default(),
            written: Mutex::default(),
            bounded: Mutex::default(),
            held: false,
            times: Vec::new(),
            nowhere: false,
        }
    }

    /// The same machine, with `input` on standard input.
    fn given(mut self, input: &str) -> Self {
        input.clone_into(&mut self.input);
        self
    }

    /// The same machine, answering `answer` to every command line holding `key`.
    fn answering(mut self, key: &str, answer: Answer) -> Self {
        self.fake = self.fake.answering(key, answer);
        self
    }

    /// The same machine, with a file at `path` from the checkout's root.
    fn with_file(mut self, path: &str, text: &str) -> Self {
        self.fake = self.fake.with_file(&format!("{}/{path}", root()), text);
        self
    }

    /// The same machine, with `name` set in the tool's environment.
    fn with_var(mut self, name: &str, value: &str) -> Self {
        self.fake = self.fake.with_var(name, value);
        self
    }

    /// The same machine, on which a program whose line holds `key` takes
    /// `seconds`.
    fn taking(mut self, key: &str, seconds: u64) -> Self {
        self.taking
            .push((key.to_owned(), Duration::from_secs(seconds)));
        self
    }

    /// The same machine, whose host gives no folder that its session
    /// started in.
    fn nowhere(mut self) -> Self {
        self.nowhere = true;
        self
    }

    /// The same machine, on which another program holds every lock.
    fn held(mut self) -> Self {
        self.held = true;
        self
    }

    /// The same machine, on which the file at `path` from the root was
    /// last written `seconds` after the epoch.
    fn written_at(mut self, path: &str, seconds: u64) -> Self {
        self.times
            .push((PathBuf::from(format!("{}/{path}", root())), seconds));
        self
    }

    /// What the tool wrote, each file from the root with its text.
    fn written(&self) -> Vec<(String, String)> {
        self.written.lock().map_or_else(
            |_| Vec::new(),
            |written| {
                written
                    .iter()
                    .map(|(path, text)| {
                        let from = path.strip_prefix(root()).unwrap_or(path);
                        (from.to_string_lossy().into_owned(), text.clone())
                    })
                    .collect()
            },
        )
    }

    /// Each program that was run to a deadline, with the seconds it was given.
    fn bounded(&self) -> Vec<(String, u64)> {
        self.bounded.lock().map_or_else(
            |_| Vec::new(),
            |bounded| {
                bounded
                    .iter()
                    .map(|(line, left)| (line.clone(), left.as_secs()))
                    .collect()
            },
        )
    }

    /// Every command line the machine was given, in order.
    fn started(&self) -> Vec<String> {
        self.fake.lines("")
    }
}

impl System for Machine {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        self.fake.run(invocation)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        let written = self.written.lock().ok().and_then(|written| {
            written
                .iter()
                .rev()
                .find(|(file, _)| file == path)
                .map(|(_, text)| text.clone())
        });
        written.map_or_else(|| self.fake.read(path), Ok)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        self.fake.remove(path)
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        if let Ok(mut written) = self.written.lock() {
            written.push((path.to_path_buf(), text.to_owned()));
        }
        Ok(())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        self.fake.list(directory)
    }

    fn var(&self, name: &str) -> Option<String> {
        if self.nowhere && name == "CLAUDE_PROJECT_DIR" {
            return None;
        }
        self.fake.var(name)
    }

    fn now(&self) -> Instant {
        self.fake.now() + self.passed.lock().map_or(Duration::ZERO, |passed| *passed)
    }

    fn input(&self) -> Result<String, String> {
        Ok(self.input.clone())
    }

    fn run_until(&self, invocation: &Invocation, deadline: Instant) -> Result<Ended, RunError> {
        let line = invocation.shown();
        let left = deadline.saturating_duration_since(self.now());
        if let Ok(mut bounded) = self.bounded.lock() {
            bounded.push((line.clone(), left));
        }
        let takes = self
            .taking
            .iter()
            .find(|(key, _)| line.contains(key.as_str()))
            .map_or(Duration::ZERO, |(_, takes)| *takes);
        if let Ok(mut passed) = self.passed.lock() {
            *passed += takes.min(left);
        }
        if takes > left {
            return Ok(Ended::Cut(Output::default()));
        }
        self.fake.run(invocation).map(Ended::Exited)
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        self.times
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, seconds)| SystemTime::UNIX_EPOCH + Duration::from_secs(*seconds))
    }

    fn lock(&self, _path: &Path) -> Result<Option<Lock>, String> {
        Ok((!self.held).then(Lock::default))
    }
}

/// Runs `cargo xtask hook <event> --host claude` on `machine`, holds that
/// it exits 0 with nothing on standard error, and returns what it printed.
fn hook(event: &str, machine: &Machine) -> Vec<String> {
    let args = ["hook", event, "--host", "claude"].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, machine, &mut out, &mut err);
    assert_eq!(exit, Exit::Clean, "{event}");
    assert_eq!(String::from_utf8_lossy(&err), "", "{event}");
    String::from_utf8_lossy(&out)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The payload of a shell command typed in `cwd`, as Claude Code sends it.
fn typed_in(command: &str, cwd: &str) -> String {
    json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "cwd": cwd,
    })
    .to_string()
}

/// The payload of a shell command typed in the checkout's root.
fn typed(command: &str) -> String {
    typed_in(command, &root())
}

/// Names whether a hook already continued the turn that stops.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// No hook continued it.
    First,
    /// A hook did, and its host says so.
    Continued,
}

/// The payload of a stop of `turn`, as Claude Code sends it.
fn stopping(turn: Turn) -> String {
    let again = turn == Turn::Continued;
    json!({"hook_event_name": "Stop", "stop_hook_active": again, "cwd": root()}).to_string()
}

/// The one line by which Claude Code is told to refuse a shell command.
fn denied(reason: &str) -> String {
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    })
    .to_string()
}

/// The one line by which Claude Code is told to continue the turn.
fn blocked(reason: &str) -> String {
    json!({"decision": "block", "reason": reason}).to_string()
}

/// The one line that Claude Code shows the person alone.
fn told(line: &str) -> String {
    json!({"systemMessage": line}).to_string()
}
