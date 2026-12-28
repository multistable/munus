// SPDX-License-Identifier: Apache-2.0
//! A stage is one part of `verify`: a lint, or a run of tests. Each stage only
//! decides, returning an [`Outcome`]; `verify` alone prints and exits.
//!
//! [`judge`] asks each stage whether the change concerns it, runs those that
//! it concerns at once, each on its own thread, and settles their outcomes
//! into one. A stage that did not run has a note that says why, so that it is
//! never taken for one that passed. A later lint is one more [`Stage`] in the
//! list that `crate::stages::standard` returns.

pub mod cargo_lints;
pub mod cargo_messages;
pub mod junit;
pub mod tool;
pub mod unreached;

use std::collections::BTreeSet;
use std::thread;
use std::time::Duration;

use crate::context::Context;
use crate::finding::{Cause, Outcome, ToolFailure};
use crate::system::System;

/// Names what a stage is, so that `--fast` and `--tests` can choose among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It reads the change and runs no test.
    Lint,
    /// It runs tests.
    Test,
}

/// Names which stages a run of `verify` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every stage.
    All,
    /// The lints alone: `verify --fast`.
    Lints,
    /// The tests alone: `verify --tests`.
    Tests,
}

impl Scope {
    /// Returns why a stage of this kind does not run in this scope, or `None`
    /// when it does.
    #[must_use]
    pub const fn refuses(self, kind: Kind) -> Option<&'static str> {
        match (self, kind) {
            (Self::All, Kind::Lint | Kind::Test)
            | (Self::Lints, Kind::Lint)
            | (Self::Tests, Kind::Test) => None,
            (Self::Lints, Kind::Test) => Some("`--fast` runs the lints alone."),
            (Self::Tests, Kind::Lint) => Some("`--tests` runs the tests alone."),
        }
    }
}

/// Names whether a stage runs for the change at hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The change concerns the stage.
    Run,
    /// The change does not concern it; the text says why, as a sentence.
    Skip(String),
}

/// One part of `verify`.
pub trait Stage: Sync {
    /// Returns the stage's name, as its note on standard error shows it.
    fn name(&self) -> &str;

    /// Returns what the stage is.
    fn kind(&self) -> Kind;

    /// Returns whether the context's change concerns the stage. By default a
    /// stage runs unless the changed set is known and empty.
    fn decide(&self, context: &Context) -> Decision {
        if context.change.is_empty() {
            Decision::Skip(context.change.untouched("nothing"))
        } else {
            Decision::Run
        }
    }

    /// Runs the stage over the repository and returns what it found. A tool
    /// that cannot run is a [`ToolFailure`] in the outcome, never a panic.
    fn run(&self, context: &Context, system: &dyn System) -> Outcome;

    /// Returns the sentence that the note of the stage adds once it has run,
    /// such as which crates it chose and why. By default it adds none. A note
    /// that the run's outcome holds stands in its place.
    fn detail(&self, _context: &Context) -> Option<String> {
        None
    }
}

/// Holds what became of one stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// It ran.
    Ran {
        /// The stage's name.
        stage: String,
        /// How long it ran.
        took: Duration,
        /// How many of the printed findings are its own.
        findings: usize,
        /// How many of the printed failed tools are its own.
        failures: usize,
        /// What the stage adds to its note, as a sentence.
        detail: Option<String>,
    },
    /// It did not run.
    Skipped {
        /// The stage's name.
        stage: String,
        /// Why, as a sentence.
        why: String,
    },
}

/// Holds the settled outcome of a run, and a note for each stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Every finding and every failed tool, sorted, without repeats.
    pub outcome: Outcome,
    /// One note for each stage, in the order of the list.
    pub notes: Vec<Note>,
}

/// Runs every stage of `stages` that `scope` admits and the change concerns,
/// at once, and settles what they found into one report.
#[must_use]
pub fn judge(
    stages: &[Box<dyn Stage>],
    scope: Scope,
    context: &Context,
    system: &dyn System,
) -> Report {
    let plans: Vec<(&dyn Stage, Decision)> = stages
        .iter()
        .map(AsRef::as_ref)
        .map(|stage| {
            let decision = match scope.refuses(stage.kind()) {
                Some(why) => Decision::Skip(why.to_owned()),
                None => stage.decide(context),
            };
            (stage, decision)
        })
        .collect();
    let results: Vec<Option<(Outcome, Duration)>> = thread::scope(|threads| {
        let handles: Vec<_> = plans
            .iter()
            .map(|(stage, decision)| {
                (*decision == Decision::Run).then(|| {
                    threads.spawn(move || {
                        let started = system.now();
                        let outcome = stage.run(context, system);
                        (outcome, system.now().saturating_duration_since(started))
                    })
                })
            })
            .collect();
        plans
            .iter()
            .zip(handles)
            .map(|((stage, _), handle)| handle.map(|handle| joined(*stage, handle.join())))
            .collect()
    });
    settle(&plans, results, context)
}

/// The outcome of a stage's thread; a panic is the failure of `xtask` itself.
fn joined(stage: &dyn Stage, result: thread::Result<(Outcome, Duration)>) -> (Outcome, Duration) {
    result.unwrap_or_else(|_| {
        let failure = ToolFailure::new(
            "xtask",
            &format!("The stage `{}` stopped with a panic.", stage.name()),
            "Run `cargo xtask verify` again, and report the panic's message with the stage's name.",
        );
        (Outcome::failed(failure), Duration::ZERO)
    })
}

/// What the note of a stage adds where its far side was out of reach.
const UNREACHED: &str = "It could not reach its far side.";

/// Settles the outcomes into one, and gives each stage its note. A check
/// that could not reach its far side is named as its stage is. A finding
/// or a failed tool that two stages report is printed once, and counted for
/// the first of them in the list, so that the notes count what is printed.
fn settle(
    plans: &[(&dyn Stage, Decision)],
    results: Vec<Option<(Outcome, Duration)>>,
    context: &Context,
) -> Report {
    let mut outcome = Outcome::default();
    let mut notes = Vec::new();
    let mut findings = BTreeSet::new();
    let mut failures = BTreeSet::new();
    for ((stage, decision), result) in plans.iter().zip(results) {
        let stage_name = stage.name().to_owned();
        match (decision, result) {
            (Decision::Skip(why), _) => notes.push(Note::Skipped {
                stage: stage_name,
                why: why.clone(),
            }),
            (Decision::Run, None) => notes.push(Note::Skipped {
                stage: stage_name,
                why: "It was chosen and did not start.".to_owned(),
            }),
            (Decision::Run, Some((mut part, took))) => {
                let mut reached = true;
                for failure in &mut part.failures {
                    if failure.cause == Cause::Unreached {
                        failure.tool.clone_from(&stage_name);
                        reached = false;
                    }
                }
                let new_findings = part
                    .findings
                    .iter()
                    .filter(|found| findings.insert((*found).clone()))
                    .count();
                let new_failures = part
                    .failures
                    .iter()
                    .filter(|failed| failures.insert((*failed).clone()))
                    .filter(|failed| failed.cause == Cause::Failed)
                    .count();
                // What the run found says more than what the context said
                // before it ran, where the run has a word of its own.
                let detail = (part.note.clone().or_else(|| stage.detail(context)))
                    .into_iter()
                    .chain((!reached).then(|| UNREACHED.to_owned()))
                    .reduce(|said, more| format!("{said} {more}"));
                notes.push(Note::Ran {
                    stage: stage_name,
                    took,
                    findings: new_findings,
                    failures: new_failures,
                    detail,
                });
                outcome.absorb(part);
            }
        }
    }
    outcome.settle();
    Report { outcome, notes }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Scope};

    /// Each scope of `verify` admits its kinds of stage, and says why it
    /// refuses the others.
    ///
    /// Scenario: the three scopes: every stage and `--fast`, each asked about a
    /// lint and about a run of tests, and `--tests`, asked about a lint.
    ///
    /// Expected behavior:
    /// - every stage refuses neither a lint nor a run of tests;
    /// - `--fast` refuses a run of tests, saying
    ///   `` `--fast` runs the lints alone. ``, and admits a lint;
    /// - `--tests` refuses a lint, saying
    ///   `` `--tests` runs the tests alone. ``.
    #[test]
    fn each_scope_admits_its_kinds_and_says_why_it_refuses_the_others() {
        assert_eq!(Scope::All.refuses(Kind::Lint), None);
        assert_eq!(Scope::All.refuses(Kind::Test), None);
        assert_eq!(
            Scope::Lints.refuses(Kind::Test),
            Some("`--fast` runs the lints alone.")
        );
        assert_eq!(
            Scope::Tests.refuses(Kind::Lint),
            Some("`--tests` runs the tests alone.")
        );
        assert_eq!(Scope::Lints.refuses(Kind::Lint), None);
    }
}
