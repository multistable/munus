// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask a2a-kit`: A2A's conformance kit against the workspace's munus. The tool `a2a-kit`
//! fetches the kit at its pinned commit, held to its digest, into `<target>/xtask/a2a-kit`, and
//! installs and runs it in containers alone, against a munus built in one; then holds its result
//! to `docs/a2a-kit.toml`, or writes it there. The kit is a third party's program: with no
//! container runtime the run is refused, on a laptop and in CI alike.

use crate::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::cargo;
use crate::system::System;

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
pub fn run(context: &Context, system: &dyn System, file: File) -> (Vec<String>, Outcome) {
    let failed = |message: &str, fix: &str| {
        (
            Vec::new(),
            Outcome::failed(ToolFailure::new("a2a-kit", message, fix)),
        )
    };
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
    let ran = system.run(&tool(&[word, &repo, &folder, FILE]));
    match ran {
        Ok(output) => {
            let lines = output.stdout.lines().map(str::to_owned).collect();
            if output.succeeded() {
                (lines, Outcome::default())
            } else {
                let words = output
                    .stderr
                    .trim()
                    .trim_start_matches("a2a-kit: ")
                    .to_owned();
                (
                    lines,
                    Outcome::failed(ToolFailure::new(
                        "a2a-kit",
                        &words,
                        "Read the words above: no container runtime is yours to install; a word `fail` is munus's to mend; a result that is only new is `cargo xtask a2a-kit --write`, its diff judged in the pull request",
                    )),
                )
            }
        }
        Err(_) => failed(
            "`a2a-kit run` did not start.",
            "Run `cargo build -p a2a-kit`",
        ),
    }
}
