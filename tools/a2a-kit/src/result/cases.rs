// SPDX-License-Identifier: Apache-2.0
//! The kit's cases, read from its `JUnit` report: each by its address, and what came of it. The
//! kit's own report of the requirements counts a case only where the case recorded one, so a case
//! that stopped before it did is in that report nowhere: it is untied, and read from here.
//!
//! A case skipped on a binding for a reason that is neither the card's nor a known one leaves the
//! run with no result, never a word: a slow machine skips what a quick one passes.

use std::collections::{BTreeMap, BTreeSet};

use super::lists::UNTIED;
use super::{NO_RESULT, Word};

/// What came of a case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Case {
    /// It passed.
    Passed,
    /// The kit skipped it, for the reason it gave.
    Skipped(String),
    /// It failed or crashed, with the words the kit gave.
    Failed(String),
}

/// Each case of a run, by its address: its file from the kit's own cases, its class where it has
/// one, and its name, as `jsonrpc.test_error_codes.TestCodes.test_one[jsonrpc]`.
pub type Cases = BTreeMap<String, Case>;

/// Where the kit keeps its cases, which every address begins with and none is written with.
const KEPT: &str = "tests.compatibility.";

/// Reads the cases of `junit`, the kit's `junitreport.xml`.
#[must_use]
pub fn read(junit: &str) -> Cases {
    let mut cases = Cases::new();
    for case in junit.split("<testcase ").skip(1) {
        // Each attribute is found after a space, the first one too.
        let head = format!(" {}", case.split('>').next().unwrap_or_default());
        let (Some(class), Some(name)) = (attribute(&head, "classname"), attribute(&head, "name"))
        else {
            continue;
        };
        let body = case.split("</testcase>").next().unwrap_or_default();
        let said = |tag: &str| {
            let given = body.split(&format!("<{tag}")).nth(1)?;
            let words = attribute(given.split('>').next().unwrap_or_default(), "message");
            Some(words.unwrap_or_else(|| "the kit gave no reason".to_owned()))
        };
        let came = (said("failure").or_else(|| said("error")).map(Case::Failed))
            .or_else(|| said("skipped").map(Case::Skipped))
            .unwrap_or(Case::Passed);
        cases.insert(shortened(&format!("{class}.{name}")), came);
    }
    cases
}

/// Returns `address` without where the kit keeps its cases.
fn shortened(address: &str) -> String {
    address.strip_prefix(KEPT).unwrap_or(address).to_owned()
}

/// Returns the address of the case that the kit's report names `id`, as pytest does:
/// `<file>.py::<class>::<name>`, its parameters in brackets after it.
fn address(id: &str) -> String {
    let (path, parameters) = id.split_at(id.find('[').unwrap_or(id.len()));
    let dotted = path
        .replacen(".py::", "::", 1)
        .replace("::", ".")
        .replace('/', ".");
    shortened(&format!("{dotted}{parameters}"))
}

/// Returns the cases of a run that no requirement's `test_ids` names, with what came of each.
#[must_use]
pub fn untied<'a>(cases: &'a Cases, test_ids: &[&str]) -> Vec<(&'a str, &'a Case)> {
    let tied: BTreeSet<String> = test_ids.iter().map(|id| address(id)).collect();
    (cases.iter())
        .filter(|(address, _)| !tied.contains(*address))
        .map(|(address, case)| (address.as_str(), case))
        .collect()
}

/// Returns the word of `case`, at `address`, which the report ties to no requirement: a failure is
/// `fail`, and a skip that no entry of [`UNTIED`] explains is no result.
pub(super) fn alone(address: &str, case: &Case) -> Word {
    let (word, reason) = match case {
        Case::Passed => ("passed", ""),
        Case::Failed(words) => ("fail", words.as_str()),
        Case::Skipped(given) => (UNTIED.iter())
            .find(|(start, holds, _)| address.starts_with(start) && given.contains(holds))
            .map_or((NO_RESULT, given.as_str()), |(_, _, why)| ("skipped", *why)),
    };
    Word {
        word: word.to_owned(),
        reason: reason.to_owned(),
        level: String::new(),
    }
}

/// Returns the value of `name` in the XML tag `head`, its entities read.
fn attribute(head: &str, name: &str) -> Option<String> {
    let start = head.find(&format!(" {name}=\""))? + name.len() + 3;
    let value = head.get(start..)?.split('"').next()?;
    Some(
        value
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&#10;", " ")
            .replace("&amp;", "&"),
    )
}

/// Returns the reason the kit gave for skipping, on `binding`, a case of a requirement whose cases
/// are `test_ids`, where it skipped one.
#[must_use]
pub fn skipped<'a>(cases: &'a Cases, test_ids: &[&str], binding: &str) -> Option<&'a str> {
    test_ids.iter().find_map(|id| {
        let bound = id.ends_with(&format!("[{binding}]")) || id.ends_with(&format!("_{binding}"));
        if let Case::Skipped(reason) = bound.then(|| cases.get(&address(id)))?? {
            Some(reason.as_str())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::words;
    use super::{Case, Cases, UNTIED, address, read, skipped, untied};

    /// A skip is read with its reason, and found on its binding alone.
    ///
    /// Scenario: a report of a case passed and a case skipped over HTTP+JSON, whose reason holds
    /// an entity; then the requirement's cases on each binding.
    ///
    /// Expected behavior:
    /// - the skip is read, its reason's entity read too;
    /// - it is found on HTTP+JSON and not on JSON-RPC.
    #[test]
    fn a_skip_is_read_with_its_reason_on_its_binding() {
        let junit = r#"<testsuite><testcase classname="tests.compatibility.core.test_history.TestHistory" name="test_history[jsonrpc]" time="1"></testcase><testcase classname="tests.compatibility.core.test_history.TestHistory" name="test_history[http_json]" time="31"><skipped type="pytest.skip" message="send_message failed: &quot;timed out&quot;">x</skipped></testcase></testsuite>"#;
        let ids = [
            "tests/compatibility/core/test_history.py::TestHistory::test_history[jsonrpc]",
            "tests/compatibility/core/test_history.py::TestHistory::test_history[http_json]",
        ];

        let cases = read(junit);

        assert_eq!(
            skipped(&cases, &ids, "http_json"),
            Some("send_message failed: \"timed out\"")
        );
        assert_eq!(skipped(&cases, &ids, "jsonrpc"), None);
    }

    /// A case is tied to a requirement by its whole address, its file and its class where it has
    /// one, so that no case hides another of its name, and each is read with what came of it.
    ///
    /// Scenario: a run of five cases: `TestCodes::test_one` in two files, passed in the one and
    /// failed in the other; a case of no class, passed on one binding and skipped on the other;
    /// and a case that crashed. The report ties the first file's, and the case of no class on the
    /// binding where it passed.
    ///
    /// Expected behavior:
    /// - the untied cases are the other file's, failed with its words; the case of no class on the
    ///   other binding, skipped with its reason; and the one that crashed, failed;
    /// - a name as pytest writes it, with a file, a class and parameters, gives the case's address.
    #[test]
    fn a_case_is_tied_by_its_whole_address() {
        let junit = r#"<testsuite>
<testcase classname="tests.compatibility.jsonrpc.test_a.TestCodes" name="test_one" time="1" />
<testcase classname="tests.compatibility.http_json.test_a.TestCodes" name="test_one" time="1"><failure message="assert 1 == 2">at line 1, &lt;skipped</failure></testcase>
<testcase classname="tests.compatibility.core.test_b" name="test_two[A-1-jsonrpc]" time="1" />
<testcase classname="tests.compatibility.core.test_b" name="test_two[A-1-http_json]" time="1"><skipped type="pytest.skip" message="no reason of ours">x</skipped></testcase>
<testcase classname="tests.compatibility.core.test_b" name="test_three" time="1"><error message="failed on setup">x</error></testcase></testsuite>"#;
        let tied = [
            "tests/compatibility/jsonrpc/test_a.py::TestCodes::test_one",
            "tests/compatibility/core/test_b.py::test_two[A-1-jsonrpc]",
        ];

        let cases = read(junit);

        assert_eq!(
            untied(&cases, &tied),
            [
                (
                    "core.test_b.test_three",
                    &Case::Failed("failed on setup".to_owned())
                ),
                (
                    "core.test_b.test_two[A-1-http_json]",
                    &Case::Skipped("no reason of ours".to_owned())
                ),
                (
                    "http_json.test_a.TestCodes.test_one",
                    &Case::Failed("assert 1 == 2".to_owned())
                ),
            ]
        );
        assert_eq!(
            address("tests/compatibility/core/test_b.py::TestB::test_c[1.2/3-jsonrpc]"),
            "core.test_b.TestB.test_c[1.2/3-jsonrpc]"
        );
    }

    /// A case that the report ties to no requirement has its own word, and none is left out.
    ///
    /// Scenario: a run of seven cases, of which the report ties one to a requirement; the others
    /// are one that passed, one that failed, the kit's send as `text/plain`, skipped as no error
    /// came, the same case skipped for a reason of another kind, under another binding's name, and
    /// two of a history, one skipped as its task has ended and one as a send timed out.
    ///
    /// Expected behavior:
    /// - the tied case has its requirement's word alone;
    /// - the one that passed is `passed`, and the one that failed `fail`, with the kit's words;
    /// - the two skipped for the reason a list explains are `skipped`, each with the list's words;
    /// - the two skipped for another are no result, each with the kit's reason.
    #[test]
    fn a_case_of_no_requirement_is_named() {
        let media = "jsonrpc.test_error_codes.TestJsonRpcErrorCodeMappings.test_content_type_not_supported_error";
        let history = "core_operations.test_task_history.TestHistoryOrdering.test_history_messages_in_chronological_order";
        let run: Cases = [
            ("a.test_tied[jsonrpc]".to_owned(), Case::Passed),
            ("a.test_new".to_owned(), Case::Passed),
            (
                "a.test_broken".to_owned(),
                Case::Failed("assert 1 == 2".to_owned()),
            ),
            (
                media.to_owned(),
                Case::Skipped("Server did not return an error for wrong Content-Type".to_owned()),
            ),
            (
                format!("{media}[http_json]"),
                Case::Skipped("Server returned non-JSON response".to_owned()),
            ),
            (
                format!("{history}[jsonrpc]"),
                Case::Skipped("Follow-up send_message failed: This task has ended".to_owned()),
            ),
            (
                format!("{history}[http_json]"),
                Case::Skipped("Follow-up send_message failed: timed out".to_owned()),
            ),
        ]
        .into();
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": { "status": "PASS", "transports": { "jsonrpc": "PASS", "http_json": "PASS" },
                "test_ids": ["tests/compatibility/a.py::test_tied[jsonrpc]"] }
        }});

        let result = super::super::read(&report, &run).unwrap_or_default();

        let said: Vec<(&str, &str, &str)> = (result.untied.iter())
            .map(|(case, word)| (case.as_str(), word.word.as_str(), word.reason.as_str()))
            .collect();
        let why = |start: &str| {
            (UNTIED.iter().find(|(named, ..)| named.starts_with(start)))
                .map_or("", |(.., why)| *why)
        };
        assert_eq!(words(&report, "CORE-SEND-001"), ["pass", "pass"]);
        assert_eq!(
            said,
            [
                ("a.test_broken", "fail", "assert 1 == 2"),
                ("a.test_new", "passed", ""),
                (
                    format!("{history}[http_json]").as_str(),
                    "no result",
                    "Follow-up send_message failed: timed out"
                ),
                (
                    format!("{history}[jsonrpc]").as_str(),
                    "skipped",
                    why(history)
                ),
                (media, "skipped", why(media)),
                (
                    format!("{media}[http_json]").as_str(),
                    "no result",
                    "Server returned non-JSON response"
                ),
            ]
        );
        assert!(why(media).contains("text/plain") && why(history).contains("CORE-HIST-005"));
    }
}
