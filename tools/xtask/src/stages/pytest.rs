// SPDX-License-Identifier: Apache-2.0
//! One model's tests, run by pytest through `uv run --locked`, read back from
//! the `JUnit` report that pytest writes.
//!
//! The model's environment, its report and Hypothesis's examples are kept
//! under the target directory, so that a run writes nothing into the tree.
//! The stage runs when the change touches a file under the model's folder,
//! and no other model's suite runs for it. A client under `sdk/` runs its
//! suite as a model does, and also when the change touches `crates/`: its
//! models are generated from the wire's schemas there, and its tests call
//! the program built from them.
//!
//! A suite that skips or deselects a test fails its stage, whatever skipped
//! it: the count that pytest's last line gives of what ran is held against
//! the count of what the suite holds. A run that prints no such line cannot
//! be counted, and is a failed tool. A test that pytest never collected is
//! neither skipped nor deselected, so each test of the source must also be a
//! case of the report ([`held`]); and a test expected to fail, or passing
//! though expected to fail, ran nothing a failure would show ([`expected`]).
//!
//! pytest is given the model's `pyproject.toml` as its configuration, and
//! started without the variables of [`UNSET`], so that no other file and no
//! variable of the caller's chooses what it runs.

pub mod expected;
pub mod held;

use std::path::Path;

use crate::context::{Context, SDK};
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::junit::Failed;
use crate::stage::tool::{Tool, at_file};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

/// pytest's exit code when it collected no test.
const NO_TESTS: i32 = 5;

/// The variables that would add options or plugins to every run of pytest,
/// which the stage starts it without.
pub const UNSET: [&str; 2] = ["PYTEST_ADDOPTS", "PYTEST_PLUGINS"];

/// One model's tests.
#[derive(Clone, Debug)]
pub struct Pytest {
    /// The model's folder, from the root, such as `models/reference`.
    model: String,
}

impl Pytest {
    /// Returns the stage that runs the tests of the model in `model`.
    #[must_use]
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_owned(),
        }
    }

    fn key(&self) -> String {
        self.model.replace('/', "-")
    }

    /// The command that runs the suite, its report written to `report`.
    fn invocation(&self, context: &Context, report: &str) -> Invocation {
        let environment = context.scratch("venv").join(self.key());
        let examples = context.scratch("hypothesis").join(self.key());
        let invocation = Invocation::new(
            "uv",
            &[
                "run",
                "--locked",
                "pytest",
                "-q",
                "-p",
                "no:cacheprovider",
                "-o",
                "junit_family=xunit1",
                "--junitxml",
                report,
                "-c",
                "pyproject.toml",
                "--rootdir",
                ".",
            ],
            &context.root.join(&self.model),
        )
        .with_env("UV_PROJECT_ENVIRONMENT", &environment.to_string_lossy())
        .with_env("HYPOTHESIS_STORAGE_DIRECTORY", &examples.to_string_lossy())
        .with_env("PYTHONDONTWRITEBYTECODE", "1");
        UNSET
            .iter()
            .fold(invocation, |invocation, name| invocation.without_env(name))
    }

    /// Returns what the stage finds beside the run's own result: a file
    /// beside the project that configures pytest, a test of the source the
    /// report does not hold, a test expected to fail, and a passing run that
    /// wrote no report.
    fn read_report(
        &self,
        context: &Context,
        system: &dyn System,
        report: &Path,
        output: &Output,
    ) -> Outcome {
        let mut outcome = Outcome::found(held::others(context, system, &self.model));
        if let Ok(xml) = system.read(report) {
            match held::unrun(context, system, &self.model, &xml) {
                Ok(unrun) => outcome.findings.extend(unrun),
                Err(failed) => outcome.absorb(failed),
            }
            match expected::findings(&self.model, &xml, &output.stdout) {
                Ok(expected) => outcome.findings.extend(expected),
                Err(why) => outcome.failures.push(ToolFailure::new(
                    "uv",
                    &format!("The report of `{}` cannot be read: {why}", self.model),
                    &format!(
                        "Run `uv run pytest -q` in `{}`, and read its report by hand.",
                        self.model
                    ),
                )),
            }
        } else if output.succeeded() {
            outcome.failures.push(ToolFailure::new(
            "uv",
            &format!(
                "`uv run pytest` wrote no report, so what the suite of `{}` ran is unknown.",
                self.model
            ),
            &format!(
                "Run `uv run pytest -q --junitxml report.xml` in `{}`, and remove what keeps it from writing its report.",
                self.model
            ),
        ));
        }
        outcome
    }

    /// The findings that pytest's and uv's exit say without a report: no test
    /// collected, or a lock that does not match the project.
    fn said(&self, output: &Output) -> Vec<Finding> {
        let mut findings = Vec::new();
        if output.code == Some(NO_TESTS) {
            findings.push(at_file(
                Staged::Pytest,
                &format!("{}/pyproject.toml", self.model),
                &format!("The suite of `{}` collected no test.", self.model),
                &format!(
                    "Run `uv run pytest -q` in `{}`, and restore the tests it no longer collects.",
                    self.model
                ),
            ));
        }
        if output.stderr.contains("needs to be updated") {
            findings.push(at_file(
                Staged::Uv,
                &format!("{}/uv.lock", self.model),
                "The lock file does not match `pyproject.toml`.",
                &format!(
                    "Run `uv lock` in `{}`, and keep the lock in the change.",
                    self.model
                ),
            ));
        }
        findings
    }
}

impl Stage for Pytest {
    fn name(&self) -> &str {
        &self.model
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        let touched = context.change.touches(&format!("{}/", self.model))
            || (self.model.starts_with(&format!("{SDK}/")) && context.change.touches("crates/"));
        if touched {
            Decision::Run
        } else {
            Decision::Skip(
                context
                    .change
                    .untouched(&format!("nothing under `{}`", self.model)),
            )
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let version = context.pin("uv").unwrap_or("its pinned version");
        let tool = Tool::new(
            "uv",
            &format!("Install `uv` {version}, and put it on `PATH`."),
        );
        let report = context
            .scratch("pytest")
            .join(format!("{}.xml", self.key()));
        if let Err(why) = system.remove(&report) {
            let message = format!(
                "The old report `{}` cannot be removed: {why}",
                report.display()
            );
            return Outcome::failed(ToolFailure::new(
                "uv",
                &message,
                "Remove the file by hand, and run `cargo xtask verify` again.",
            ));
        }
        let invocation = self.invocation(context, &report.to_string_lossy());
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        let counted = counts(&output.stdout);
        let left_out = counted.and_then(|counted| self.left_out(counted));
        let mut outcome = self.read_report(context, system, &report, &output);
        if output.succeeded() {
            outcome.absorb(match counted {
                Some(_) => Outcome::found(left_out.into_iter().collect()),
                None => Outcome::failed(ToolFailure::new(
                    "uv",
                    &format!(
                        "`uv run pytest` printed no line of counts, so what the suite of `{}` ran is unknown.",
                        self.model
                    ),
                    &format!(
                        "Run `uv run pytest -q` in `{}`, and remove what keeps it from printing its last line of counts.",
                        self.model
                    ),
                )),
            });
            return outcome;
        }
        let mut findings = outcome.findings;
        findings.extend(self.said(&output));
        findings.extend(left_out);
        // With no report, uv or pytest stopped before any test ran: a tool's
        // failure, judged below.
        match tool.cases(system, &report) {
            Ok(cases) => findings.extend(cases.iter().map(|case| self.finding(case))),
            Err(failure) => {
                return Outcome {
                    findings,
                    failures: vec![failure],
                    note: None,
                };
            }
        }
        tool.judge(&invocation, &output, findings)
    }
}

/// What pytest's last line of counts says of a suite: how many tests it
/// holds, and how many of them it skipped and deselected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every test the suite holds: what ran, what was skipped and what was
    /// deselected.
    pub held: u64,
    /// The tests it skipped.
    pub skipped: u64,
    /// The tests it deselected.
    pub deselected: u64,
}

/// Returns the counts of pytest's last line of counts, such as `1 failed,
/// 451 passed, 1 skipped, 2 deselected in 3.21s`; `None` when it printed no
/// such line.
#[must_use]
pub fn counts(stdout: &str) -> Option<Counts> {
    stdout.lines().rev().find_map(|line| {
        let line = line.trim().trim_matches('=').trim();
        let (said, took) = line.rsplit_once(" in ")?;
        if !took.starts_with(|first: char| first.is_ascii_digit()) {
            return None;
        }
        let mut counted = Counts::default();
        if said == "no tests ran" {
            return Some(counted);
        }
        for part in said.split(", ") {
            let (number, word) = part.split_once(' ')?;
            let number: u64 = number.parse().ok()?;
            match word {
                "skipped" => counted.skipped += number,
                "deselected" => counted.deselected += number,
                "passed" | "failed" | "xfailed" | "xpassed" | "error" | "errors" => {}
                "warning" | "warnings" => continue,
                _ => return None,
            }
            counted.held += number;
        }
        Some(counted)
    })
}

impl Pytest {
    /// Returns the finding for a suite that left a test out, at the model's
    /// `pyproject.toml`; `None` when every test it holds ran.
    #[must_use]
    pub fn left_out(&self, counted: Counts) -> Option<Finding> {
        let left = counted.skipped + counted.deselected;
        (left > 0).then(|| {
            at_file(
                Staged::Pytest,
                &format!("{}/pyproject.toml", self.model),
                &format!(
                    "The suite of `{}` ran {} of the {} test(s) it holds: {} skipped and {} deselected",
                    self.model,
                    counted.held - left,
                    counted.held,
                    counted.skipped,
                    counted.deselected
                ),
                &format!(
                    "Run `uv run pytest -q -rs` in `{}` to read which tests it leaves out, and let each run; a test that must go is removed, with a `Test-Change` trailer that names it",
                    self.model
                ),
            )
        })
    }

    /// Returns the finding for one failed test: at the line of the test file
    /// where it failed, else where the test starts, else at the model's
    /// `pyproject.toml`.
    #[must_use]
    pub fn finding(&self, case: &Failed) -> Finding {
        let raised = case.file.as_deref().and_then(|file| {
            case.text.lines().rev().find_map(|line| {
                line.strip_prefix(file)?
                    .strip_prefix(':')?
                    .split_once(':')?
                    .0
                    .parse::<u32>()
                    .ok()
            })
        });
        // pytest counts a test's line from 0.
        let line = raised.or_else(|| case.line.map(|line| line.saturating_add(1)));
        let (path, line) = match (&case.file, line) {
            (Some(file), line) => (format!("{}/{file}", self.model), line.unwrap_or(1)),
            (None, _) => (format!("{}/pyproject.toml", self.model), 1),
        };
        let said = case.message.lines().next().map_or("", str::trim);
        let message = if said.is_empty() {
            format!("The test `{}` failed.", case.name)
        } else {
            format!("The test `{}` failed: {said}", case.name)
        };
        let target = case.file.as_ref().map_or_else(
            || case.name.clone(),
            |file| format!("{file}::{}", case.name),
        );
        let fix = format!(
            "Run `uv run pytest {target}` in `{}` to read its output, and correct the test or the model.",
            self.model
        );
        Finding::new(Staged::Pytest, &path, line, &message, &fix)
    }
}

#[cfg(test)]
mod tests {
    use super::{Counts, Pytest, counts};
    use crate::junit::Failed;
    use crate::system::Output;

    /// pytest's last line of counts gives how many tests the suite holds, and
    /// how many it left out.
    ///
    /// Scenario: six outputs of pytest: 453 passed; a line between equal signs
    /// of 1 failed, 451 passed, 1 skipped, 2 deselected and 3 warnings; 128
    /// passed and 6 deselected, followed by a later line; no tests ran; a line
    /// of a model's own counts that is not pytest's; and nothing.
    ///
    /// Expected behavior:
    /// - 453 passed hold 453 tests, none left out;
    /// - the line between equal signs holds 455 tests, 1 skipped and 2
    ///   deselected;
    /// - 128 passed and 6 deselected hold 134 tests, 6 deselected, the later
    ///   line passed over;
    /// - no tests ran holds none;
    /// - the model's own line and the empty output give no counts.
    #[test]
    fn the_last_line_of_counts_gives_what_the_suite_holds_and_left_out() {
        let counted = |skipped, deselected, held| Counts {
            held,
            skipped,
            deselected,
        };

        assert_eq!(
            counts("....\n453 passed in 14.47s\n"),
            Some(counted(0, 0, 453))
        );
        assert_eq!(
            counts(
                "x\n= 1 failed, 451 passed, 1 skipped, 2 deselected, 3 warnings in 3.21s (0:00:03) =\n"
            ),
            Some(counted(1, 2, 455))
        );
        assert_eq!(
            counts("128 passed, 6 deselected in 4.07s\nextra: printed after\n"),
            Some(counted(0, 6, 134))
        );
        assert_eq!(counts("no tests ran in 0.01s\n"), Some(counted(0, 0, 0)));
        assert_eq!(counts("explored: 3 walks, 9 checked steps\n"), None);
        assert_eq!(counts(""), None);
    }

    /// A suite that left a test out is a finding at its project, and one that
    /// ran every test is not.
    ///
    /// Scenario: the suite of `models/reference`, which holds 453 tests; once
    /// with 1 skipped and 2 deselected, once with none left out.
    ///
    /// Expected behavior:
    /// - the first is the whole
    ///   ``[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` ran 450 of the 453 test(s) it holds: 1 skipped and 2 deselected. — fix: Run `uv run pytest -q -rs` in `models/reference` to read which tests it leaves out, and let each run; a test that must go is removed, with a `Test-Change` trailer that names it.``;
    /// - the second is no finding.
    #[test]
    fn a_suite_that_left_a_test_out_is_found_at_its_project_and_one_that_ran_all_is_not() {
        let model = Pytest::new("models/reference");

        assert_eq!(
            model
                .left_out(Counts {
                    held: 453,
                    skipped: 1,
                    deselected: 2,
                })
                .map(|found| found.to_string())
                .as_deref(),
            Some(
                "[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` ran 450 of the 453 test(s) it holds: 1 skipped and 2 deselected. — fix: Run `uv run pytest -q -rs` in `models/reference` to read which tests it leaves out, and let each run; a test that must go is removed, with a `Test-Change` trailer that names it."
            )
        );
        assert_eq!(
            model.left_out(Counts {
                held: 453,
                skipped: 0,
                deselected: 0,
            }),
            None
        );
    }

    /// A failed test of a model is a finding at the line that raised.
    ///
    /// Scenario: the test `test_planted` of `models/reference`, which starts at
    /// line 31 of `tests/test_decisions.py`, and whose assertion `1 == 2`
    /// raised at line 33 of that file.
    ///
    /// Expected behavior:
    /// - the finding is the whole
    ///   ``[pytest] models/reference/tests/test_decisions.py:33: The test `test_planted` failed: assert 1 == 2. — fix: Run `uv run pytest tests/test_decisions.py::test_planted` in `models/reference` to read its output, and correct the test or the model.``.
    #[test]
    fn a_failed_test_is_found_at_the_line_that_raised() {
        let case = Failed {
            class: "tests.test_decisions".to_owned(),
            name: "test_planted".to_owned(),
            file: Some("tests/test_decisions.py".to_owned()),
            line: Some(31),
            message: "assert 1 == 2".to_owned(),
            text: "def test_planted():\n>       assert 1 == 2\n\ntests/test_decisions.py:33: AssertionError".to_owned(),
        };

        assert_eq!(
            Pytest::new("models/reference").finding(&case).to_string(),
            "[pytest] models/reference/tests/test_decisions.py:33: The test `test_planted` failed: assert 1 == 2. — fix: Run `uv run pytest tests/test_decisions.py::test_planted` in `models/reference` to read its output, and correct the test or the model."
        );
    }

    /// Without a traceback, a failed test is a finding where it starts.
    ///
    /// Scenario: the test `test_x` of `models/m`, in `tests/test_x.py` at line
    /// 9 as pytest counts from 0, which failed with no message and no
    /// traceback.
    ///
    /// Expected behavior:
    /// - the finding is at line 10 of `models/m/tests/test_x.py`;
    /// - its message is ``The test `test_x` failed.``.
    #[test]
    fn without_a_traceback_the_test_is_found_where_it_starts() {
        let case = Failed {
            name: "test_x".to_owned(),
            file: Some("tests/test_x.py".to_owned()),
            line: Some(9),
            ..Failed::default()
        };

        let found = Pytest::new("models/m").finding(&case);

        assert_eq!(
            (found.path.as_str(), found.line),
            ("models/m/tests/test_x.py", 10)
        );
        assert_eq!(found.message, "The test `test_x` failed.");
    }

    /// An error of collection with no file is a finding at the model's project.
    ///
    /// Scenario: the module `tests.test_x` of `models/m`, which failed to be
    /// collected, with no file and no line.
    ///
    /// Expected behavior:
    /// - the finding is at line 1 of `models/m/pyproject.toml`.
    #[test]
    fn a_collection_error_with_no_file_is_found_at_the_project() {
        let case = Failed {
            name: "tests.test_x".to_owned(),
            message: "collection failure".to_owned(),
            ..Failed::default()
        };

        let found = Pytest::new("models/m").finding(&case);

        assert_eq!(
            (found.path.as_str(), found.line),
            ("models/m/pyproject.toml", 1)
        );
    }

    /// A lock that does not match the project is one finding of `uv`, at the lock.
    ///
    /// Scenario: the suite of `models/m` ends as uv ends it when its lock
    /// file is older than `pyproject.toml`: code 2, and on standard error
    /// uv's line that the lock file needs to be updated.
    ///
    /// Expected behavior:
    /// - it gives one finding, ``[uv] models/m/uv.lock:1: The lock file does
    ///   not match `pyproject.toml`. — fix: Run `uv lock` in `models/m`, and
    ///   keep the lock in the change.``, and no other.
    #[test]
    fn a_lock_that_does_not_match_the_project_is_a_finding_at_the_lock() {
        let output = Output {
            code: Some(2),
            stdout: String::new(),
            stderr: "error: The lockfile at `uv.lock` needs to be updated, but `--locked` was provided. To update the lockfile, run `uv lock`.\n".to_owned(),
        };

        let found: Vec<String> = Pytest::new("models/m")
            .said(&output)
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            found,
            [
                "[uv] models/m/uv.lock:1: The lock file does not match `pyproject.toml`. — fix: Run `uv lock` in `models/m`, and keep the lock in the change."
            ]
        );
    }
}
