// SPDX-License-Identifier: Apache-2.0
//! Judges a rule over its labelled cases, so that no rule is trusted on the
//! model's own confidence.
//!
//! Each case is judged alone, in a git repository of its own under the build
//! folder, `<target>/xtask/semantic/cases/<rule>/<case>-<hash>/`, which holds
//! the case's files at the paths they name and the rule's file as the tree
//! holds it, committed, since perch reads a repository at a commit: perch's
//! `check` asks the rule of the case's unit and records nothing, in the
//! repository or in perch's cloud. The folder's name holds a hash of the
//! case's text, so that a case that changed is never judged beside the files
//! of its earlier form.
//!
//! A case is judged right when perch asked the rule of its unit and listed a
//! break exactly when the case is labelled a breach. A case of which perch
//! asked the rule nothing judges nothing: it is a finding, never a hold. A
//! case judged wrong is a note at the case, since its rule does not gate.
//!
//! What a case cannot hold: the callers of its unit that it does not carry.
//! Perch sends a unit with its neighbours, so a case judged alone is asked
//! with fewer than the same unit in the tree, unless the case carries them.

use std::path::Path;

use crate::finding::lints::Staged;
use crate::finding::{Code, Finding, ToolFailure};
use crate::system::{Invocation, System};

use super::perch::{Answer, Perch};
use super::rules::{Case, Label, Rule};

/// What judging rules over their cases gave.
#[derive(Debug, Default)]
pub struct Measured {
    /// One line for each rule: how many of its cases perch judged right.
    pub lines: Vec<String>,
    /// A note at each case perch judged wrong.
    pub advice: Vec<Finding>,
    /// What perch spent, in its own words.
    pub notes: Vec<String>,
    /// A case of which perch asked nothing.
    pub findings: Vec<Finding>,
    /// A tool that failed.
    pub failures: Vec<ToolFailure>,
}

/// Judges each rule of `rules` over its cases among `cases`, in folders
/// under `work`, the tree's root being `root`.
#[must_use]
pub fn measure(
    rules: &[&Rule],
    cases: &[Case],
    perch: &Perch,
    (root, work): (&Path, &Path),
    system: &dyn System,
) -> Measured {
    let mut measured = Measured::default();
    for rule in rules {
        let Ok(text) = system.read(&root.join(&rule.file)) else {
            measured.failures.push(ToolFailure::new(
                "xtask",
                &format!("The rule file `{}` cannot be read.", rule.file),
                "Run `cargo xtask semantic` from the repository's root.",
            ));
            continue;
        };
        let mut tally = Tally::default();
        for case in cases.iter().filter(|case| case.rule == rule.name) {
            let folder = work.join(&rule.name).join(format!(
                "{}-{:016x}",
                stem(&case.path),
                fnv(&case.text)
            ));
            if let Err(failure) = laid(system, case, (&rule.file, &text), &folder) {
                measured.failures.push(failure);
                continue;
            }
            let answer = perch.check(
                system,
                (&case.unit, &rule.name),
                &folder,
                &folder.join(".out"),
                &mut measured.notes,
            );
            match answer {
                Answer::Answered(checked) if checked.asked == 0 => measured.findings.push(Finding::new(
                    Staged::Semantic,
                    &case.path,
                    1,
                    &format!("Perch asked the rule `{}` nothing of the unit `{}`, so the case judges nothing", rule.name, case.unit),
                    &format!("Give the case a unit that the rule's `where` and `each` cover, in `{}`.", rule.file),
                )),
                Answer::Answered(checked) => tally.add(&mut measured, rule, case, checked.broken),
                Answer::Unanswered(failure) => {
                    measured.failures.push(failure);
                    return measured;
                }
                Answer::Failed(failure) => measured.failures.push(failure),
            }
        }
        measured.lines.push(tally.line(&rule.name));
    }
    measured
}

/// Counts a rule's cases as perch judged them.
#[derive(Debug, Default)]
struct Tally {
    breaches: usize,
    found: usize,
    holds: usize,
    passed: usize,
}

impl Tally {
    /// Counts one judged case, and notes it at the case when perch judged it
    /// wrong.
    fn add(&mut self, measured: &mut Measured, rule: &Rule, case: &Case, broken: Option<f64>) {
        let (right, what) = match (case.label, broken) {
            (Label::Breach, Some(_)) => {
                self.breaches += 1;
                self.found += 1;
                (true, String::new())
            }
            (Label::Breach, None) => {
                self.breaches += 1;
                (
                    false,
                    "The case is labelled a breach, and perch judged that it holds".to_owned(),
                )
            }
            (Label::Holds, None) => {
                self.holds += 1;
                self.passed += 1;
                (true, String::new())
            }
            (Label::Holds, Some(sure)) => {
                self.holds += 1;
                (
                    false,
                    format!(
                        "The case is labelled a hold, and perch judged a break of it, {:.0}% sure",
                        sure * 100.0
                    ),
                )
            }
        };
        if !right {
            measured.advice.push(Finding::new(
                Code::foreign(&rule.name),
                &case.path,
                1,
                &what,
                &format!("Read the case beside the rule in `{}`: reword the rule, or the case's label where it is wrong, and judge the rule again; its measured result goes to its owner before it gates.", rule.file),
            ));
        }
    }

    /// The rule's line: how many of its cases perch judged right.
    fn line(&self, rule: &str) -> String {
        format!(
            "{rule}: {} of {} cases judged right; {} of {} breaches found, {} of {} that hold passed.",
            self.found + self.passed,
            self.breaches + self.holds,
            self.found,
            self.breaches,
            self.passed,
            self.holds
        )
    }
}

/// Writes the case's files and the rule's file into `folder`, and commits
/// them, so that perch reads them at a commit.
fn laid(
    system: &dyn System,
    case: &Case,
    (file, text): (&str, &str),
    folder: &Path,
) -> Result<(), ToolFailure> {
    let failed = |why: &str| {
        ToolFailure::new(
            "git",
            &format!(
                "The case `{}` could not be laid out in `{}`: {why}",
                case.path,
                folder.display()
            ),
            "Run `cargo xtask semantic` again, with the build folder writable and `git` on `PATH`.",
        )
    };
    for (path, body) in case
        .files
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .chain([(file, text)])
    {
        system
            .write(&folder.join(path), body)
            .map_err(|why| failed(&why))?;
    }
    let commit = [
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=/dev/null",
        "commit",
        "--quiet",
        "--allow-empty",
        "--message",
        "case",
    ];
    for args in [&["init", "--quiet"][..], &["add", "--all"][..], &commit[..]] {
        let invocation = [
            "GIT_AUTHOR_NAME",
            "GIT_AUTHOR_EMAIL",
            "GIT_COMMITTER_NAME",
            "GIT_COMMITTER_EMAIL",
        ]
        .iter()
        .fold(Invocation::new("git", args, folder), |invocation, name| {
            invocation.with_env(name, "semantic")
        });
        match system.run(&invocation) {
            Ok(output) if output.succeeded() => {}
            Ok(output) => {
                return Err(failed(&format!(
                    "`{}` said: {}",
                    invocation.short(),
                    output.last_words()
                )));
            }
            Err(_) => return Err(failed("`git` could not start")),
        }
    }
    Ok(())
}

/// The case file's name, without its folder or its extension.
fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".toml").unwrap_or(name)
}

/// The 64-bit FNV-1a hash of `text`, which names a case's folder of work.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
