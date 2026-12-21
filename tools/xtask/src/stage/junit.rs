// SPDX-License-Identifier: Apache-2.0
//! Reads the failed cases of a `JUnit` report, as nextest and pytest write it,
//! and how long each case ran, with `quick-xml`'s reader of events.
//!
//! A case is a `<testcase>`; it failed when it holds a `<failure>` or an
//! `<error>`, whose `message` and text, CDATA and references included, are
//! kept as the report says them, and it did not run when it holds a
//! `<skipped>`.

use std::borrow::Cow;
use std::time::Duration;

use quick_xml::Reader;
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};

/// Holds one test that failed or could not run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Failed {
    /// The case's `classname`: nextest's binary, or pytest's module.
    pub class: String,
    /// The case's `name`.
    pub name: String,
    /// The file that pytest names in `file`, from where it ran.
    pub file: Option<String>,
    /// The line that pytest names in `line`, counted from 0.
    pub line: Option<u32>,
    /// The failure's `message`.
    pub message: String,
    /// The failure's text: the output or the traceback.
    pub text: String,
}

/// Where the reader stands inside a case.
enum Inside {
    /// In no case.
    Nothing,
    /// In a case that has shown no failure yet.
    Case(Failed),
    /// In a case's `<failure>` or `<error>`, gathering its text.
    Failure(Failed),
    /// In a case, after its failure.
    FailedCase(Failed),
}

/// Returns every case of `xml` that holds a `<failure>` or an `<error>`.
///
/// # Errors
///
/// Returns the reader's reason, with its position, when `xml` is not well
/// formed.
pub fn failed(xml: &str) -> Result<Vec<Failed>, String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut inside = Inside::Nothing;
    loop {
        let event = reader.read_event().map_err(|error| {
            format!(
                "the report is not well formed at byte {}: {error}",
                reader.error_position()
            )
        })?;
        inside = match (inside, event) {
            (_, Event::Eof) => return Ok(found),
            (Inside::Nothing, Event::Start(tag)) if is(&tag, "testcase") => {
                Inside::Case(case(&tag)?)
            }
            (Inside::Case(case), Event::Start(tag)) if is_failure(&tag) => {
                Inside::Failure(with_message(case, &tag)?)
            }
            (Inside::Case(case), Event::Empty(tag)) if is_failure(&tag) => {
                Inside::FailedCase(with_message(case, &tag)?)
            }
            (Inside::Failure(mut case), Event::Text(text)) => {
                case.text.push_str(&text.xml10_content());
                Inside::Failure(case)
            }
            (Inside::Failure(mut case), Event::CData(data)) => {
                case.text.push_str(&data.xml10_content());
                Inside::Failure(case)
            }
            (Inside::Failure(mut case), Event::GeneralRef(reference)) => {
                case.text.push_str(&resolve(&reference)?);
                Inside::Failure(case)
            }
            (Inside::Failure(case), Event::End(_)) => Inside::FailedCase(case),
            (Inside::FailedCase(case), Event::End(tag)) if tag.name().as_ref() == "testcase" => {
                found.push(case);
                Inside::Nothing
            }
            (Inside::Case(_), Event::End(tag)) if tag.name().as_ref() == "testcase" => {
                Inside::Nothing
            }
            // Every other event, such as a passed case's empty tag, the
            // suites around the cases or a case's captured output, carries
            // nothing that a failed case is read from.
            (state, _) => state,
        };
    }
}

fn is(tag: &BytesStart<'_>, name: &str) -> bool {
    tag.name().as_ref() == name
}

fn is_failure(tag: &BytesStart<'_>) -> bool {
    is(tag, "failure") || is(tag, "error")
}

fn case(tag: &BytesStart<'_>) -> Result<Failed, String> {
    Ok(Failed {
        class: attribute(tag, "classname")?.unwrap_or_default(),
        name: attribute(tag, "name")?.unwrap_or_default(),
        file: attribute(tag, "file")?,
        // A line that is not a number is as if pytest had named none.
        line: attribute(tag, "line")?.and_then(|line| line.parse().ok()),
        ..Failed::default()
    })
}

fn with_message(mut case: Failed, tag: &BytesStart<'_>) -> Result<Failed, String> {
    case.message = attribute(tag, "message")?.unwrap_or_default();
    Ok(case)
}

/// The value of one attribute, its references resolved.
fn attribute(tag: &BytesStart<'_>, name: &str) -> Result<Option<String>, String> {
    let found = tag
        .try_get_attribute(name)
        .map_err(|error| format!("the attribute `{name}` cannot be read: {error}"))?;
    found
        .map(|value| {
            value
                .normalized_value(XmlVersion::Implicit1_0)
                .map(Cow::into_owned)
                .map_err(|error| format!("the attribute `{name}` cannot be read: {error}"))
        })
        .transpose()
}

/// Holds one case that its run skipped, or left to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// The case's `name`.
    pub name: String,
    /// The file that the report names in `file`.
    pub file: Option<String>,
    /// The case's `line`, as the report gives it: pytest counts from 0, and Node gives none.
    pub line: Option<u32>,
    /// The `<skipped>`'s `type`, such as Node's `skipped` or `todo`.
    pub kind: String,
    /// The `<skipped>`'s `message`.
    pub message: String,
}

/// Returns every case of `xml` that holds a `<skipped>`, with its type and message.
///
/// # Errors
///
/// Returns the reader's reason, with its position, when `xml` is not well
/// formed.
pub fn skipped(xml: &str) -> Result<Vec<Skipped>, String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut case: Option<Skipped> = None;
    loop {
        let event = reader.read_event().map_err(|error| {
            format!(
                "the report is not well formed at byte {}: {error}",
                reader.error_position()
            )
        })?;
        match event {
            Event::Eof => return Ok(found),
            Event::Start(tag) if is(&tag, "testcase") => {
                case = Some(Skipped {
                    name: attribute(&tag, "name")?.unwrap_or_default(),
                    file: attribute(&tag, "file")?,
                    line: attribute(&tag, "line")?.and_then(|line| line.parse().ok()),
                    ..Skipped::default()
                });
            }
            Event::End(tag) if tag.name().as_ref() == "testcase" => case = None,
            Event::Start(tag) | Event::Empty(tag) if is(&tag, "skipped") => {
                if let Some(mut skipped) = case.take() {
                    skipped.kind = attribute(&tag, "type")?.unwrap_or_default();
                    skipped.message = attribute(&tag, "message")?.unwrap_or_default();
                    found.push(skipped);
                }
            }
            // Every other event, such as a case with no `<skipped>`, carries
            // nothing that a skipped case is read from.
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

/// Holds how long one case of a report ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timed {
    /// The case's `classname`: nextest's binary.
    pub class: String,
    /// The case's `name`.
    pub name: String,
    /// The file that the report names in `file`.
    pub file: Option<String>,
    /// The case's `time`, which the report gives in seconds.
    pub took: Duration,
}

/// Returns every case of `xml` that gives its time, failed or passed. A time
/// that is not a number of seconds is as if the report had given none.
///
/// # Errors
///
/// Returns the reader's reason, with its position, when `xml` is not well
/// formed.
pub fn timed(xml: &str) -> Result<Vec<Timed>, String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    loop {
        let event = reader.read_event().map_err(|error| {
            format!(
                "the report is not well formed at byte {}: {error}",
                reader.error_position()
            )
        })?;
        if let Event::Eof = event {
            return Ok(found);
        }
        // Every event but a case's tag carries no case's time.
        let (Event::Start(tag) | Event::Empty(tag)) = event else {
            continue;
        };
        if !is(&tag, "testcase") {
            continue;
        }
        let took = attribute(&tag, "time")?
            .and_then(|time| time.parse::<f64>().ok())
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok());
        if let Some(took) = took {
            found.push(Timed {
                class: attribute(&tag, "classname")?.unwrap_or_default(),
                name: attribute(&tag, "name")?.unwrap_or_default(),
                file: attribute(&tag, "file")?,
                took,
            });
        }
    }
}

/// The text of a reference in a failure's text: one of XML's five named
/// entities, or a numbered character.
fn resolve(reference: &BytesRef<'_>) -> Result<String, String> {
    let name = reference.xml10_content();
    if let Some(text) = resolve_predefined_entity(&name) {
        return Ok(text.to_owned());
    }
    match reference.resolve_char_ref() {
        Ok(Some(character)) => Ok(character.to_string()),
        Ok(None) => Err(format!("the report names the unknown entity `&{name};`")),
        Err(error) => Err(format!(
            "the report holds the reference `&{name};`, which is no character: {error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{failed, timed};
    use std::time::Duration;

    /// The report that nextest 0.9.152 wrote for a crate with two failing
    /// tests and one passing, as it wrote it.
    const NEXTEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="3" skipped="0" failures="2" errors="0" uuid="8c3f4332-cf4e-4364-a357-62c527da9e75" timestamp="2026-11-19T00:45:28.664+00:00" time="0.013">
    <testsuite name="a::outer" tests="1" skipped="0" errors="0" failures="1">
        <testcase name="outer" classname="a::outer" timestamp="2026-11-19T00:45:28.665+00:00" time="0.011">
            <failure message="thread &apos;outer&apos; (17917390) panicked at a/tests/outer.rs:3:5" type="test failure with exit code 101">thread &apos;outer&apos; (17917390) panicked at a/tests/outer.rs:3:5:
assertion failed: false
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace</failure>
            <system-out>
running 1 test
test outer ... FAILED

failures:

failures:
    outer

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

</system-out>
            <system-err>
thread &apos;outer&apos; (17917390) panicked at a/tests/outer.rs:3:5:
assertion failed: false
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
</system-err>
        </testcase>
    </testsuite>
    <testsuite name="a" tests="2" skipped="0" errors="0" failures="1">
        <testcase name="tests::fails" classname="a" timestamp="2026-11-19T00:45:28.665+00:00" time="0.011">
            <failure message="thread &apos;tests::fails&apos; (17917391) panicked at a/src/lib.rs:27:9" type="test failure with exit code 101">thread &apos;tests::fails&apos; (17917391) panicked at a/src/lib.rs:27:9:
assertion `left == right` failed: one and one
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace</failure>
            <system-out>
running 1 test
test tests::fails ... FAILED
</system-out>
        </testcase>
        <testcase name="tests::passes" classname="a" timestamp="2026-11-19T00:45:28.665+00:00" time="0.013"/>
    </testsuite>
</testsuites>"#;

    /// The report that pytest wrote for a model with one planted failure,
    /// cut to that case and one passing case, its host's name replaced.
    const PYTEST: &str = r#"<?xml version="1.0" encoding="utf-8"?><testsuites name="pytest tests"><testsuite name="pytest" errors="0" failures="1" skipped="0" tests="117" time="10.913" timestamp="2026-11-19T00:21:41.635690+00:00" hostname="host.local"><testcase classname="tests.test_decisions" name="test_planted" file="tests/test_decisions.py" line="31" time="0.000"><failure message="assert 1 == 2">def test_planted():
&gt;       assert 1 == 2
E       assert 1 == 2

tests/test_decisions.py:33: AssertionError</failure></testcase><testcase classname="tests.test_decisions" name="test_a_child_is_never_given_more_than_its_parent_has_left" file="tests/test_decisions.py" line="35" time="0.001" /></testsuite></testsuites>"#;

    /// nextest's report gives each failed case, with its message and its text.
    ///
    /// Scenario: the report that nextest wrote for a crate with two failing
    /// tests, `outer` of the binary `a::outer` and `tests::fails` of the
    /// library `a`, whose assertion of `left == right` failed at line 27 of its
    /// file, and one passing test.
    ///
    /// Expected behavior:
    /// - the failed cases are `outer` of `a::outer` and `tests::fails` of `a`,
    ///   in that order;
    /// - the second's message is the line that says where its thread panicked,
    ///   the report's escaped apostrophes around its name read as apostrophes;
    /// - the second's text opens with that line, then the failed assertion with
    ///   its message.
    #[test]
    fn nextest_s_report_gives_each_failed_case_with_its_message_and_text() {
        let cases = failed(NEXTEST).expect("the report is well formed");

        let names: Vec<(&str, &str)> = cases
            .iter()
            .map(|case| (case.class.as_str(), case.name.as_str()))
            .collect();
        assert_eq!(names, [("a::outer", "outer"), ("a", "tests::fails")]);
        assert_eq!(
            cases[1].message,
            "thread 'tests::fails' (17917391) panicked at a/src/lib.rs:27:9"
        );
        assert!(cases[1].text.starts_with("thread 'tests::fails' (17917391) panicked at a/src/lib.rs:27:9:\nassertion `left == right` failed: one and one\n"));
    }

    /// pytest's report gives the failed case with its file, its line and its
    /// traceback.
    ///
    /// Scenario: the report that pytest wrote for a model with one planted
    /// failure, `test_planted` at line 31 of `tests/test_decisions.py`, whose
    /// assertion `1 == 2` failed, and one passing case.
    ///
    /// Expected behavior:
    /// - one case failed;
    /// - its file is `tests/test_decisions.py`, and its line 31;
    /// - its message is `assert 1 == 2`;
    /// - its text holds the line of the assertion, its `>` read as written;
    /// - its text ends with the place of the `AssertionError`, line 33.
    #[test]
    fn pytest_s_report_gives_the_case_with_its_file_line_and_traceback() {
        let cases = failed(PYTEST).expect("the report is well formed");

        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].file.as_deref(), Some("tests/test_decisions.py"));
        assert_eq!(cases[0].line, Some(31));
        assert_eq!(cases[0].message, "assert 1 == 2");
        assert!(cases[0].text.contains(">       assert 1 == 2\n"));
        assert!(
            cases[0]
                .text
                .ends_with("tests/test_decisions.py:33: AssertionError")
        );
    }

    /// The escapes, an ampersand and a section of character data in a failure
    /// are read as written.
    ///
    /// Scenario: a failed case whose message holds escaped quotes, an ampersand
    /// and apostrophes, and whose text holds an escaped `<`, an ampersand, a
    /// character by its number, and a section of character data with a tag, an
    /// ampersand and quotes.
    ///
    /// Expected behavior:
    /// - the message reads `expected "a & b", got 'c'`;
    /// - the text reads `left < right & A raw <tag> & "quotes" end`.
    #[test]
    fn escapes_an_ampersand_and_cdata_in_a_failure_are_read_as_written() {
        let xml = r#"<testcase name="t" classname="c"><failure message="expected &quot;a &amp; b&quot;, got &apos;c&apos;">left &lt; right &amp; &#x41;<![CDATA[ raw <tag> & "quotes" ]]>end</failure></testcase>"#;

        let cases = failed(xml).expect("the report is well formed");

        assert_eq!(cases[0].message, "expected \"a & b\", got 'c'");
        assert_eq!(cases[0].text, "left < right & A raw <tag> & \"quotes\" end");
    }

    /// An error of pytest with no text keeps its file and its line.
    ///
    /// Scenario: a case at line 31 of `tests/test_x.py` that ends in an `error`
    /// element with the message `collection failure` and no text.
    ///
    /// Expected behavior:
    /// - its file is `tests/test_x.py`;
    /// - its message is `collection failure`, and its text is empty.
    #[test]
    fn a_pytest_error_with_no_text_keeps_its_file_and_line() {
        let xml = r#"<testcase classname="tests.test_x" name="test_y" file="tests/test_x.py" line="31" time="0.0"><error message="collection failure"/></testcase>"#;

        let cases = failed(xml).expect("the report is well formed");

        assert_eq!(cases[0].file.as_deref(), Some("tests/test_x.py"));
        assert_eq!(
            (cases[0].message.as_str(), cases[0].text.as_str()),
            ("collection failure", "")
        );
    }

    /// A report with no failure has no failed case.
    ///
    /// Scenario: a report of one case that passed, with escaped text on its
    /// standard output.
    ///
    /// Expected behavior:
    /// - it is read, with no failed case.
    #[test]
    fn a_report_with_no_failure_has_no_failed_case() {
        let xml = r#"<testcase name="a" classname="b" time="1"><system-out>&lt;fine&gt;</system-out></testcase>"#;

        assert_eq!(failed(xml), Ok(Vec::new()));
    }

    /// Every case of a report gives its time, failed or passed.
    ///
    /// Scenario: the report that nextest wrote for the crate with two failing
    /// tests and one passing.
    ///
    /// Expected behavior:
    /// - the cases are `outer` of `a::outer` in 11 milliseconds, `tests::fails`
    ///   of `a` in 11 and `tests::passes` of `a` in 13, in that order.
    #[test]
    fn every_case_gives_its_time_failed_or_passed() {
        let cases = timed(NEXTEST).expect("the report is well formed");

        let times: Vec<(&str, &str, Duration)> = cases
            .iter()
            .map(|case| (case.class.as_str(), case.name.as_str(), case.took))
            .collect();
        assert_eq!(
            times,
            [
                ("a::outer", "outer", Duration::from_millis(11)),
                ("a", "tests::fails", Duration::from_millis(11)),
                ("a", "tests::passes", Duration::from_millis(13)),
            ]
        );
    }

    /// A case with no time, or a time that is no number, gives no time.
    ///
    /// Scenario: a report of three cases: one with no time, one whose time is
    /// the word `fast`, and one of 4.5 seconds.
    ///
    /// Expected behavior:
    /// - one case gives a time;
    /// - it is 4,500 milliseconds.
    #[test]
    fn a_case_with_no_time_or_a_time_that_is_no_number_gives_none() {
        let xml = r#"<testcase name="a" classname="b"/><testcase name="c" classname="d" time="fast"/><testcase name="e" classname="f" time="4.5"/>"#;

        let cases = timed(xml).expect("the report is well formed");

        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].took, Duration::from_millis(4500));
    }

    /// A case whose `file` cannot be read makes its report's times unreadable, as
    /// its name or its class does, rather than a case with no file.
    ///
    /// Scenario: a report of two cases of 4.5 seconds, the second naming its file
    /// by `&nowhere;`, an entity that XML does not know.
    ///
    /// Expected behavior:
    /// - the times are refused, with the reason that opens with ``the attribute
    ///   `file` cannot be read:``.
    #[test]
    fn a_case_whose_file_cannot_be_read_makes_the_times_unreadable() {
        let xml = r#"<testcase name="a" classname="b" time="4.5" file="/r/a.test.ts"/><testcase name="c" classname="d" time="4.5" file="&nowhere;"/>"#;

        let refused = timed(xml).expect_err("the second file holds an unknown entity");

        assert!(
            refused.starts_with("the attribute `file` cannot be read:"),
            "{refused}"
        );
    }

    /// A report that is not well formed is refused.
    ///
    /// Scenario: a report whose `failure` element is never closed.
    ///
    /// Expected behavior:
    /// - it is refused, with a reason that opens with
    ///   `the report is not well formed at byte`.
    #[test]
    fn a_report_that_is_not_well_formed_is_refused() {
        let refused =
            failed("<testcase name=\"a\"><failure>x</testcase>").expect_err("tags do not match");

        assert!(refused.starts_with("the report is not well formed at byte"));
    }
}
