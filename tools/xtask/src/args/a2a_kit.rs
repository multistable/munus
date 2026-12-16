// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask a2a-kit`: A2A's conformance kit against the workspace's munus. It builds `munus`
//! and the tool `a2a-kit`, which fetches the kit at its pinned commit, held to its digest, and its
//! dependencies by its lock's hashes, into `<target>/xtask/a2a-kit`; then runs it, and holds its
//! result to `docs/a2a-kit.toml`, or writes it there. The kit is a third party's program: the run
//! needs the network, and CI runs it in a job of its own with no secret.

use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::cargo;
use crate::system::{Invocation, System};
use crate::Context;

/// The result's file, from the root.
pub const FILE: &str = "docs/a2a-kit.toml";

/// Runs the kit as `cargo xtask a2a-kit` says, writing the file where `write`; returns the lines
/// the tool printed, and what came of it.
#[must_use]
pub fn run(context: &Context, system: &dyn System, write: bool) -> (Vec<String>, Outcome) {
    let failed = |message: &str, fix: &str| {
        (Vec::new(), Outcome::failed(ToolFailure::new("a2a-kit", message, fix)))
    };
    let built = system.run(&cargo(context, &["build", "-p", "munus", "-p", "a2a-kit"]));
    if !built.as_ref().is_ok_and(|output| output.succeeded()) {
        return failed(
            "`cargo build -p munus -p a2a-kit` did not succeed.",
            "Run `cargo build -p munus -p a2a-kit` alone, and correct what stops it",
        );
    }
    let bin = context.target.join("debug");
    let folder = context.target.join("xtask").join("a2a-kit");
    let tool = bin.join("a2a-kit");
    let (tool, folder, munus) = (
        tool.to_string_lossy().into_owned(),
        folder.to_string_lossy().into_owned(),
        bin.join("munus").to_string_lossy().into_owned(),
    );
    let fetched = system.run(&Invocation::new(&tool, &["fetch", &folder], &context.root));
    match fetched {
        Ok(output) if output.succeeded() => {}
        Ok(output) => return failed(output.stderr.trim(), "Read the fetch's words: the kit's archive, its digest, or uv"),
        Err(_) => return failed("`a2a-kit fetch` did not start.", "Run `cargo build -p a2a-kit`"),
    }
    let word = if write { "write" } else { "run" };
    let ran = system.run(&Invocation::new(&tool, &[word, &munus, &folder, FILE], &context.root));
    match ran {
        Ok(output) => {
            let lines = output.stdout.lines().map(str::to_owned).collect();
            if output.succeeded() {
                (lines, Outcome::default())
            } else {
                let words = output.stderr.trim().trim_start_matches("a2a-kit: ").to_owned();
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
        Err(_) => failed("`a2a-kit run` did not start.", "Run `cargo build -p a2a-kit`"),
    }
}
