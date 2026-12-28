// SPDX-License-Identifier: Apache-2.0
//! What tells that a stage could not reach its far side, a package index or
//! a registry, from a tool that failed: a closed list of the lines that a
//! program prints there and nowhere else (`LISTED`), and for pnpm its own
//! codes, which [`crate::stages::pnpm`] reads. It fails closed: a tool that
//! ends in any other way failed.
//!
//! The words count only where the program itself says them, on a line of
//! their own. A tool that quotes them from a file of the change, as `reuse`
//! does a bad value of `REUSE.toml` and cargo a bad line of a manifest,
//! prints them inside a line that opens otherwise, and failed; only a name
//! that itself holds a line break can put them on a line of their own.
//!
//! No exit tells the two apart, since `uvx` ends with 1 there and `reuse`
//! ends with 1 at a finding. The words can be those of a fault of the change
//! too, where it names what no far side holds, such as a version that does
//! not exist: offline, no program can tell the two. So a run with such a
//! stage is never clean, and CI, which has its network, judges it.

use serde_json::Value;

use crate::finding::{Asker, ToolFailure};
use crate::system::{Invocation, Output};

/// What to do where a stage needs the network that it did not have.
pub const AGAIN: &str = "Run `cargo xtask verify --fast` again with the network";

/// What to do where a crate is not on the machine: the stages that ask cargo
/// for one always tell it to work offline, so the network alone does not give
/// it to them.
const FETCH: &str =
    "Run `cargo fetch --locked` with the network, then `cargo xtask verify --fast` again";

/// Cargo's words where a crate that the lockfile names is not on the machine.
const CARGO: Line = Line::Is("attempting to make an HTTP request, but --offline was specified");

/// Names a line that a program prints, without the white space around it.
#[derive(Clone, Copy)]
enum Line {
    /// It opens with these words, and goes on with what differs by run.
    Opens(&'static str),
    /// It is these words, whole.
    Is(&'static str),
}

impl Line {
    /// Returns its words.
    const fn words(self) -> &'static str {
        match self {
            Self::Opens(words) | Self::Is(words) => words,
        }
    }

    /// Returns whether `printed` is this line.
    fn matches(self, printed: &str) -> bool {
        match self {
            Self::Opens(words) => printed.starts_with(words),
            Self::Is(words) => printed == words,
        }
    }
}

/// Holds one entry of the list.
struct Listed {
    /// The tool, by the name its stage gives it.
    tool: &'static str,
    /// The lines, each of which it prints on standard error.
    lines: &'static [Line],
    /// What to do.
    fix: &'static str,
}

/// Every tool that says so, and its lines: uv's in three forms, where it runs
/// under its offline switch, which no stage gives it, where no connection is
/// made and it does not try again, and where none is made each time it tries,
/// as it does by default; and cargo's in the two stages that ask it for every
/// crate of the lockfile, another platform's too.
const LISTED: [Listed; 5] = [
    Listed {
        tool: "reuse",
        lines: &[Line::Opens(
            "hint: Packages were unavailable because the network was disabled",
        )],
        fix: AGAIN,
    },
    Listed {
        tool: "reuse",
        lines: &[
            Line::Opens("error: Failed to fetch"),
            Line::Is("cause: client error (Connect)"),
        ],
        fix: AGAIN,
    },
    Listed {
        tool: "reuse",
        lines: &[
            Line::Opens("cause: Failed to fetch"),
            Line::Is("cause: client error (Connect)"),
        ],
        fix: AGAIN,
    },
    Listed {
        tool: "cargo-deny",
        lines: &[CARGO],
        fix: FETCH,
    },
    Listed {
        tool: "cargo-shear",
        lines: &[CARGO],
        fix: FETCH,
    },
];

/// Returns the stage that ran `tool` as one that could not reach its far
/// side, where `output` holds every line of an entry of the list; `None`
/// where it failed.
#[must_use]
pub fn read(tool: &str, invocation: &Invocation, output: &Output) -> Option<ToolFailure> {
    let printed = printed(&output.stderr);
    let listed = LISTED.iter().find(|listed| {
        listed.tool == tool
            && (listed.lines.iter()).all(|line| printed.iter().any(|said| line.matches(said)))
    })?;
    let words: Vec<&str> = listed.lines.iter().map(|line| line.words()).collect();
    Some(said(tool, invocation, &words, listed.fix))
}

/// Returns the lines of `stderr`, each without the white space around it. A
/// line that holds an error of cargo-deny's log, which quotes what cargo
/// printed, counts as the lines of its message.
fn printed(stderr: &str) -> Vec<String> {
    let mut printed = Vec::new();
    for line in stderr.lines() {
        let message = logged(line);
        let text = message.as_deref().unwrap_or(line);
        printed.extend(text.lines().map(|line| line.trim().to_owned()));
    }
    printed
}

/// The message of the error that `line` holds, where it is one of
/// cargo-deny's log in JSON. Its diagnostics are no log: they quote the policy.
fn logged(line: &str) -> Option<String> {
    let entry: Value = serde_json::from_str(line).ok()?;
    let text = |at: &str| entry.pointer(at).and_then(Value::as_str);
    (text("/type") == Some("log") && text("/fields/level") == Some("ERROR"))
        .then(|| text("/fields/message").map(str::to_owned))?
}

/// Returns the stage that ran `tool` as one that could not reach its far
/// side, since the program of `invocation` says `words`, with `fix` as what to
/// do. The run puts the stage's name in place of the tool's.
#[must_use]
pub fn said(tool: &str, invocation: &Invocation, words: &[&str], fix: &str) -> ToolFailure {
    let words: Vec<String> = words.iter().map(|words| format!("\"{words}\"")).collect();
    ToolFailure::unreached(
        Asker::Stage,
        tool,
        &format!(
            "`{}` says {}. Nothing it checks was judged",
            invocation.shown(),
            words.join(" and ")
        ),
        fix,
    )
}
