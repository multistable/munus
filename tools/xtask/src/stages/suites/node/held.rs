// SPDX-License-Identifier: Apache-2.0
//! What a TypeScript member's suite holds, read from its source rather than from what Node ran.
//!
//! The suite holds every test, as `TEST-016` reads them ([`crate::known::facts`]), in each file
//! that the stage's pattern names ([`super::TESTS`]). Each must be a case of the run's report, by
//! its file and its name: a test that the report does not hold did not run, whatever kept it out
//! (its file threw while it loaded, a test beside it was marked `only`), and is a finding that
//! names it. A test with subtests is reported as a suite, not a case, and so is one too, its
//! finding saying so; `TEST-029` refuses a subtest, and every other shape of a test but the one
//! the facts read, as far as it can see them.
//!
//! A test that its source marks to be skipped or expected to fail counts as a skip, as the facts
//! read it: one whose case passed is a finding too, since a test expected to fail that fails is
//! reported as passing, and the run holds no result of it. One whose case was skipped or failed
//! is the stage's finding already.
//!
//! The converse holds too: each case of the report that neither failed nor was skipped must be a
//! test the facts read, by its file and its name. Else it is one of two things:
//! - the file's own case, named by the file's path from the member's folder: Node writes one for
//!   a test file whose process registered no test (passing) or ended badly (failed, with its exit
//!   code). A passing one is a finding, since the file ran no test;
//! - a case that no test of the source is, which ran all the same: a subtest, or a test or a group
//!   called by another name, however it was reached (an alias of the context, `require`,
//!   `import()`, another file's re-export). It is a finding that names it.
//!
//! A test is read before a file's own case, so a test named by its file's path is a test. A
//! subtest by a destructured context fails by itself, so the stage finds it already.
//!
//! On the oldest Node the member promises (`ci floor`), Node 22, the report names no case's file:
//! there a test is matched by its name alone, counted, each name of the source to be held by the
//! report as many times as the source holds it, the first tests of a name in the order the facts
//! read them taken as the ones that ran. The converse is left to the run on the pin `node`, whose
//! report names each case's file.

// jscpd:ignore-start: imports alone, as the reader of pytest's suite takes them, since both read the facts of `TEST-016`
use std::collections::{BTreeMap, BTreeSet};

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::junit;
use crate::known::facts;
use crate::known::weakened::{given, scanned};
use crate::system::System;
// jscpd:ignore-end

/// The line of each test of the source, by its file from the root and its name as Node's report
/// gives it ([`key`]).
pub type Lines = BTreeMap<(String, String), u32>;

/// A test's name as it is matched between the source and the report: its text, each tab and
/// carriage return as a space. Node writes both into the report as they are, and a reader of XML
/// reads each as a space in an attribute; a newline it writes as a reference, kept.
#[must_use]
pub fn key(name: &str) -> String {
    name.replace(['\t', '\r'], " ")
}

/// Returns a finding for each test of the source of the member at `project` that the report `xml`
/// holds no case of, or that its source marks to be skipped though its case passed, or that
/// another test of its file has the name of; for each case of the report that passed and is no
/// test of the source; and the line of each test. A case is matched to a test by its file and its
/// name as its string says it ([`key`]).
///
/// # Errors
///
/// Returns the stage's failure when the report cannot be read, or when ast-grep cannot read the
/// source.
pub fn unrun(
    context: &Context,
    system: &dyn System,
    (project, on): (&str, super::On),
    xml: &str,
) -> Result<(Vec<Finding>, Lines), Outcome> {
    let files = files(context, system, project);
    if files.is_empty() {
        return Ok((Vec::new(), Lines::new()));
    }
    let unreadable = |why: String| {
        Outcome::failed(ToolFailure::new(
            "node",
            &format!("The report of `{project}` cannot be read: {why}"),
            &format!("Run `node --test` in `{project}`, and read its report by hand."),
        ))
    };
    let at = |file: Option<String>, name: &str| Some((relative(&file?, &context.root), key(name)));
    let timed = junit::timed(xml).map_err(unreadable)?;
    // On the floor, how many cases the report holds of each name; none names its file there.
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    for case in &timed {
        *named.entry(key(&case.name)).or_default() += 1;
    }
    let cases: Vec<(String, String)> = (timed.into_iter())
        .filter_map(|case| Some((relative(&case.file?, &context.root), case.name)))
        .collect();
    let ran: BTreeSet<(String, String)> = (cases.iter())
        .map(|(file, name)| (file.clone(), key(name)))
        .collect();
    let failed = junit::failed(xml).map_err(unreadable)?;
    let skipped = junit::skipped(xml).map_err(unreadable)?;
    let left_names: BTreeSet<String> = (failed.iter().map(|case| key(&case.name)))
        .chain(skipped.iter().map(|case| key(&case.name)))
        .collect();
    let left_out: BTreeSet<(String, String)> = (failed.into_iter())
        .filter_map(|case| at(case.file, &case.name))
        .chain(
            skipped
                .into_iter()
                .filter_map(|case| at(case.file, &case.name)),
        )
        .collect();
    let stdout = scanned(context, system, &facts::rules::over(&files), &files)?;
    let mut found = Vec::new();
    let mut lines = Lines::new();
    for (file, tests) in facts::tests(&stdout) {
        let file = given(file, &files, context);
        for test in tests {
            let said = test.said.as_deref().unwrap_or(&test.name);
            let case = (file.clone(), key(said));
            if let Some(first) = lines.insert(case.clone(), test.line) {
                // The first keeps its line, so that a finding by the name is at the first.
                lines.insert(case.clone(), first);
                found.push(twin(&file, (first, test.line), said));
            }
            let (held, left) = match on {
                super::On::Pin => (ran.contains(&case), left_out.contains(&case)),
                super::On::Floor => (
                    named.get_mut(&case.1).is_some_and(|count| {
                        let held = *count > 0;
                        *count = count.saturating_sub(1);
                        held
                    }),
                    left_names.contains(&case.1),
                ),
            };
            if !held {
                found.push(finding((project, on), &file, test.line, said));
            } else if test.skipped && !left {
                found.push(marked(&file, test.line, said));
            }
        }
    }
    for (file, name) in &cases {
        let case = (file.clone(), key(name));
        if lines.contains_key(&case) || left_out.contains(&case) {
            continue;
        }
        let own = file.strip_prefix(&format!("{project}/")) == Some(case.1.as_str());
        found.push(if own { idle(file) } else { unread(file, name) });
    }
    Ok((found, lines))
}

/// The test files of the member at `project` that the stage's pattern names ([`super::TESTS`]),
/// from the root, in the order Node runs them: by name.
#[must_use]
pub fn files(context: &Context, system: &dyn System, project: &str) -> Vec<String> {
    let (folder, pattern) = super::TESTS.split_once('/').unwrap_or(("", super::TESTS));
    let ending = pattern.trim_start_matches('*');
    let mut files: Vec<String> = system
        .list(&context.root.join(project).join(folder))
        .iter()
        .map(|file| relative(&file.to_string_lossy(), &context.root))
        .filter(|file| file.ends_with(ending))
        .collect();
    files.sort();
    files
}

/// Returns a finding for each test file of the member at `project` that is not directly in its
/// `tests/`, where the stage's pattern finds the tests ([`super::TESTS`]): the run does not run
/// it. The member is walked whole but for `node_modules`, which holds other packages' files.
#[must_use]
pub fn misplaced(context: &Context, system: &dyn System, project: &str) -> Vec<Finding> {
    let (folder, pattern) = super::TESTS.split_once('/').unwrap_or(("", super::TESTS));
    let ending = pattern.trim_start_matches('*');
    let home = context.root.join(project).join(folder);
    let mut found = Vec::new();
    let mut folders = vec![context.root.join(project)];
    while let Some(walked) = folders.pop() {
        for entry in system.list(&walked) {
            let name = entry
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            match name.as_deref() {
                Some(name) if name.ends_with(ending) => {
                    if entry.parent() != Some(home.as_path()) {
                        let file = relative(&entry.to_string_lossy(), &context.root);
                        found.push(outside(project, folder, &file));
                    }
                }
                Some("node_modules") | None => {}
                Some(_) => folders.push(entry),
            }
        }
    }
    found.sort_by(|one, other| one.path.cmp(&other.path));
    found
}

/// The finding for the test file `file`, which is not directly in the folder `folder` of
/// `project`.
fn outside(project: &str, folder: &str, file: &str) -> Finding {
    Finding::new(
        Staged::Node,
        file,
        1,
        &format!(
            "The test file is not directly in `{project}/{folder}/`, where the member's tests live, so the run does not run it"
        ),
        &format!(
            "Move it into `{project}/{folder}/`, beside the member's other test files and in no folder of its own: the stage runs `{}` there",
            super::TESTS
        ),
    )
}

/// The finding for the test `name` at the second of `lines` of `file`, whose first is a test of
/// the same name.
fn twin(file: &str, (first, line): (u32, u32), name: &str) -> Finding {
    Finding::new(
        Staged::Node,
        file,
        line,
        &format!(
            "The test `{name}` has the name of the test at line {first} of its file, so the run cannot tell their cases apart"
        ),
        "Rename one of them, so that each test of a file has its own name",
    )
}

/// The finding for the test `name` at `line` of `file`, which its source marks to be skipped or
/// expected to fail, and whose case passed.
fn marked(file: &str, line: u32, name: &str) -> Finding {
    Finding::new(
        Staged::Node,
        file,
        line,
        &format!(
            "The test `{name}` is marked in its source to be skipped or expected to fail, so the run holds no result of it"
        ),
        "Remove what marks it, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it",
    )
}

/// The finding for the test file `file`, whose own case passed: its process registered no test.
fn idle(file: &str) -> Finding {
    Finding::new(
        Staged::Node,
        file,
        1,
        "The test file ran no test: Node reported the file's own run as its one case",
        "Write its tests as `test(\"<name>\", …)` calls standing at its top level, or remove the file",
    )
}

/// The finding for the case `name` of `file`, which passed and is no test of the source as the
/// facts read it.
fn unread(file: &str, name: &str) -> Finding {
    Finding::new(
        Staged::Node,
        file,
        1,
        &format!(
            "The run holds the case `{name}`, which is no test of its file as the stage and `TEST-016` read them: a subtest, or a test or a group called by another name"
        ),
        &format!(
            "Write it as a test of its own, `test(\"{name}\", …)`, a statement at its file's top level named by a plain string, with `test` imported by its own name from `node:test`"
        ),
    )
}

/// The finding for the test `name` at `line` of `file`, which the run of `project` did not run, or
/// ran as a group, on `on`.
fn finding((project, on): (&str, super::On), file: &str, line: u32, name: &str) -> Finding {
    let inner = file.strip_prefix(&format!("{project}/")).unwrap_or(file);
    Finding::new(
        Staged::Node,
        file,
        line,
        &format!(
            "The suite of `{project}` holds the test `{name}`, and the report holds no case of it: the run did not run it, or ran it as a group of subtests"
        ),
        &format!(
            "Run `{}` in `{project}` to read what keeps it out, and let it run as a test with no subtest; a test that must go is removed, with a `Test-Change` trailer that names it",
            super::by_hand(inner, on)
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::key;

    /// A test's name is matched to its case with each tab and carriage return read as a space, as
    /// a reader of XML reads each in the report's attribute.
    ///
    /// Scenario: the name `tab\there cr\rend`, and the plain `plain words`.
    ///
    /// Expected behavior:
    /// - the first is matched as `tab here cr end`; the second as it is.
    #[test]
    fn a_tab_and_a_carriage_return_in_a_name_are_each_read_as_a_space() {
        assert_eq!(key("tab\there cr\rend"), "tab here cr end");
        assert_eq!(key("plain words"), "plain words");
    }
}
