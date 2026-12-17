// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask a2a-kit`: A2A's conformance kit against the workspace's munus. The tool `a2a-kit`
//! fetches the kit at its pinned commit, held to its digest, into `<target>/xtask/a2a-kit`, and
//! installs and runs it in containers alone, against a munus built in one; then holds its result
//! to `docs/a2a-kit.toml`, or writes it there. The kit is a third party's program: with no
//! container runtime the run is refused, on a laptop and in CI alike.

use crate::Context;
use crate::finding::{Code, FIX, Finding, Outcome, ToolFailure};
use crate::stage::tool::cargo;
use crate::system::{Output, System};

/// The result's file, from the root.
pub const FILE: &str = "docs/a2a-kit.toml";

/// What a run does with the result's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    /// Holds the run's result to it.
    Hold,
    /// Writes it from the run's result: `--write`.
    Write,
}

/// Runs the kit as `cargo xtask a2a-kit` says, doing with the file as `file` says; returns the lines
/// the tool printed, and what came of it.
#[must_use]
pub fn run(
    context: &Context,
    system: &dyn System,
    file: File,
    munus: Option<&str>,
) -> (Vec<String>, Outcome) {
    let folder = context.target.join("xtask").join("a2a-kit");
    let (folder, repo) = (
        folder.to_string_lossy().into_owned(),
        context.root.to_string_lossy().into_owned(),
    );
    let tool = |words: &[&str]| {
        let mut args = vec!["run", "--locked", "--quiet", "-p", "a2a-kit", "--"];
        args.extend_from_slice(words);
        cargo(context, &args)
    };
    let word = match file {
        File::Write => "write",
        File::Hold => "run",
    };
    let mut words = vec![word, repo.as_str(), folder.as_str(), FILE];
    if let Some(munus) = munus {
        words.extend(["--munus", munus]);
    }
    match system.run(&tool(&words)) {
        Ok(output) => {
            // A clean run's lines are its result's; any other's are read for why, the kit's own,
            // cargo's and Docker's among them, which the tool passes on to its standard error.
            let passed_on = if output.succeeded() {
                ""
            } else {
                output.stderr.as_str()
            };
            let lines = passed_on.lines().chain(output.stdout.lines());
            (lines.map(str::to_owned).collect(), judged(&output))
        }
        Err(error) => (
            Vec::new(),
            Outcome::failed(ToolFailure::new(
                "a2a-kit",
                &error.sentence("cargo"),
                "Install the toolchain that `rust-toolchain.toml` names, and run it again",
            )),
        ),
    }
}

/// Returns what came of a run of the tool that left `output`: by its exit, nothing where it is
/// clean, a finding at the result's file for 1, and a failed tool for any other, each with the
/// words and the fix of the tool's last line. A tool that wrote no such line, as one that did not
/// compile or that a signal ended, failed, with that signal and what it last said.
fn judged(output: &Output) -> Outcome {
    if output.succeeded() {
        return Outcome::default();
    }
    let said = (output.stderr.lines().rev())
        .find_map(|line| line.strip_prefix("a2a-kit: ")?.split_once(FIX));
    match (said, output.code) {
        (Some((what, fix)), Some(1)) => Outcome::found(vec![Finding::new(
            Code::foreign("a2a-kit"),
            FILE,
            1,
            what,
            fix,
        )]),
        (Some((what, fix)), _) => Outcome::failed(ToolFailure::new("a2a-kit", what, fix)),
        (None, _) => {
            let (how, fix) = output.signal.map_or_else(
                || {
                    (
                        "It did not say how it ended".to_owned(),
                        "Read its lines above, and mend what stopped it: a compile error is the change's",
                    )
                },
                |signal| {
                    (
                        format!("The signal {signal} ended it before it said how it ended"),
                        "Run it again: a signal comes from whoever stopped it, or from a machine that ran out of memory",
                    )
                },
            );
            let last = output.last_words();
            let what = if last.is_empty() {
                how
            } else {
                format!("{how}: {last}")
            };
            Outcome::failed(ToolFailure::new("a2a-kit", &what, fix))
        }
    }
}
