// SPDX-License-Identifier: Apache-2.0
//! One TypeScript member's tests, run by Node's own test runner, read back from the `JUnit`
//! report it writes.
//!
//! The stage runs when the change touches a file under the member's folder, or under `crates/`,
//! whose program its tests call, as a client's suite in Python is run
//! ([`program::runs_the_program`]); its report is kept under the target directory.
//!
//! Node is started with the stage's own arguments alone, never a script of the member's
//! `package.json`, and without the variables of [`UNSET`], so that no variable of the caller's
//! chooses what it runs; a file that holds a test marked `only` fails. A case the run skipped or
//! left to do is a finding, as a failed one is: the run holds no result of it; and so is a test of
//! the source that the report holds no case of ([`held`]).

pub mod held;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::junit::{self, Failed, Skipped};
use crate::stage::tool::Tool;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::suites::program;
use crate::system::{Invocation, System};

/// The variables that would add options to every run of Node, `--test-only` among them, or
/// make its runner report as another runner's child, which the stage starts it without.
pub const UNSET: [&str; 2] = ["NODE_OPTIONS", "NODE_TEST_CONTEXT"];

/// The member's test files, as Node's runner expands the pattern itself.
pub const TESTS: &str = "tests/*.test.ts";

/// How long a case may run before Node ends it, in milliseconds: nextest's end of a hang. A case
/// past the allowance of `TEST-027` is not ended by Node, but timed again alone.
const HANG: u32 = 60_000;

/// What to do when Node is missing.
const INSTALL: &str = "Install the Node that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names, and put it on `PATH`; `cargo xtask doctor` shows the version.";

/// One TypeScript member's tests.
#[derive(Clone, Debug)]
pub struct Node {
    /// The member's folder, from the root, such as `sdk/typescript`.
    project: String,
}

impl Node {
    /// Returns the stage that runs the tests of the member in `project`.
    #[must_use]
    pub fn new(project: &str) -> Self {
        Self {
            project: project.to_owned(),
        }
    }

    fn key(&self) -> String {
        self.project.replace('/', "-")
    }

    /// The command that runs the suite, its report written to `report`.
    fn invocation(&self, context: &Context, report: &str) -> Invocation {
        let invocation = Invocation::new(
            "node",
            &[
                "--test",
                "--test-forbid-only",
                &format!("--test-timeout={HANG}"),
                "--test-reporter=junit",
                &format!("--test-reporter-destination={report}"),
                TESTS,
            ],
            &context.root.join(&self.project),
        );
        UNSET
            .iter()
            .fold(invocation, |invocation, name| invocation.without_env(name))
    }
}

impl Node {
    /// Returns the finding for one failed case: at the line of its file where it threw, else at
    /// its file's first line, as for a file that failed to load, else at the member's
    /// `package.json`.
    #[must_use]
    pub fn finding(&self, context: &Context, case: &Failed) -> Finding {
        let file = case.file.as_deref();
        let line = file.and_then(|file| thrown(&case.text, file)).unwrap_or(1);
        let path = file.map_or_else(
            || format!("{}/package.json", self.project),
            |file| relative(file, &context.root),
        );
        let said = said(&case.message);
        let message = if said.is_empty() {
            format!("The test `{}` failed.", case.name)
        } else {
            format!("The test `{}` failed: {said}", case.name)
        };
        let target = path
            .strip_prefix(&format!("{}/", self.project))
            .filter(|_| file.is_some())
            .unwrap_or(TESTS);
        let fix = format!(
            "Run `node --test {target}` in `{}` to read its output, and correct the test or the code.",
            self.project
        );
        Finding::new(Staged::Node, &path, line, &message, &fix)
    }
}

impl Node {
    /// Returns the finding for one case the run skipped or left to do: at its file's first line,
    /// since Node's report names no case's line, else at the member's `package.json`. A reason
    /// the test gave is said; Node's report holds `true` for a call that gave none.
    #[must_use]
    pub fn skipped(&self, context: &Context, case: &Skipped) -> Finding {
        let path = case.file.as_deref().map_or_else(
            || format!("{}/package.json", self.project),
            |file| relative(file, &context.root),
        );
        let state = if case.kind == "todo" {
            "is left to do"
        } else {
            "is skipped"
        };
        let why = match case.message.as_str() {
            "" | "true" => String::new(),
            said => format!(", saying `{said}`"),
        };
        Finding::new(
            Staged::Node,
            &path,
            1,
            &format!(
                "The test `{}` {state}{why}, so the run holds no result of it",
                case.name
            ),
            "Remove what skips it or leaves it to do, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it",
        )
    }
}

/// The line at which the stack of `text` first names `file`, as Node writes a frame:
/// `file://<file>:<line>:<column>`.
fn thrown(text: &str, file: &str) -> Option<u32> {
    let frame = format!("file://{file}:");
    let at = text.find(&frame)? + frame.len();
    text.get(at..)?.split(':').next()?.parse().ok()
}

/// What a failure's message says, on one line: its first line, and the next when the first ends
/// with a colon, as Node's assertions write the values they compared.
fn said(message: &str) -> String {
    let mut lines = message.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    match lines.next() {
        Some(next) if first.ends_with(':') => format!("{first} {next}"),
        _ => first.to_owned(),
    }
}

impl Stage for Node {
    fn name(&self) -> &str {
        &self.project
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        let touched = context.change.touches(&format!("{}/", self.project))
            || (program::runs_the_program(&self.project) && context.change.touches("crates/"));
        if touched {
            Decision::Run
        } else {
            Decision::Skip(
                context
                    .change
                    .untouched(&format!("nothing under `{}`", self.project)),
            )
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new("node", INSTALL);
        let report = context.scratch("node").join(format!("{}.xml", self.key()));
        if let Err(why) = system.remove(&report) {
            let message = format!(
                "The old report `{}` cannot be removed: {why}",
                report.display()
            );
            return Outcome::failed(ToolFailure::new(
                "node",
                &message,
                "Remove the file by hand, and run `cargo xtask verify` again.",
            ));
        }
        let invocation = self.invocation(context, &report.to_string_lossy());
        let invocation = match program::given(context, system, &self.project, invocation) {
            Ok(invocation) => invocation,
            Err(failed) => return failed,
        };
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        // No report is no case: Node stopped before it wrote one, and its exit decides.
        let Ok(xml) = system.read(&report) else {
            return tool.judge(&invocation, &output, Vec::new());
        };
        let (failed, skipped) = match (junit::failed(&xml), junit::skipped(&xml)) {
            (Ok(failed), Ok(skipped)) => (failed, skipped),
            (Err(why), _) | (_, Err(why)) => {
                return Outcome::failed(ToolFailure::new(
                    "node",
                    &format!("The report `{}` cannot be read: {why}", report.display()),
                    &format!(
                        "Read `{}` by hand, and run `cargo xtask verify` again.",
                        report.display()
                    ),
                ));
            }
        };
        let mut findings: Vec<Finding> = (failed.iter())
            .map(|case| self.finding(context, case))
            .chain(skipped.iter().map(|case| self.skipped(context, case)))
            .collect();
        let unscanned = match held::unrun(context, system, &self.project, &xml) {
            Ok(unrun) => {
                findings.extend(unrun);
                None
            }
            Err(failed) => Some(failed),
        };
        let mut outcome = tool.judge(&invocation, &output, findings);
        if let Some(failed) = unscanned {
            outcome.absorb(failed);
        }
        outcome
    }
}
