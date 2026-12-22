// SPDX-License-Identifier: Apache-2.0
//! What a model's suite holds, read from its source rather than from what
//! pytest collected, and the configurations of pytest that the stage never
//! reads.
//!
//! The suite holds every test function, as `TEST-016` reads them
//! ([`crate::known::facts`]), in each file pytest would collect under the
//! folders that `testpaths` names in the model's `pyproject.toml`, the model's
//! folder when it names none. Each must be a case of the run's report: a test
//! that the report does not hold was kept out of the run, whatever kept it
//! out (an `--ignore`, a `collect_ignore`, a hook), and is a finding that
//! names it. A parametrised test is one function and many cases; it is held
//! when the report has a case of its name with any parameters.
//!
//! The stage gives pytest the model's `pyproject.toml` as its configuration,
//! so that a `pytest.ini`, `.pytest.ini`, `tox.ini` or `setup.cfg` is never
//! read; one in the model's folder that configures pytest is refused all the
//! same ([`others`]), since a run by hand there would judge by other rules.

use std::collections::BTreeSet;
use std::path::Path;

use toml::de::{DeTable, DeValue};

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::junit;
use crate::known::configured::table;
use crate::known::facts;
use crate::known::weakened::{given, holds_tests, scanned};
use crate::system::System;

/// The files beside `pyproject.toml` that would configure pytest, each with
/// the heading that marks pytest's own section, or none when the whole file
/// is pytest's.
pub const OTHERS: [(&str, Option<&str>); 4] = [
    ("pytest.ini", None),
    (".pytest.ini", None),
    ("tox.ini", Some("[pytest]")),
    ("setup.cfg", Some("[tool:pytest]")),
];

/// Returns a finding for each file of [`OTHERS`] in the folder `model` that
/// configures pytest.
#[must_use]
pub fn others(context: &Context, system: &dyn System, model: &str) -> Vec<Finding> {
    OTHERS
        .iter()
        .filter_map(|(name, section)| {
            let text = system.read(&context.root.join(model).join(name)).ok()?;
            let line = match section {
                None => 1,
                Some(heading) => {
                    let at = text.lines().position(|line| line.trim() == *heading)?;
                    u32::try_from(at + 1).unwrap_or(u32::MAX)
                }
            };
            Some(Finding::new(
                Staged::Pytest,
                &format!("{model}/{name}"),
                line,
                &format!(
                    "`{name}` configures pytest beside `pyproject.toml`, which is the one configuration `verify` gives it, so a run by hand here judges by other rules"
                ),
                "Remove it, and set pytest's options in `[tool.pytest.ini_options]` of `pyproject.toml`, where `TEST-016` reads them",
            ))
        })
        .collect()
}

/// Returns a finding for each test of the model's source that the report
/// `xml` does not hold as a case.
///
/// # Errors
///
/// Returns the failure of ast-grep when the source cannot be read, or of
/// `uv` when the report cannot.
pub fn unrun(
    context: &Context,
    system: &dyn System,
    model: &str,
    xml: &str,
) -> Result<Vec<Finding>, Outcome> {
    let folder = context.root.join(model);
    let project = system
        .read(&folder.join("pyproject.toml"))
        .unwrap_or_default();
    let mut files = Vec::new();
    for path in testpaths(&project) {
        let start = if path == "." {
            folder.clone()
        } else {
            folder.join(path.trim_start_matches("./"))
        };
        walk(system, &start, &mut files);
    }
    let files: Vec<String> = files
        .iter()
        .map(|file| relative(&file.to_string_lossy(), &context.root))
        .filter(|file| {
            Path::new(file).extension().is_some_and(|ext| ext == "py") && holds_tests(file)
        })
        .collect();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let ran: BTreeSet<(String, String)> = junit::timed(xml)
        .map_err(|why| {
            Outcome::failed(ToolFailure::new(
                "uv",
                &format!("The report of `{model}` cannot be read: {why}"),
                &format!("Run `uv run pytest -q` in `{model}`, and read its report by hand."),
            ))
        })?
        .into_iter()
        .map(|case| (case.class, unparametrised(&case.name).to_owned()))
        .collect();
    let stdout = scanned(context, system, &facts::rules::over(&files), &files)?;
    let mut found = Vec::new();
    for (file, tests) in facts::tests(&stdout) {
        let file = given(file, &files, context);
        let Some(module) = file
            .strip_prefix(&format!("{model}/"))
            .and_then(|inner| inner.strip_suffix(".py"))
            .map(|inner| inner.replace('/', "."))
        else {
            continue;
        };
        for test in tests {
            if !ran.contains(&case(&module, &test.name)) {
                found.push(finding(model, &file, test.line, &test.name));
            }
        }
    }
    Ok(found)
}

/// The case that the report names for the test `name` of `module`: its
/// classes join the module's name, and the function is the case's name.
fn case(module: &str, name: &str) -> (String, String) {
    match name.rsplit_once("::") {
        Some((classes, function)) => (
            format!("{module}.{}", classes.replace("::", ".")),
            function.to_owned(),
        ),
        None => (module.to_owned(), name.to_owned()),
    }
}

/// A case's name without its parameters: `test_x[a-b]` is `test_x`.
fn unparametrised(name: &str) -> &str {
    name.split_once('[').map_or(name, |(function, _)| function)
}

fn finding(model: &str, file: &str, line: u32, name: &str) -> Finding {
    let inner = file.strip_prefix(&format!("{model}/")).unwrap_or(file);
    Finding::new(
        Staged::Pytest,
        file,
        line,
        &format!("The suite of `{model}` holds the test `{name}`, and the run did not run it"),
        &format!(
            "Run `uv run pytest {inner}::{name}` in `{model}` to read what keeps it out, and let it run; a test that must go is removed, with a `Test-Change` trailer that names it"
        ),
    )
}

/// The folders that `testpaths` names in the project's text, from the
/// model's folder; the folder itself when it names none.
#[must_use]
pub fn testpaths(project: &str) -> Vec<String> {
    let named = DeTable::parse(project).ok().and_then(|document| {
        let pytest =
            table(document.get_ref().get("tool")).and_then(|tool| table(tool.get("pytest")))?;
        let value = pytest
            .get("testpaths")
            .or_else(|| table(pytest.get("ini_options")).and_then(|ini| ini.get("testpaths")))?;
        Some(match value.get_ref() {
            DeValue::String(one) => one.split_whitespace().map(str::to_owned).collect(),
            DeValue::Array(list) => list
                .iter()
                .filter_map(|item| item.get_ref().as_str().map(str::to_owned))
                .collect(),
            DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Table(_) => Vec::new(),
        })
    });
    named
        .filter(|named: &Vec<String>| !named.is_empty())
        .unwrap_or_else(|| vec![".".to_owned()])
}

/// Gathers every file under `folder`, leaving out a folder whose name opens
/// with a dot, and `__pycache__`.
fn walk(system: &dyn System, folder: &Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in system.list(folder) {
        let name = entry
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        let inside = system.list(&entry);
        if inside.is_empty() {
            files.push(entry);
        } else {
            walk(system, &entry, files);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{case, testpaths, unparametrised};

    /// A test's case joins its classes to its module, and drops its parameters.
    ///
    /// Scenario: the test `test_y` of the class `Inner` inside `TestGroup` of
    /// the module `tests.test_x`; the test `test_z` of that module, in no
    /// class; and the name `test_y` with parameters that hold brackets, and
    /// without.
    ///
    /// Expected behavior:
    /// - the first case is the class `tests.test_x.TestGroup.Inner` and the
    ///   name `test_y`;
    /// - the second is the class `tests.test_x` and the name `test_z`;
    /// - `test_y` with its parameters is `test_y`, and without them stays
    ///   `test_y`.
    #[test]
    fn a_test_s_case_joins_its_classes_to_its_module_and_drops_its_parameters() {
        assert_eq!(
            case("tests.test_x", "TestGroup::Inner::test_y"),
            (
                "tests.test_x.TestGroup.Inner".to_owned(),
                "test_y".to_owned()
            )
        );
        assert_eq!(
            case("tests.test_x", "test_z"),
            ("tests.test_x".to_owned(), "test_z".to_owned())
        );
        assert_eq!(unparametrised("test_y[a-b[c]]"), "test_y");
        assert_eq!(unparametrised("test_y"), "test_y");
    }

    /// `testpaths` are read from either table of pytest, and are the model's
    /// folder when none is set.
    ///
    /// Scenario: four projects: one whose `[tool.pytest.ini_options]` lists
    /// `tests` and `more`; one whose `[tool.pytest]` gives `a b` as a string;
    /// one with no table of pytest; and one that is not TOML.
    ///
    /// Expected behavior:
    /// - the first gives `tests` and `more`;
    /// - the second gives `a` and `b`;
    /// - the project with no table gives the folder itself;
    /// - the text that is not TOML gives the folder itself.
    #[test]
    fn testpaths_are_read_from_either_table_and_default_to_the_folder() {
        assert_eq!(
            testpaths("[tool.pytest.ini_options]\ntestpaths = [\"tests\", \"more\"]\n"),
            ["tests", "more"]
        );
        assert_eq!(
            testpaths("[tool.pytest]\ntestpaths = \"a b\"\n"),
            ["a", "b"]
        );
        assert_eq!(testpaths("[project]\nname = \"m\"\n"), ["."]);
        assert_eq!(testpaths("not toml ["), ["."]);
    }
}
