// SPDX-License-Identifier: Apache-2.0
//! A test of a model's suite that the run holds as expected to fail, or as
//! passing though expected to fail: neither result is one a failure would
//! change, so neither is a test that ran. The models hold no such test, so
//! each is a finding of the stage, as a skipped one is.
//!
//! pytest's report holds an expected failure as a case whose `<skipped>` has
//! the type `pytest.xfail`, and each is named; it holds a test that passed
//! though expected to fail as any passing case, so those are counted from
//! pytest's last line of counts.

use quick_xml::Reader;
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};

use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::stage::tool::at_file;

/// The type of a `<skipped>` that pytest writes for an expected failure.
const XFAIL: &str = "pytest.xfail";

/// Holds one case that the report holds as expected to fail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expected {
    /// Its file, from the model's folder, when the report gives it.
    pub file: Option<String>,
    /// Its line, counted from 1, when the report gives it.
    pub line: Option<u32>,
    /// Its name.
    pub name: String,
}

/// Returns each case of `xml` that pytest holds as expected to fail.
///
/// # Errors
///
/// Returns the reader's reason when `xml` is not well formed.
pub fn xfailed(xml: &str) -> Result<Vec<Expected>, String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut case: Option<Expected> = None;
    loop {
        let event = reader.read_event().map_err(|error| {
            format!(
                "the report is not well formed at byte {}: {error}",
                reader.error_position()
            )
        })?;
        match event {
            Event::Eof => return Ok(found),
            Event::Start(tag) if tag.name().as_ref() == "testcase" => {
                case = Some(Expected {
                    file: attribute(&tag, "file"),
                    // pytest counts a case's line from 0.
                    line: attribute(&tag, "line")
                        .and_then(|line| line.parse::<u32>().ok())
                        .map(|line| line.saturating_add(1)),
                    name: attribute(&tag, "name").unwrap_or_default(),
                });
            }
            Event::End(tag) if tag.name().as_ref() == "testcase" => case = None,
            Event::Start(tag) | Event::Empty(tag)
                if tag.name().as_ref() == "skipped"
                    && attribute(&tag, "type").as_deref() == Some(XFAIL) =>
            {
                if let Some(expected) = case.take() {
                    found.push(expected);
                }
            }
            Event::Start(_)
            | Event::End(_)
            | Event::Empty(_)
            | Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_)
            | Event::GeneralRef(_) => {}
        }
    }
}

/// The value of `name` on `tag`, its entities resolved.
fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    let found = tag.try_get_attribute(name).ok()??;
    found
        .normalized_value(XmlVersion::Implicit1_0)
        .ok()
        .map(std::borrow::Cow::into_owned)
}

/// Returns how many tests pytest's last line of counts says passed though
/// expected to fail.
#[must_use]
pub fn xpassed(stdout: &str) -> u64 {
    stdout
        .lines()
        .rev()
        .find(|line| super::counts(line).is_some())
        .map_or(0, |line| {
            line.trim()
                .trim_matches('=')
                .split(", ")
                .filter_map(|part| part.trim().split_once(' '))
                .filter(|(_, word)| word.starts_with("xpassed"))
                .filter_map(|(number, _)| number.parse::<u64>().ok())
                .sum()
        })
}

/// Returns a finding for each test of the model at `model` that the report
/// `xml` holds as expected to fail, and one that counts those that passed
/// though expected to fail, from pytest's printed `stdout`.
///
/// # Errors
///
/// Returns the reader's reason when `xml` is not well formed.
pub fn findings(model: &str, xml: &str, stdout: &str) -> Result<Vec<Finding>, String> {
    let mut found: Vec<Finding> = xfailed(xml)?
        .into_iter()
        .map(|expected| {
            let (path, line) = expected.file.as_ref().map_or_else(
                || (format!("{model}/pyproject.toml"), 1),
                |file| (format!("{model}/{file}"), expected.line.unwrap_or(1)),
            );
            let name = &expected.name;
            Finding::new(
                Staged::Pytest,
                &path,
                line,
                &format!("The test `{name}` is expected to fail, so the run holds no result of it"),
                "Remove what marks it expected to fail, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it",
            )
        })
        .collect();
    let passed = xpassed(stdout);
    if passed > 0 {
        found.push(at_file(
            Staged::Pytest,
            &format!("{model}/pyproject.toml"),
            &format!(
                "The suite of `{model}` holds {passed} test(s) that passed though expected to fail, so the run holds no result of them"
            ),
            &format!(
                "Run `uv run pytest -q -rX` in `{model}` to read which, and remove what marks them expected to fail"
            ),
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{findings, xpassed};

    /// The case of the synopsis's report that pytest held as expected to
    /// fail, and one that passed, cut to their tags.
    const REPORT: &str = r#"<testsuites><testsuite name="pytest"><testcase classname="tests.test_synopsis" name="test_no_rule_reads" file="tests/test_synopsis.py" line="53" time="0.001"><skipped type="pytest.xfail" message="planted" /></testcase><testcase classname="tests.test_synopsis" name="test_passes" file="tests/test_synopsis.py" line="28" time="0.001" /><testcase classname="tests.test_x" name="test_skipped" file="tests/test_x.py" line="3" time="0.0"><skipped type="pytest.skip" message="later" /></testcase></testsuite></testsuites>"#;

    /// A test held as expected to fail is named, and those that passed though
    /// expected to fail are counted.
    ///
    /// Scenario: the report of the suite of `models/m` with one case held as
    /// expected to fail, at line 53 as pytest counts from 0, one case that
    /// passed, and one skipped case; and pytest's last line, which counts 3
    /// that passed though expected to fail. Then a last line with no such
    /// count, a report with no case, and a report that is not well formed.
    ///
    /// Expected behavior:
    /// - the findings are, in order, at line 54 of the test's file in
    ///   `models/m`, and at line 1 of `models/m/pyproject.toml` for the 3
    ///   counted, and no other: not the skipped case;
    /// - a last line with no such count counts 0;
    /// - the report with no case and a line of one passing gives no finding;
    /// - the report that is not well formed is refused.
    #[test]
    fn an_expected_failure_is_named_and_those_that_passed_though_expected_are_counted() {
        let found: Vec<String> = findings(
            "models/m",
            REPORT,
            "x\n449 passed, 3 xpassed, 1 xfailed in 2.0s\n",
        )
        .unwrap_or_default()
        .iter()
        .map(|found| format!("{}:{}", found.path, found.line))
        .collect();

        assert_eq!(
            found,
            [
                "models/m/tests/test_synopsis.py:54",
                "models/m/pyproject.toml:1"
            ]
        );
        assert_eq!(xpassed("453 passed in 1.0s\n"), 0);
        assert_eq!(
            findings("models/m", "<testsuites/>", "1 passed in 0.1s\n"),
            Ok(Vec::new())
        );
        assert!(findings("models/m", "<a></b>", "").is_err());
    }
}
