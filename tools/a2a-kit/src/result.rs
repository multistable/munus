// SPDX-License-Identifier: Apache-2.0
//! The result: what the kit's report says of each requirement, on each binding, read by our code
//! into one of the design's words (§3.9), and the file that holds what a run must come to,
//! `docs/a2a-kit.toml`. The report is data: the file is written from what this module reads of
//! it, never copied from it, and the kit's own summary is not read, since it calls a requirement
//! passed where one binding passed and the other skipped.
//!
//! The words: `pass`; `departure`, a failure the design names; `doesn't apply`, a skip the card
//! explains, or a binding the card declares not; `not tested by the kit`, a requirement it lists
//! with no automated test. A failure reads `fail`, and a skip that nothing explains `no result`,
//! which no file may hold.
//!
//! A case that the report ties to no requirement has a word of its own beside them, the kit's:
//! `passed`, or `skipped` where a list of ours explains it. A case tied to a requirement is in
//! that requirement's word, so one skipped beside another that passed is not named.

use std::collections::BTreeMap;
use std::fmt::Write as _;

pub mod cases;
mod file;
mod lists;

use cases::Cases;
pub use file::{claim, differs, written};
pub use lists::{CARD, DEPARTURES, OURS};
use lists::{CARD_ONLY, OWN};

use serde_json::Value;

/// The bindings the kit runs on munus, as the report names them, and as the file does.
pub const BINDINGS: [(&str, &str); 2] = [("jsonrpc", "jsonrpc"), ("http_json", "http_json")];

/// Returns what [`OURS`] holds for `id` on `binding`, where it holds anything.
fn ours<'a>(id: &str, binding: &str) -> Option<&'a str> {
    OURS.iter()
        .find(|(start, _, _)| id.starts_with(start))
        .map(|(_, jsonrpc, http_json)| {
            if binding == "jsonrpc" {
                *jsonrpc
            } else {
                *http_json
            }
        })
}

/// One requirement's word on one binding, with its reason where the word needs one.
#[expect(
    clippy::struct_field_names,
    reason = "a word's `word` is the word itself, beside its reason and its level"
)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Word {
    /// The word.
    pub word: String,
    /// Why, where the word is not `pass`.
    pub reason: String,
    /// The requirement's level, as the kit's list gives it: `MUST`, `SHOULD` or `MAY`.
    pub level: String,
}

/// The result: the word of everything the kit ran or lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Result {
    /// Each requirement, by its id, and its word on each binding, in `BINDINGS`' order.
    pub requirements: BTreeMap<String, Vec<Word>>,
    /// Each case that the kit's report ties to no requirement, by its address, and its word.
    pub untied: BTreeMap<String, Word>,
}

/// The word of a case the kit skipped on a binding for a reason that is neither the card's nor a
/// known one: no word of the result, and a run that holds one has no result.
pub const NO_RESULT: &str = "no result";

/// Why a requirement reads `fail` that the kit did not fail: nothing is known to prove it.
pub const UNTESTED: &str = "the kit does not test it, and no test of ours is named";

/// Why a requirement reads `fail` that the kit recorded on another binding and not on this one,
/// where the run holds its case here, skipped or failed: it stopped before it recorded the
/// requirement, which is munus's to mend. With no such case, the reason is [`UNTESTED`].
pub const UNRECORDED: &str = "the kit recorded it on another binding, and its case on this one stopped before it recorded it";

/// Returns the start of `id` that a list names, and its reason, where one does.
fn listed<'a>(id: &str, list: &'a [(&'a str, &'a str)]) -> Option<&'a str> {
    list.iter()
        .find(|(start, _)| id.starts_with(start))
        .map(|(_, reason)| *reason)
}

/// Returns the word of `id` on `binding`, whose report reads `status` there, and `ran` on some
/// binding, the requirement's own status `requirement`, its case here `skipped` or `stopped` as the
/// run's cases say. The kit's own status comes first: a case it passed is `pass`, and a case it
/// failed is `fail`, whatever list it is on, but the one departure named; the lists speak only of
/// a case the kit skipped or did not run.
fn word(
    (id, binding): (&str, &str),
    (status, ran): (Option<&str>, bool),
    requirement: &str,
    (skipped, stopped): (Option<&str>, bool),
) -> Word {
    let made = |word: &str, reason: &str| Word {
        word: word.to_owned(),
        reason: reason.to_owned(),
        level: String::new(),
    };
    // A requirement the kit judges once for the server, as of its card, reads alike on each.
    let status = if ran { status } else { Some(requirement) };
    match status {
        Some("FAIL") => {
            return listed(id, &DEPARTURES).map_or_else(
                || made("fail", "the kit's test failed"),
                |reason| made("departure", reason),
            );
        }
        Some("PASS") => return made("pass", ""),
        _ => {}
    }
    if let Some((_, own)) = OWN.iter().find(|(start, _)| id.starts_with(start))
        && *own != binding
    {
        return made("doesn't apply", "a requirement of another binding");
    }
    if let Some(reason) = listed(id, &CARD) {
        return made("doesn't apply", reason);
    }
    let untested = |reason: &str| {
        ours(id, binding).map_or_else(
            || made("fail", reason),
            |ours| made("not tested by the kit", ours),
        )
    };
    // A skip the card does not explain, nor a known one, is no word: the run has no result.
    let unknown = |reason: Option<&str>| {
        made(
            NO_RESULT,
            reason.unwrap_or("the kit skipped it and gave no reason"),
        )
    };
    match (status, requirement) {
        (_, "MANUAL" | "NOT TESTED") => untested(UNTESTED),
        (Some("SKIPPED"), _) => match ours(id, binding) {
            Some(ours) if ours.contains("§3.1.1") => made("not tested by the kit", ours),
            _ => unknown(skipped),
        },
        // The kit runs some requirements on one binding alone, which a test of ours holds on the
        // other; with none named, it is munus's where its case here stopped, and else untested.
        (None, _) if ran && skipped.is_none() && stopped => untested(UNRECORDED),
        (None, _) if ran && skipped.is_none() => untested(UNTESTED),
        (_, _) => unknown(skipped),
    }
}

/// Reads the kit's `compatibility.json`, `report`, and what came of each of its `cases`, into the
/// result.
///
/// # Errors
///
/// The words of a report that is not the kit's shape.
pub fn read(report: &Value, cases: &Cases) -> std::result::Result<Result, String> {
    let requirements = report
        .get("per_requirement")
        .and_then(Value::as_object)
        .ok_or("the report holds no `per_requirement`")?;
    let mut result = Result::default();
    let mut tied: Vec<&str> = Vec::new();
    for (id, requirement) in requirements {
        let status = requirement
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let transports = requirement.get("transports").and_then(Value::as_object);
        let ran = transports.is_some_and(|transports| !transports.is_empty());
        let its: Vec<&str> = (requirement.get("test_ids").and_then(Value::as_array))
            .map_or_else(Vec::new, |ids| {
                ids.iter().filter_map(Value::as_str).collect()
            });
        let level = requirement
            .get("level")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let words = BINDINGS
            .iter()
            .map(|(reported, binding)| {
                // A requirement of the card itself is judged once, and reads alike on each binding.
                let on = transports
                    .and_then(|transports| {
                        transports
                            .get(*reported)
                            .or_else(|| transports.get(CARD_ONLY))
                    })
                    .and_then(Value::as_str);
                let skipped = cases::skipped(cases, &its, binding);
                let stopped = cases::stopped(cases, &its, binding);
                Word {
                    level: level.to_owned(),
                    ..word((id, binding), (on, ran), status, (skipped, stopped))
                }
            })
            .collect();
        result.requirements.insert(id.clone(), words);
        tied.extend(its);
    }
    result.untied = (cases::untied(cases, &tied).into_iter())
        .map(|(address, case)| (address.to_owned(), cases::alone(address, case)))
        .collect();
    Ok(result)
}

/// Returns what reads `word` in the result, each with its reason: every requirement on a binding,
/// and every case tied to none.
#[must_use]
pub fn reads(result: &Result, word: &str) -> Vec<String> {
    let tied = (result.requirements.iter()).flat_map(|(id, words)| {
        (BINDINGS.iter().zip(words))
            .map(move |((_, binding), word)| (format!("{id} {binding}"), word))
    });
    let untied = (result.untied.iter()).map(|(case, word)| (case.clone(), word));
    tied.chain(untied)
        .filter(|(_, one)| one.word == word)
        .map(|(named, one)| format!("{named}: {}", one.reason))
        .collect()
}

/// Returns the result's table as the run prints it: one line for each requirement, then one for
/// each case tied to none.
#[must_use]
pub fn table(result: &Result) -> String {
    let mut out = String::new();
    for (id, words) in &result.requirements {
        let _ = write!(out, "{id:<26}");
        for ((_, binding), word) in BINDINGS.iter().zip(words) {
            let _ = write!(out, " {binding} {:<22}", word.word);
        }
        out.push('\n');
    }
    for (case, word) in &result.untied {
        let _ = writeln!(out, "of no requirement: {case} {}", word.word);
    }
    out
}

/// Returns how many of each word the result holds, in a line.
#[must_use]
pub fn counted(result: &Result) -> String {
    let count = |words: &mut dyn Iterator<Item = &Word>| {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for word in words {
            *counts.entry(word.word.as_str()).or_default() += 1;
        }
        (counts.iter())
            .map(|(word, count)| format!("{count} {word}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let all = || result.requirements.values().flatten();
    let musts = result
        .requirements
        .values()
        .filter(|words| words.iter().any(|word| word.level == "MUST"))
        .count();
    format!(
        "{musts} MUST requirements, on each binding: {}; the rest: {}; cases of no requirement: {}",
        count(&mut all().filter(|word| word.level == "MUST")),
        count(&mut all().filter(|word| word.level != "MUST")),
        count(&mut result.untied.values())
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::cases::{self, Cases};
    use super::lists::UNTIED;
    use super::{CARD, DEPARTURES, NO_RESULT, OURS, OWN, UNRECORDED, UNTESTED, read, reads};
    use crate::ending::Ending;

    /// Returns a case the kit reports `status` for on both bindings.
    pub(super) fn case(status: &str) -> Value {
        json!({ "status": status, "transports": { "jsonrpc": status, "http_json": status } })
    }

    /// Returns the words of `id` in `report`'s result, binding by binding.
    pub(super) fn words(report: &Value, id: &str) -> Vec<String> {
        let result = read(report, &Cases::new()).unwrap_or_default();
        result.requirements.get(id).map_or_else(Vec::new, |words| {
            words.iter().map(|word| word.word.clone()).collect()
        })
    }

    /// A report is read into the words, binding by binding, and the kit's summary is not trusted.
    ///
    /// Scenario: a report where one requirement passes on both bindings; one passes on JSON-RPC
    /// and is skipped on HTTP+JSON, which the kit's own summary calls passed; the departure
    /// fails; a push requirement is skipped; and one is manual.
    ///
    /// Expected behavior:
    /// - the first is `pass` twice;
    /// - the second has no result on HTTP+JSON, a skip the card does not explain;
    /// - the departure, the push and the manual read `departure`, `doesn't apply` and `not tested
    ///   by the kit`;
    /// - nothing fails.
    #[test]
    fn a_report_is_read_binding_by_binding() {
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": case("PASS"),
            "CORE-GET-001": { "status": "PASS", "transports": { "jsonrpc": "PASS", "http_json": "SKIPPED" } },
            "DM-MSG-001": case("FAIL"),
            "PUSH-GET-001": case("SKIPPED"),
            "CARD-SIGN-001": { "status": "MANUAL", "transports": {} }
        }});

        assert_eq!(words(&report, "CORE-SEND-001"), ["pass", "pass"]);
        assert_eq!(words(&report, "CORE-GET-001"), ["pass", "no result"]);
        assert_eq!(words(&report, "DM-MSG-001"), ["departure", "departure"]);
        assert_eq!(
            words(&report, "PUSH-GET-001"),
            ["doesn't apply", "doesn't apply"]
        );
        assert_eq!(
            words(&report, "CARD-SIGN-001"),
            ["not tested by the kit", "not tested by the kit"]
        );
        assert_eq!(
            reads(&read(&report, &Cases::new()).unwrap_or_default(), "fail"),
            Vec::<String>::new()
        );
    }

    /// The kit's status comes first: a case it failed is `fail` whatever list names it, but the one
    /// departure.
    ///
    /// Scenario: a made-up report in which the kit failed a case off every list, one under each
    /// start that `doesn't apply` speaks of (the card's and another binding's), and one under each
    /// of our own tests' starts; and the departure failed.
    ///
    /// Expected behavior:
    /// - each failure reads `fail`: never `doesn't apply` nor `not tested by the kit`;
    /// - the departure reads `departure`.
    #[test]
    fn the_kit_s_status_comes_first() {
        let id = |start: &str| format!("{start}{}", if start.ends_with('-') { "901" } else { "" });
        let failed: Vec<String> = std::iter::once("CORE-SEND-")
            .chain(CARD.iter().map(|(start, _)| *start))
            .chain(OWN.iter().map(|(start, _)| *start))
            .chain(OURS.iter().map(|(start, _, _)| *start))
            .map(id)
            .collect();
        let mut cases: Map<String, Value> =
            failed.iter().map(|id| (id.clone(), case("FAIL"))).collect();
        cases.insert("DM-MSG-001".to_owned(), case("FAIL"));
        let report = json!({ "per_requirement": cases });

        for id in &failed {
            assert_eq!(words(&report, id), ["fail", "fail"], "{id}");
        }
        assert_eq!(words(&report, "DM-MSG-001"), ["departure", "departure"]);
    }

    /// A case the kit skipped on one binding for a reason of its own has no result there, and a
    /// requirement the kit runs on one binding alone is not tested by it on the other.
    ///
    /// Scenario: CORE-HIST-004, passed over JSON-RPC and skipped over HTTP+JSON, `send_message
    /// failed`, its case unrecorded there; and CORE-CAP-003, run over JSON-RPC alone, with no case
    /// over HTTP+JSON.
    ///
    /// Expected behavior:
    /// - CORE-HIST-004 is `pass`, then `no result`, the kit's reason kept;
    /// - CORE-CAP-003 is `pass`, then `not tested by the kit`, our test named.
    #[test]
    fn a_skip_of_its_own_is_no_result_and_a_case_never_run_is_untested() {
        let junit = r#"<testcase classname="t.TestHistory" name="test_history[http_json]"><skipped message="send_message failed: timed out"/></testcase>"#;
        let report = json!({ "per_requirement": {
            "CORE-HIST-004": { "status": "PASS", "level": "MUST", "transports": { "jsonrpc": "PASS" },
                "test_ids": ["t.py::TestHistory::test_history[jsonrpc]", "t.py::TestHistory::test_history[http_json]"] },
            "CORE-CAP-003": { "status": "PASS", "level": "MUST", "transports": { "jsonrpc": "PASS" },
                "test_ids": ["t.py::TestCard::test_extended_card_not_supported_jsonrpc"] }
        }});

        let result = read(&report, &cases::read(junit)).unwrap_or_default();

        let said = |id: &str| -> Vec<(String, String)> {
            result.requirements[id]
                .iter()
                .map(|word| (word.word.clone(), word.reason.clone()))
                .collect()
        };
        assert_eq!(
            said("CORE-HIST-004")[1],
            (
                "no result".to_owned(),
                "send_message failed: timed out".to_owned()
            )
        );
        assert_eq!(said("CORE-HIST-004")[0].0, "pass");
        assert_eq!(said("CORE-CAP-003")[1].0, "not tested by the kit");
    }

    /// A requirement whose cases on a binding stopped before they recorded it is munus's failure,
    /// and no list's.
    ///
    /// Scenario: the report of a munus whose `SubscribeToTask` answers 500: STREAM-ORDER-002,
    /// which the kit records on gRPC alone, skipped; its cases over JSON-RPC and HTTP+JSON skipped
    /// before they recorded it, munus's answer the kit's reason.
    ///
    /// Expected behavior:
    /// - the requirement reads `fail` on each binding, its case stopped before it recorded it;
    /// - the run is a finding, at the exit 1, that names it on each binding, and the two skipped
    ///   cases beside it;
    /// - its fix is to mend munus, and names no list of ours.
    #[test]
    fn a_requirement_whose_cases_stopped_before_recording_it_is_munus_s_failure() {
        let skipped = r#"<skipped message="Stream 1 subscribe failed: [500] The program met a fault of its own"/>"#;
        let junit = ["jsonrpc", "http_json"].map(|binding| {
            format!(r#"<testcase classname="tests.compatibility.core.test_streaming.TestOrder" name="test_order[{binding}]">{skipped}</testcase>"#)
        }).concat();
        let report = json!({ "per_requirement": {
            "STREAM-ORDER-002": { "status": "SKIPPED", "level": "MUST", "transports": { "grpc": "SKIPPED" },
                "test_ids": ["tests/compatibility/core/test_streaming.py::TestOrder::test_order[grpc]"] }
        }});

        let result = read(&report, &cases::read(&junit)).unwrap_or_default();
        let ending = Ending::judged(reads(&result, "fail"), reads(&result, NO_RESULT));

        assert_eq!(
            reads(&result, "fail"),
            [
                format!("STREAM-ORDER-002 jsonrpc: {UNRECORDED}"),
                format!("STREAM-ORDER-002 http_json: {UNRECORDED}")
            ]
        );
        let (exit, line, fix) = ending
            .map_or_default(|ending| (ending.exit(), ending.to_string(), ending.fix().to_owned()));
        assert_eq!(exit, 1);
        assert!(
            line.starts_with("a2a-kit: 2 failed: STREAM-ORDER-002 jsonrpc")
                && line.contains(
                    "core.test_streaming.TestOrder.test_order[http_json]: Stream 1 subscribe failed"
                ),
            "{line}"
        );
        assert!(
            fix.starts_with("Mend munus") && !fix.contains("OURS"),
            "{fix}"
        );
    }

    /// A requirement that the kit does not test on a binding, by its own list or with no case
    /// there, is a test of ours to name, and not munus's to mend.
    ///
    /// Scenario: two requirements that no list of ours names: NEW-ONE-001, which the kit records
    /// over JSON-RPC alone, by a case named for that binding, the run holding no case of it over
    /// HTTP+JSON; and NEW-TWO-001, which the kit lists as NOT TESTED.
    ///
    /// Expected behavior:
    /// - NEW-ONE-001 is `pass`, then `fail` as untested, never as stopped before it recorded it;
    /// - NEW-TWO-001 is `fail` as untested on each binding;
    /// - the run is a finding, at the exit 1, whose fix is to name a test of ours in `OURS`.
    #[test]
    fn a_requirement_the_kit_does_not_test_here_is_ours_to_name() {
        let junit = r#"<testcase classname="tests.compatibility.core.test_new.TestNew" name="test_new_jsonrpc" />"#;
        let report = json!({ "per_requirement": {
            "NEW-ONE-001": { "status": "PASS", "level": "MUST", "transports": { "jsonrpc": "PASS" },
                "test_ids": ["tests/compatibility/core/test_new.py::TestNew::test_new_jsonrpc"] },
            "NEW-TWO-001": { "status": "NOT TESTED", "level": "MUST", "transports": {}, "test_ids": [] }
        }});

        let result = read(&report, &cases::read(junit)).unwrap_or_default();
        let ending = Ending::judged(reads(&result, "fail"), reads(&result, NO_RESULT));

        assert_eq!(reads(&result, "pass"), ["NEW-ONE-001 jsonrpc: "]);
        assert_eq!(
            reads(&result, "fail"),
            [
                format!("NEW-ONE-001 http_json: {UNTESTED}"),
                format!("NEW-TWO-001 jsonrpc: {UNTESTED}"),
                format!("NEW-TWO-001 http_json: {UNTESTED}")
            ]
        );
        let (exit, fix) = ending.map_or_default(|ending| (ending.exit(), ending.fix().to_owned()));
        assert_eq!(exit, 1);
        assert!(fix.contains("`OURS`"), "{fix}");
    }

    /// The lists are pinned: the departure, what the card explains, the requirements of one
    /// binding, the starts of the requirements our own tests hold, and the cases of none.
    ///
    /// Scenario: the five lists, by their starts.
    ///
    /// Expected behavior:
    /// - each is, asserted whole, the list below; a change to one is a change to this test.
    #[test]
    fn the_lists_are_pinned() {
        fn starts<'a>(list: &[(&'a str, &'a str)]) -> Vec<&'a str> {
            list.iter().map(|(start, _)| *start).collect()
        }
        assert_eq!(starts(&DEPARTURES), ["DM-MSG-001"]);
        assert_eq!(
            starts(&CARD),
            [
                "GRPC-",
                "CORE-CAP-002",
                "PUSH-",
                "CARD-EXT-",
                "CORE-CAP-004",
                "BIND-CUSTOM-",
                "CARD-CACHE-003"
            ]
        );
        assert_eq!(starts(&OWN), ["JSONRPC-", "HTTP_JSON-"]);
        assert_eq!(
            UNTIED.map(|(start, ..)| start),
            [
                "core_operations.test_requirements.test_should_requirement[no-requirements-",
                "core_operations.test_task_history.TestHistoryContent.test_history_content_matches_sent_messages[",
                "core_operations.test_task_history.TestHistoryOrdering.test_history_messages_in_chronological_order[",
                "jsonrpc.test_error_codes.TestJsonRpcErrorCodeMappings.test_content_type_not_supported_error",
            ]
        );
        assert_eq!(
            OURS.iter().map(|(start, _, _)| *start).collect::<Vec<_>>(),
            [
                "AUTH-INTASK-",
                "AUTH-SCOPE-001",
                "AUTH-SCOPE-002",
                "AUTH-SCOPE-003",
                "AUTH-SERVER-001",
                "AUTH-SERVER-002",
                "AUTH-TLS-",
                "BIND-EQUIV-001",
                "BIND-EQUIV-003",
                "BIND-EQUIV-004",
                "BIND-EQUIV-",
                "BIND-FIELD-",
                "CARD-CLIENT-",
                "CARD-SIGN-",
                "VER-CLIENT-",
                "VER-SERVER-001",
                "VER-SERVER-003",
                "VER-SERVER-",
                "CORE-HIST-005",
                "CORE-HIST-006",
                "CORE-HIST-",
                "CORE-CANCEL-",
                "CORE-GET-",
                "CORE-SEND-",
                "CORE-MULTI-",
                "CORE-EXECUTION-MODE-",
                "CORE-CAP-",
                "CORE-ERR-",
                "DM-",
                "STREAM-SUB-"
            ]
        );
    }
}
