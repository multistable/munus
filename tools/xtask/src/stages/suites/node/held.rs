// SPDX-License-Identifier: Apache-2.0
//! What a TypeScript member's suite holds, read from its source rather than from what Node ran.
//!
//! The suite holds every test, as `TEST-016` reads them ([`crate::known::facts`]), in each file
//! that the stage's pattern names ([`super::TESTS`]). Each must be a case of the run's report, at
//! its file's top level and by its name: a test that the report does not hold did not run,
//! whatever kept it out (its file threw while it loaded, a test beside it was marked `only`), and
//! is a finding that names it. A test with subtests is reported as a suite, not a case, and so is
//! one too; the member writes none.

use std::collections::BTreeSet;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::junit;
use crate::known::facts;
use crate::known::weakened::{given, scanned};
use crate::system::System;

/// The `classname` that Node's report gives a case at its file's top level.
const TOP: &str = "test";

/// Returns a finding for each test of the source of the member at `project` that the report `xml`
/// holds no case of. A case's name is matched as the test's is read, each space as `_`.
///
/// # Errors
///
/// Returns the stage's failure when the report cannot be read, or when ast-grep cannot read the
/// source.
pub fn unrun(
    context: &Context,
    system: &dyn System,
    project: &str,
    xml: &str,
) -> Result<Vec<Finding>, Outcome> {
    let (folder, pattern) = super::TESTS.split_once('/').unwrap_or(("", super::TESTS));
    let ending = pattern.trim_start_matches('*');
    let files: Vec<String> = system
        .list(&context.root.join(project).join(folder))
        .iter()
        .map(|file| relative(&file.to_string_lossy(), &context.root))
        .filter(|file| file.ends_with(ending))
        .collect();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let ran: BTreeSet<(String, String)> = junit::timed(xml)
        .map_err(|why| {
            Outcome::failed(ToolFailure::new(
                "node",
                &format!("The report of `{project}` cannot be read: {why}"),
                &format!("Run `node --test` in `{project}`, and read its report by hand."),
            ))
        })?
        .into_iter()
        .filter(|case| case.class == TOP)
        .filter_map(|case| {
            let file = relative(&case.file?, &context.root);
            Some((file, case.name.replace(' ', "_")))
        })
        .collect();
    let stdout = scanned(context, system, &facts::rules::over(&files), &files)?;
    let mut found = Vec::new();
    for (file, tests) in facts::tests(&stdout) {
        let file = given(file, &files, context);
        for test in tests {
            if !ran.contains(&(file.clone(), test.name.clone())) {
                found.push(finding(project, &file, test.line, &test.name));
            }
        }
    }
    Ok(found)
}

/// The finding for the test `name` at `line` of `file`, which the run of `project` did not run.
fn finding(project: &str, file: &str, line: u32, name: &str) -> Finding {
    let inner = file.strip_prefix(&format!("{project}/")).unwrap_or(file);
    Finding::new(
        Staged::Node,
        file,
        line,
        &format!("The suite of `{project}` holds the test `{name}`, and the run did not run it"),
        &format!(
            "Run `node --test {inner}` in `{project}` to read what keeps it out, and let it run; a test that must go is removed, with a `Test-Change` trailer that names it"
        ),
    )
}
