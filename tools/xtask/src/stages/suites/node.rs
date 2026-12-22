// SPDX-License-Identifier: Apache-2.0
//! One TypeScript member's tests, run by Node's own test runner, read back from the `JUnit`
//! report it writes.
//!
//! The stage runs when the change touches a file under the member's folder, or under `crates/`,
//! whose program its tests call, as a client's suite in Python is run
//! ([`program::runs_the_program`]); its report is kept under the target directory.
//!
//! Node is started with the stage's own arguments alone, never a script of the member's
//! `package.json`, and without the variables of [`NODE_UNSET`], so that no variable of the caller's
//! chooses what it runs; a file that holds a test marked `only` fails, but on the oldest Node the
//! member promises, which knows no `--test-forbid-only` ([`Node::on_the_floor`]). A case the run skipped or
//! left to do is a finding, as a failed one is: the run holds no result of it; and so is a test of
//! the source that the report holds no case of, a case that passed and is no test of the source,
//! and a test file that ran no test ([`held`]). A case past the allowance of `TEST-027`
//! is run again alone, by its file and its whole name, and judged on both times
//! ([`crate::rules::time`]), as a test of the workspace is.
//!
//! The run is bounded ([`RUN`]): a file whose test leaves something running, a timer, a server or
//! a socket, keeps its process alive past the end of every test, and Node waits for it. At the
//! bound the run is killed with every process of its group, and the stage looks for the file that
//! does not end ([`hung`]), each file run alone within [`FILE`]: with N files, a suite that does
//! not end costs up to 300 s and then 120 s for each file tried. A case timed again alone is held
//! to [`FILE`] too. A process that a test starts in a session or a group of its own is in no group
//! the tool reaches, and outlives the run.

pub mod held;
pub mod hung;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use std::path::Path;
use std::time::Duration;

use crate::junit::{self, Failed, Skipped, Timed};
use crate::rules::time;
use crate::stage::tool::Tool;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::NODE_UNSET;
use crate::stages::suites::{prepared, program};
use crate::system::{Ended, Invocation, Output, System};

/// The member's test files, as Node's runner expands the pattern itself.
pub const TESTS: &str = "tests/*.test.ts";

/// How long a case may run before Node ends it, in milliseconds: nextest's end of a hang. A case
/// past the allowance of `TEST-027` is not ended by Node, but timed again alone.
const HANG: u32 = 60_000;

/// The flag that fails a file holding a test marked `only`, which Node 22 does not know.
const FORBID_ONLY: &str = "--test-forbid-only";

/// The Node a member's suite runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// The pin `node`, `verify`'s.
    Pin,
    /// The oldest Node the member promises, the pin `node-floor`, `ci floor`'s: Node 22, which
    /// knows no `--test-forbid-only`.
    Floor,
}

/// The command that runs `target` of the suite as the stage runs it on `on`, but that Node writes
/// its output to the terminal: the command a fix gives to read a failure.
#[must_use]
pub fn by_hand(target: &str, on: On) -> String {
    let forbid = match on {
        On::Pin => format!(" {FORBID_ONLY}"),
        On::Floor => String::new(),
    };
    format!("node --test{forbid} --test-timeout={HANG} {target}")
}

/// How long the run of the whole suite may take before it is killed: five of Node's minutes for
/// a case (`HANG`). A suite whose cases each end within the allowance of `TEST-027` ends in
/// seconds, and one that holds a case Node ends at its minute ends a minute later; a run still
/// going at five holds something that does not end.
pub const RUN: Duration = Duration::from_secs(300);

/// How long one file run alone may take before it is killed: two of Node's minutes, one for a
/// case Node ends at its minute, and one for the rest of the file.
pub const FILE: Duration = Duration::from_secs(120);

/// One TypeScript member's tests.
#[derive(Clone, Debug)]
pub struct Node {
    /// The member's folder, from the root, such as `sdk/typescript`.
    project: String,
    /// The Node it runs on.
    on: On,
}

impl Node {
    /// Returns the stage that runs the tests of the member in `project`.
    #[must_use]
    pub fn new(project: &str) -> Self {
        Self {
            project: project.to_owned(),
            on: On::Pin,
        }
    }

    /// Returns the stage that runs the tests of the member in `project` on the oldest Node it
    /// promises, as `ci floor` does. Node 22 knows no `--test-forbid-only`, so a test marked `only`
    /// is held by the run on the pin `node`, `verify`'s, which CI's job runs first; and its report
    /// names no case's file, so a case is matched to its test by its name alone ([`held`]).
    #[must_use]
    pub fn on_the_floor(project: &str) -> Self {
        Self {
            project: project.to_owned(),
            on: On::Floor,
        }
    }

    fn key(&self) -> String {
        self.project.replace('/', "-")
    }

    /// The command that runs what `chosen` names of the suite, its report written to `report`.
    fn invocation(&self, context: &Context, report: &str, chosen: &[&str]) -> Invocation {
        let timeout = format!("--test-timeout={HANG}");
        let destination = format!("--test-reporter-destination={report}");
        let mut args = vec!["--test"];
        if self.on == On::Pin {
            args.push(FORBID_ONLY);
        }
        args.extend_from_slice(&[
            timeout.as_str(),
            "--test-reporter=junit",
            destination.as_str(),
        ]);
        args.extend_from_slice(chosen);
        let invocation = Invocation::new("node", &args, &context.root.join(&self.project));
        NODE_UNSET
            .iter()
            .fold(invocation, |invocation, name| invocation.without_env(name))
    }
}

impl Node {
    /// The file of the case `name`, from the root: the one the report names, `file`; else, on the
    /// floor, whose report names none, the one test file whose source holds a test of that name, as
    /// `lines` gives them; none where no file or two do.
    fn file_of(
        &self,
        context: &Context,
        lines: &held::Lines,
        (name, file): (&str, Option<&str>),
    ) -> Option<String> {
        if let Some(file) = file {
            return Some(relative(file, &context.root));
        }
        if self.on == On::Pin {
            return None;
        }
        let key = held::key(name);
        let mut files = (lines.keys())
            .filter(|(_, test)| *test == key)
            .map(|(file, _)| file);
        let first = files.next()?;
        files.next().is_none().then(|| first.clone())
    }

    /// Returns the finding for one failed case: at the line of its file where it threw, else at
    /// its test's line as the source gives it in `lines`, as for a test expected to fail that
    /// passed, else at its file's first line, as for a file that failed to load, else at the
    /// member's `package.json`.
    #[must_use]
    pub fn finding(&self, context: &Context, lines: &held::Lines, case: &Failed) -> Finding {
        let file = self.file_of(context, lines, (&case.name, case.file.as_deref()));
        let path = (file.clone()).unwrap_or_else(|| format!("{}/package.json", self.project));
        let line = (file.as_ref())
            .and_then(|file| thrown(&case.text, &context.root.join(file).to_string_lossy()))
            .or_else(|| lines.get(&(path.clone(), held::key(&case.name))).copied())
            .unwrap_or(1);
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
            "Run `{}` in `{}` to read its output, and correct the test or the code.",
            by_hand(target, self.on),
            self.project
        );
        Finding::new(Staged::Node, &path, line, &message, &fix)
    }
}

impl Node {
    /// Returns the finding for one case the run skipped or left to do: at its test's line, as
    /// the source gives it in `lines`, since Node's report names no case's line; else at its
    /// file's first line, else at the member's `package.json`. A reason the test gave is said;
    /// Node's report holds `true` for a call that gave none.
    #[must_use]
    pub fn skipped(&self, context: &Context, lines: &held::Lines, case: &Skipped) -> Finding {
        let path = self
            .file_of(context, lines, (&case.name, case.file.as_deref()))
            .unwrap_or_else(|| format!("{}/package.json", self.project));
        let line = (lines.get(&(path.clone(), held::key(&case.name)))).copied();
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
            line.unwrap_or(1),
            &format!(
                "The test `{}` {state}{why}, so the run holds no result of it",
                case.name
            ),
            "Remove what skips it or leaves it to do, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it",
        )
    }
}

impl Node {
    /// Runs the one case `case` alone, by its file and its whole name, and returns how long it
    /// took; `None` when it could not be run or timed.
    fn again(
        &self,
        (context, system): (&Context, &dyn System),
        lines: &held::Lines,
        case: &Timed,
    ) -> Option<Duration> {
        let file = self.file_of(context, lines, (&case.name, case.file.as_deref()))?;
        let inner = file.strip_prefix(&format!("{}/", self.project))?;
        let report = (context.scratch("node")).join(format!("{}-alone.xml", self.key()));
        system.remove(&report).ok()?;
        let pattern = format!("--test-name-pattern=^{}$", escaped(&case.name));
        let invocation = self.invocation(context, &report.to_string_lossy(), &[&pattern, inner]);
        let invocation = program::given(context, system, &self.project, invocation).ok()?;
        let Ended::Exited(_) = system.run_until(&invocation, system.now() + FILE).ok()? else {
            return None;
        };
        let xml = system.read(&report).ok()?;
        junit::timed(&xml)
            .ok()?
            .into_iter()
            .find(|again| again.name == case.name && again.file == case.file)
            .map(|again| again.took)
    }

    /// The file and line of a case's test: its line in its file as the facts read it, else its
    /// file's first line, else the member's `package.json`.
    fn place(&self, context: &Context, lines: &held::Lines, case: &Timed) -> (String, u32) {
        self.file_of(context, lines, (&case.name, case.file.as_deref()))
            .map_or_else(
                || (format!("{}/package.json", self.project), 1),
                |file| {
                    let line = (lines.get(&(file.clone(), held::key(&case.name)))).copied();
                    (file, line.unwrap_or(1))
                },
            )
    }
}

/// `name` as a pattern of JavaScript's regular expressions that matches its text: each character
/// that the syntax reads as an operator, escaped.
fn escaped(name: &str) -> String {
    name.chars().fold(String::new(), |mut pattern, character| {
        if "\\^$.|?*+()[]{}".contains(character) {
            pattern.push('\\');
        }
        pattern.push(character);
        pattern
    })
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
    let mut lines = message
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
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
        let pin = context.pin("node").unwrap_or("its pinned version");
        let tool = Tool::new(
            "node",
            &format!(
                "Install Node {pin} and put it on `PATH`; `cargo xtask doctor` shows the version."
            ),
        );
        let report = context.scratch("node").join(format!("{}.xml", self.key()));
        let invocation = self.invocation(context, &report.to_string_lossy(), &[TESTS]);
        let suite = (self.project.as_str(), report.as_path());
        let ended = prepared(context, system, &tool, suite, invocation).and_then(|invocation| {
            let ended = tool.launch_until(system, &invocation, system.now() + RUN)?;
            Ok((invocation, ended))
        });
        let (invocation, output) = match ended {
            Ok((invocation, Ended::Exited(output))) => (invocation, output),
            Ok((_, Ended::Cut(_))) => {
                let files = held::files(context, system, &self.project);
                return hung::outcome(self, context, system, &tool, &files);
            }
            Err(failed) => return failed,
        };
        // No report is no case: Node stopped before it wrote one, and its exit decides, unless it
        // passed, which leaves what it ran unknown.
        let Ok(xml) = system.read(&report) else {
            if output.succeeded() {
                return Outcome::failed(ToolFailure::new(
                    "node",
                    &format!(
                        "`node --test` wrote no report, so what the suite of `{}` ran is unknown.",
                        self.project
                    ),
                    &format!(
                        "Run `{}` in `{}`, and remove what keeps it from writing its report.",
                        by_hand(
                            &format!(
                                "--test-reporter=junit --test-reporter-destination=report.xml {TESTS}"
                            ),
                            self.on
                        ),
                        self.project
                    ),
                ));
            }
            return tool.judge(&invocation, &output, Vec::new());
        };
        self.judged(
            context,
            system,
            &tool,
            (&invocation, &output),
            (&report, &xml),
        )
    }
}

impl Node {
    /// Judges the run of `invocation`, which printed `output` and whose report at `report` holds
    /// `xml`: its failed, skipped and unrun cases, the test files out of place, and the time of
    /// each case that did not fail, timed again alone past the allowance.
    fn judged(
        &self,
        context: &Context,
        system: &dyn System,
        tool: &Tool,
        (invocation, output): (&Invocation, &Output),
        (report, xml): (&Path, &str),
    ) -> Outcome {
        let (failed, skipped) = match (junit::failed(xml), junit::skipped(xml)) {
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
        let (unrun, lines, unscanned) =
            match held::unrun(context, system, (&self.project, self.on), xml) {
                Ok((unrun, lines)) => (unrun, lines, None),
                Err(failed) => (Vec::new(), held::Lines::new(), Some(failed)),
            };
        let mut findings: Vec<Finding> = (failed.iter())
            .map(|case| self.finding(context, &lines, case))
            .chain(
                skipped
                    .iter()
                    .map(|case| self.skipped(context, &lines, case)),
            )
            .chain(held::misplaced(context, system, &self.project))
            .chain(unrun)
            .collect();
        // A case that failed is a finding already, and its time says nothing more.
        let cases: Vec<Timed> = (junit::timed(xml).unwrap_or_default().into_iter())
            .filter(|case| {
                !(failed.iter()).any(|failed| failed.name == case.name && failed.file == case.file)
            })
            .collect();
        findings.extend(time::judge(
            &cases,
            |case| self.again((context, system), &lines, case),
            |case| self.place(context, &lines, case),
        ));
        let mut outcome = tool.judge(invocation, output, findings);
        if let Some(failed) = unscanned {
            outcome.absorb(failed);
        }
        outcome
    }
}
