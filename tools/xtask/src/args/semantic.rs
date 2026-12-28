// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask semantic`: the semantic tier. Perch asks the project's own
//! rules, `.perch/rules/`, of code, and each rule is judged over its labelled
//! cases, `.perch/cases/`, so that no rule is trusted on the model's own
//! confidence.
//!
//! - `cargo xtask semantic [RULE …]` judges each rule, or those named, over
//!   its cases ([`measure`]), and prints one line for each: how many of its
//!   cases perch judged right, the breaches it found and the holds it passed.
//! - `cargo xtask semantic --base REF` asks perch every rule of the code that
//!   changed since `REF` (`perch scan --since`), and gives each break of a
//!   rule that does not gate as a note at its line, which moves no exit code
//!   and which GitHub shows on the line in `--format github`; then it judges
//!   each rule the change touches over its cases: a rule whose file or cases
//!   changed, or every rule when the tier's own code or perch's pin did.
//!
//! The rules and their cases are held to their form first ([`rules`]). Perch
//! is asked only with its API key, `PERCH_API_KEY`, which only the workflow
//! `semantic` on GitHub holds, beside the API's endpoint in `PERCH_BASE_URL`:
//! with no key the tool checks the form, says what it would judge, and
//! starts no perch ([`perch`]). A break of a rule is
//! a finding only for a rule its owner approved in [`GATING`], which names
//! none.
//!
//! The exit is the tool's: 1 for a finding, 2 for a failed tool, 3 when
//! perch's far side did not answer, 0 otherwise.

pub mod measure;
pub mod perch;
pub mod rules;

use std::path::Path;

use crate::changed::{self, Base};
use crate::context::{Change, Context};
use crate::finding::{Code, Exit, Finding, Outcome, ToolFailure};
use crate::system::System;

use self::perch::{Answer, Perch};
use self::rules::{Label, Rule, Tree};

/// The variable that holds perch's API key.
pub const KEY: &str = "PERCH_API_KEY";

/// The rules whose owner approved them to gate: a break of one is a finding.
/// None gates until its measured cases are approved.
pub const GATING: [&str; 0] = [];

/// The tier's own code, from the root, whose change judges every rule again.
pub const CODE: [&str; 4] = [
    "tools/xtask/src/args/semantic.rs",
    "tools/xtask/src/args/semantic/",
    ".perch/package.json",
    ".perch/pnpm-lock.yaml",
];

/// What the tier gave: the lines it prints, the notes at a place, the plain
/// notes, and its findings and failures.
#[derive(Debug, Default)]
pub struct Judged {
    /// One line for each rule judged over its cases, on standard output.
    pub lines: Vec<String>,
    /// Each break of a rule that does not gate, and each case judged wrong.
    pub advice: Vec<Finding>,
    /// What perch read and spent.
    pub notes: Vec<String>,
    /// The findings and the failed tools.
    pub outcome: Outcome,
}

impl Judged {
    /// Returns the exit this run earns.
    #[must_use]
    pub fn exit(&self) -> Exit {
        self.outcome.exit()
    }
}

/// Judges the rules `named`, or every rule, over their cases; or, with a
/// `base`, the change's code by every rule and the rules it touches over
/// their cases. `gating` names the rules approved to gate.
#[must_use]
pub fn judge(
    context: &Context,
    system: &dyn System,
    named: &[String],
    base: &Base,
    gating: &[&str],
) -> Judged {
    let mut judged = Judged::default();
    judging(&mut judged, context, system, (named, base), gating);
    judged.outcome.settle();
    judged
}

/// Fills `judged` with what the tier gives, in the order it is found.
fn judging(
    judged: &mut Judged,
    context: &Context,
    system: &dyn System,
    (named, base): (&[String], &Base),
    gating: &[&str],
) {
    let tree = rules::read(&context.root.join(rules::FOLDER), system, gating);
    judged.outcome.findings.clone_from(&tree.findings);
    if tree.blocked {
        return;
    }
    let chosen = match chosen(context, system, &tree, named, base) {
        Ok(chosen) => chosen,
        Err(failure) => return judged.outcome.failures.push(failure),
    };
    let Some(key) = system.var(KEY).filter(|key| !key.is_empty()) else {
        judged.lines = chosen.iter().map(|rule| unjudged(&tree, rule)).collect();
        return judged.outcome.failures.push(ToolFailure::new(
            "perch",
            &format!("`{KEY}` is not set, so perch was not started and nothing was judged; only the workflow `semantic` on GitHub holds the key."),
            "Push the change and read the job `semantic` of its pull request, which judges the change and each rule it touches; here the tool checks the rules' and the cases' form alone.",
        ));
    };
    let work = context.target.join("xtask/semantic");
    let perch = match perch::ready(&context.root, &work.join("home"), &key, system) {
        Ok(perch) => perch,
        Err(failure) => return judged.outcome.failures.push(failure),
    };
    if let Base::Given(base) = base
        && !scanned(judged, &perch, system, base, (&context.root, &work), &tree)
    {
        return;
    }
    let measured = measure::measure(
        &chosen,
        &tree.cases,
        &perch,
        (&context.root, &work.join("cases")),
        system,
    );
    judged.lines.extend(measured.lines);
    judged.advice.extend(measured.advice);
    judged.notes.extend(measured.notes);
    judged.outcome.findings.extend(measured.findings);
    judged.outcome.failures.extend(measured.failures);
}

/// Asks perch every rule of the change since `base`, and keeps each break:
/// a finding for a rule that gates, a note at its line for the rest.
/// Returns whether perch answered.
fn scanned(
    judged: &mut Judged,
    perch: &Perch,
    system: &dyn System,
    base: &str,
    (root, work): (&Path, &Path),
    tree: &Tree,
) -> bool {
    match perch.scan(
        system,
        base,
        (root, &work.join("change")),
        &tree.rules,
        &mut judged.notes,
    ) {
        Answer::Answered(breaks) => {
            for found in breaks {
                let gates = tree
                    .rules
                    .iter()
                    .any(|rule| rule.name == found.rule && rule.gates);
                let finding = Finding::new(
                    Code::foreign(&found.rule),
                    &found.path,
                    found.line,
                    &format!(
                        "Perch judges that `{}` breaks the rule `{}`, {:.0}% sure",
                        found.name,
                        found.rule,
                        found.sure * 100.0
                    ),
                    &format!(
                        "Read the rule in `{}/`, and mend the code; where it holds, say why on the pull request, so that it can become a labelled case.",
                        rules::RULES
                    ),
                );
                if gates {
                    judged.outcome.findings.push(finding);
                } else {
                    judged.advice.push(finding);
                }
            }
            true
        }
        Answer::Unanswered(failure) | Answer::Failed(failure) => {
            judged.outcome.failures.push(failure);
            false
        }
    }
}

/// The rules to judge over their cases: those named, every rule, or with a
/// base those the change touches.
fn chosen<'t>(
    context: &Context,
    system: &dyn System,
    tree: &'t Tree,
    named: &[String],
    base: &Base,
) -> Result<Vec<&'t Rule>, ToolFailure> {
    if let Some(missing) = named
        .iter()
        .find(|name| !tree.rules.iter().any(|rule| &rule.name == *name))
    {
        return Err(ToolFailure::new(
            "xtask",
            &format!("No rule of `{}/` is named `{missing}`.", rules::RULES),
            "Name a rule as its file names it, or run `cargo xtask semantic` alone for every rule.",
        ));
    }
    let all = || tree.rules.iter().collect::<Vec<_>>();
    match base {
        Base::Default if named.is_empty() => Ok(all()),
        Base::Default => Ok(tree
            .rules
            .iter()
            .filter(|rule| named.contains(&rule.name))
            .collect()),
        Base::Given(_) => match changed::read(system, &context.root, base)? {
            Change::Unknown(_) => Ok(all()),
            Change::Known { paths, .. } => {
                let changed: Vec<&str> =
                    paths.iter().map(|changed| changed.path.as_str()).collect();
                if changed
                    .iter()
                    .any(|path| CODE.iter().any(|code| path.starts_with(code)))
                {
                    return Ok(all());
                }
                Ok(tree
                    .rules
                    .iter()
                    .filter(|rule| {
                        let cases = format!("{}/{}/", rules::CASES, rule.name);
                        changed
                            .iter()
                            .any(|path| *path == rule.file || path.starts_with(&cases))
                    })
                    .collect())
            }
        },
    }
}

/// A rule's line when nothing was judged: how many cases of each label it
/// holds.
fn unjudged(tree: &Tree, rule: &Rule) -> String {
    let cases = tree.cases_of(&rule.name);
    let count = |label: Label| cases.iter().filter(|case| case.label == label).count();
    format!(
        "{}: {} cases, {} breaches and {} that hold, not judged.",
        rule.name,
        cases.len(),
        count(Label::Breach),
        count(Label::Holds)
    )
}
