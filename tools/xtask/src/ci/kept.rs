// SPDX-License-Identifier: Apache-2.0
//! `ci kept --base DIR --change DIR --against REF`: every test that the
//! base's runners run is one that the change's runners run, by the runners'
//! own lists, so that a test left out with no source changed is found. It
//! answers for the job `kept` of `.github/workflows/ci.yml`, which writes
//! each side's lists into its folder with the stages' own command lines,
//! `list` in place of `run` and `--collect-only` in place of the report
//! ([`lists`]).
//!
//! A test that the base's list runs and the change's list does not run, or
//! does not list at all, is `TEST-016`, at its file and line 1, unless a
//! commit of the branch carries a `Test-Change` trailer that names it with a
//! reason, by the id that the rule on sources reads ([`named`]). A trailer
//! that names a test still run admits nothing, and is no finding.
//!
//! Each folder holds the commit it was listed at, in `commit`. The base's
//! must be `--against` and the change's `HEAD`, or the tool fails: two lists
//! of one tree would find nothing lost. So does a list that cannot be read
//! or that holds no test, the base's above all: an empty base is never
//! "nothing lost".
//!
//! What it does not hold, each a way a test can stop running that the lists
//! do not show:
//!
//! - a test that still runs and asserts less, or returns early: the rule on
//!   sources reads what a machine can of it;
//! - a change to the stages' own command line, as a filter added to the
//!   nextest stage's invocation: the workflow's listing lines are held to
//!   the stages' by a test, so they move with it and both sides are listed
//!   by the change's line; `tools/xtask/` is a held path;
//! - a line of the runner's configuration that weakens a test without
//!   leaving it out, such as `retries` or a slow test's end: the lists are
//!   the same;
//! - the doc tests, which nextest does not run, and whatever runs outside
//!   nextest and pytest;
//! - a TypeScript member's tests, which Node's runner has no way to list:
//!   the member's stage holds them in place of a list, each test of its
//!   source a case of its run, none skipped and none run alone
//!   ([`crate::stages::suites::node::held`]), and the rule on sources reads
//!   one removed or loosened;
//! - a test skipped as it runs, which is listed: pytest's counts in the
//!   stage of each model and client find it, and a Rust test cannot skip itself but by
//!   returning.

pub mod lists;
pub mod named;

use std::collections::BTreeSet;
use std::path::Path;

use crate::context::{MODELS, SDK};
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::known::branch::{self, TEST_CHANGE};
use crate::system::{System, ask_git};

use self::lists::{Held, Listed, Test};

/// The id of every finding: a test that the change's runners lose is a
/// weakened test.
pub const LINT: House = House::Test016;

/// The file of a side's folder that holds the commit it was listed at.
pub const COMMIT: &str = "commit";

/// The file of a side's folder that holds nextest's list.
pub const NEXTEST: &str = "nextest.json";

/// The folders whose projects pytest collects, one `uv` project each: the
/// models, and the clients of `sdk/`. A side's folder holds each project's
/// collection at the project's path, as `<folder>/<name>.txt`.
pub const PROJECTS: [&str; 2] = [MODELS, SDK];

/// Judges the lists in `base` and `change`, the base listed at `against`.
#[must_use]
pub fn judge(system: &dyn System, base: &Path, change: &Path, against: &str) -> Outcome {
    match lost(system, base, change, against) {
        Ok(outcome) => outcome,
        Err(failed) => Outcome::failed(failed),
    }
}

/// Every lost test that no trailer answers for, or the failure that keeps
/// the lists from being judged.
fn lost(
    system: &dyn System,
    base: &Path,
    change: &Path,
    against: &str,
) -> Result<Outcome, ToolFailure> {
    let here = Path::new(".");
    let root = git(system, here, &["rev-parse", "--show-toplevel"])?;
    let root = Path::new(&root);
    let wanted = git(
        system,
        root,
        &["rev-parse", "--verify", &format!("{against}^{{commit}}")],
    )?;
    let head = git(system, root, &["rev-parse", "--verify", "HEAD"])?;
    let was = side(system, base, root, "base", &wanted)?;
    let now = side(system, change, root, "change", &head)?;
    let gone: Vec<(&Test, Option<&Held>)> = was
        .tests
        .iter()
        .filter(|(_, held)| **held == Held::Runs)
        .map(|(test, _)| (test, now.tests.get(test)))
        .filter(|(_, held)| *held != Some(&Held::Runs))
        .collect();
    if gone.is_empty() {
        return Ok(Outcome::default());
    }
    let trailers = branch::trailers(system, root, against)?;
    let files = files(system, root, against, &was, &gone)?;
    let findings = gone
        .into_iter()
        .filter_map(|(test, held)| {
            let (path, name, what) = match test {
                Test::Rust { binary, name } => {
                    let target = was.targets.get(binary).cloned().unwrap_or_default();
                    let (path, in_file) = named::rust(&target, name, &files);
                    (path, in_file, rust(name, binary, held))
                }
                Test::Python { model, node } => {
                    let (path, in_file) = named::python(model, node);
                    let what = format!("The change's runner does not collect the test `{node}` of `{model}`, which the base's runner runs");
                    (path, in_file, what)
                }
            };
            let id = format!("{path}::{name}");
            let unanswered = branch::unanswered(named::named(&trailers, &id), TEST_CHANGE)?;
            Some(Finding::new(
                LINT,
                &path,
                1,
                &format!("{what}, and {unanswered}"),
                &format!("Keep every test in the run, or add the trailer `{TEST_CHANGE}: {id} <reason>` to a commit of the branch"),
            ))
        })
        .collect();
    let mut outcome = Outcome::found(findings);
    outcome.settle();
    Ok(outcome)
}

/// What a Rust test that the change's runner does not run became.
fn rust(name: &str, binary: &str, held: Option<&Held>) -> String {
    match held {
        None | Some(Held::Runs) => format!(
            "The change's runner does not list the test `{name}` of `{binary}`, which the base's runner runs: it was removed, renamed or is no longer compiled"
        ),
        Some(Held::Ignored) => format!(
            "The change's runner lists the test `{name}` of `{binary}` as ignored, where the base's runner runs it"
        ),
        Some(Held::Filtered(reason)) => format!(
            "The change's runner lists the test `{name}` of `{binary}` and leaves it out by `{reason}`, where the base's runner runs it"
        ),
    }
}

/// Reads one side's folder: its commit, which must be `commit`, and its
/// lists.
fn side(
    system: &dyn System,
    folder: &Path,
    root: &Path,
    which: &str,
    commit: &str,
) -> Result<Listed, ToolFailure> {
    let read = |path: &Path| {
        system.read(path).map_err(|why| {
            failure(&format!(
                "The {which}'s list `{}` cannot be read: {why}",
                path.display()
            ))
        })
    };
    let listed_at = read(&folder.join(COMMIT))?;
    if listed_at.trim() != commit {
        return Err(failure(&format!(
            "The {which}'s lists were made at `{}`, and the {which} is `{commit}`: two lists of one tree would find nothing lost",
            listed_at.trim()
        )));
    }
    let mut listed = Listed::default();
    let text = read(&folder.join(NEXTEST))?;
    lists::nextest(&text, &root.to_string_lossy(), &mut listed).map_err(|why| {
        failure(&format!(
            "The {which}'s list of nextest cannot be judged. {why}"
        ))
    })?;
    for model in projects(system, root, commit)? {
        let path = folder.join(format!("{model}.txt"));
        lists::pytest(&read(&path)?, &model, &mut listed).map_err(|why| {
            failure(&format!(
                "The {which}'s collection of `{model}` cannot be judged. {why}"
            ))
        })?;
    }
    Ok(listed)
}

/// Each project that the tree at `commit` holds: a folder of `models/` or
/// `sdk/` with its `pyproject.toml`, as the job lists them.
fn projects(
    system: &dyn System,
    root: &Path,
    commit: &str,
) -> Result<BTreeSet<String>, ToolFailure> {
    let mut args = vec!["ls-tree", "-r", "--name-only", commit, "--"];
    args.extend(PROJECTS);
    Ok(git(system, root, &args)?
        .lines()
        .filter_map(|file| {
            let parts: Vec<&str> = file.split('/').collect();
            match parts.as_slice() {
                [top, project, "pyproject.toml"] if PROJECTS.contains(top) => {
                    Some(format!("{top}/{project}"))
                }
                _ => None,
            }
        })
        .collect())
}

/// The files of the base under the crate of each lost Rust test.
fn files(
    system: &dyn System,
    root: &Path,
    against: &str,
    was: &Listed,
    gone: &[(&Test, Option<&Held>)],
) -> Result<BTreeSet<String>, ToolFailure> {
    let folders: BTreeSet<&str> = gone
        .iter()
        .filter_map(|(test, _)| match test {
            Test::Rust { binary, .. } => {
                was.targets.get(binary).map(|target| target.folder.as_str())
            }
            Test::Python { .. } => None,
        })
        .collect();
    if folders.is_empty() {
        return Ok(BTreeSet::new());
    }
    let mut args = vec!["ls-tree", "-r", "--name-only", against, "--"];
    args.extend(
        folders
            .iter()
            .map(|folder| if folder.is_empty() { "." } else { folder }),
    );
    Ok(git(system, root, &args)?
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Runs git at `root` and returns what it printed, trimmed, when it
/// succeeded.
fn git(system: &dyn System, root: &Path, args: &[&str]) -> Result<String, ToolFailure> {
    ask_git(system, args, root)
        .map(|output| output.stdout.trim().to_owned())
        .map_err(|unanswered| {
            ToolFailure::new(
                "git",
                &unanswered.sentence("the lists were judged"),
                "Run `cargo xtask ci kept` in the repository's checkout, with the history that holds the base.",
            )
        })
}

/// A failure of the tool's own: the lists cannot be judged.
fn failure(message: &str) -> ToolFailure {
    ToolFailure::new(
        "xtask",
        message,
        "List each side as the job `kept` of `.github/workflows/ci.yml` does, the base at `--against` and the change at `HEAD`, and judge again.",
    )
}
