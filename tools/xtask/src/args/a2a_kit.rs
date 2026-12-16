// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask a2a-kit`: A2A's conformance kit against the workspace's munus. It builds `munus`
//! and the tool `a2a-kit`, which fetches the kit at its pinned commit, held to its digest, and its
//! dependencies by its lock's hashes, into `<target>/xtask/a2a-kit`; then runs it, and holds its
//! result to `docs/a2a-kit.toml`, or writes it there. The kit is a third party's program: the run
//! needs the network, and CI runs it in a job of its own with no secret.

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
    let built = system.run(&cargo(context, &["build", "-p", "munus"]));
    if !built.as_ref().is_ok_and(crate::system::Output::succeeded) {
        return failed(
            "`cargo build -p munus` did not succeed.",
            "Run `cargo build -p munus` alone, and correct what stops it",
        );
    }
    let bin = context.target.join("debug");
    let folder = context.target.join("xtask").join("a2a-kit");
    let (folder, munus) = (
        folder.to_string_lossy().into_owned(),
        bin.join("munus").to_string_lossy().into_owned(),
    );
    let tool = |words: &[&str]| {
        let mut args = vec!["run", "--locked", "--quiet", "-p", "a2a-kit", "--"];
        args.extend_from_slice(words);
        cargo(context, &args)
    };
    let fetched = system.run(&tool(&["fetch", &folder]));
    match fetched {
        Ok(output) if output.succeeded() => {}
        Ok(output) => {
            return failed(
                output.stderr.trim(),
                "Read the fetch's words: the kit's archive, its digest, or uv",
            );
        }
        Err(_) => {
            return failed(
                "`a2a-kit fetch` did not start.",
                "Run `cargo build -p a2a-kit`",
            );
        }
    }
    let word = match file {
        File::Write => "write",
        File::Hold => "run",
    };
    let ran = system.run(&tool(&[word, &munus, &folder, FILE]));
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
                        "Read the table above: a word `fail` is munus's to mend; a result that is only new is `cargo xtask a2a-kit --write`, its diff judged in the pull request",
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
