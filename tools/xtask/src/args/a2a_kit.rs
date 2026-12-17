// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask a2a-kit`: A2A's conformance kit against the workspace's munus. The tool `a2a-kit`
//! fetches the kit at its pinned commit, held to its digest, into `<target>/xtask/a2a-kit`, and
//! installs and runs it in containers alone, against a munus built in one; then holds its result
//! to `docs/a2a-kit.toml`, or writes it there. The kit is a third party's program: with no
//! container runtime the run is refused, on a laptop and in CI alike.

use crate::Context;
use crate::finding::{Code, Finding, Outcome, ToolFailure};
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
pub fn run(
    context: &Context,
    system: &dyn System,
    file: File,
    munus: Option<&str>,
) -> (Vec<String>, Outcome) {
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
    let mut words = vec![word, repo.as_str(), folder.as_str(), FILE];
    if let Some(munus) = munus {
        words.extend(["--munus", munus]);
    }
    let ran = system.run(&tool(&words));
    match ran {
        Ok(output) => {
            let lines = output.stdout.lines().map(str::to_owned).collect();
            if output.succeeded() {
                (lines, Outcome::default())
            } else {
                // The tool's own words are its last line; the kit's lines stand above them.
                let words = (output.stderr.lines().rev())
                    .find_map(|line| line.strip_prefix("a2a-kit: "))
                    .unwrap_or_else(|| output.stderr.trim())
                    .to_owned();
                let outcome = judged(&words);
                (lines, outcome)
            }
        }
        Err(_) => failed(
            "`a2a-kit run` did not start.",
            "Run `cargo build -p a2a-kit`",
        ),
    }
}

/// Returns what came of a run of the kit that ended with `words`, its last line: a tool's failure
/// and a run with no result are the tool's to report, and anything else is a finding of munus's,
/// at the result's file.
fn judged(words: &str) -> Outcome {
    // A tool's failure, and a run with no result, are the tool's; a word `fail`, or a
    // result apart from the file, is a finding of munus's, at the file.
    if words.starts_with("a tool failed, not munus:") {
        Outcome::failed(ToolFailure::new(
            "a2a-kit",
            words,
            "A tool failed, not munus: a registry, the kit's archive or the package index. Run it again once that tool answers; nothing of munus is to mend",
        ))
    } else if words.starts_with("the run has no result:") {
        Outcome::failed(ToolFailure::new(
            "a2a-kit",
            words,
            "Run `cargo xtask a2a-kit` again: a slow machine skips what a quick one runs, and the run says nothing of munus",
        ))
    } else if words.starts_with("the kit runs only in a container") {
        Outcome::failed(ToolFailure::new(
            "a2a-kit",
            words,
            "Install a container runtime that answers to `docker`, and run it again",
        ))
    } else {
        Outcome::found(vec![Finding::new(
            Code::foreign("a2a-kit"),
            FILE,
            1,
            words,
            "A word `fail` is munus's to mend; a result that is only new is `cargo xtask a2a-kit --write`, its diff judged in the pull request",
        )])
    }
}

#[cfg(test)]
mod tests {
    use super::judged;

    /// A failed tool and a run with no result are the tool's, and a word `fail` is a finding.
    ///
    /// Scenario: the last words of a registry's failure, of a run with no result, of no container
    /// runtime, and of a word `fail`.
    ///
    /// Expected behavior:
    /// - the first three are failed tools, with no finding;
    /// - the last is one finding at `docs/a2a-kit.toml`, and no failed tool.
    #[test]
    fn a_failed_tool_is_the_tool_s_and_a_fail_is_a_finding() {
        for words in [
            "a tool failed, not munus: the pull of `x`: refused",
            "the run has no result: the kit skipped 1 case(s)",
            "the kit runs only in a container, and no container runtime answers",
        ] {
            let outcome = judged(words);
            assert_eq!(
                (outcome.findings.len(), outcome.failures.len()),
                (0, 1),
                "{words}"
            );
        }
        let outcome = judged("1 failed: CORE-SEND-001 jsonrpc: the kit's test failed");
        assert_eq!((outcome.findings.len(), outcome.failures.len()), (1, 0));
        assert_eq!(outcome.findings[0].path, "docs/a2a-kit.toml");
    }
}
