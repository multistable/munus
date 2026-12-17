// SPDX-License-Identifier: Apache-2.0
//! The result: what the kit's report says of each requirement, on each binding, read by our code
//! into one of the design's words (§3.9), and the file that holds what a run must come to,
//! `docs/a2a-kit.toml`. The report is data: the file is written from what this module reads of
//! it, never copied from it, and the kit's own summary is not read, since it calls a requirement
//! passed where one binding passed and the other skipped.
//!
//! The words: `pass`; `departure`, a failure the design names; `doesn't apply`, a skip the card
//! explains, or a binding the card declares not; `not tested by the kit`, a requirement it lists
//! with no automated test; and `not yet`, what a later package brings. A failure, and a skip the
//! card does not explain, read `fail`, which no file may hold.

use std::collections::BTreeMap;
use std::fmt::Write as _;

mod file;

pub use file::{claim, committed, not_yet, unheld, written};

use serde_json::Value;

/// The bindings the kit runs on munus, as the report names them, and as the file does.
pub const BINDINGS: [(&str, &str); 2] = [("jsonrpc", "jsonrpc"), ("http_json", "http_json")];

/// The one departure the design names (§3.9): a send is answered a task, never a bare message.
pub const DEPARTURES: [(&str, &str); 1] = [(
    "DM-MSG-001",
    "a send is answered a Task, since every send is owed and followed; the text allows either",
)];

/// Why a requirement is no one's to test here, by the start of its id: the card declares none of
/// what it is about, or it is a MAY that munus does not take.
pub const CARD: [(&str, &str); 7] = [
    ("GRPC-", "the card declares no gRPC interface"),
    (
        "CORE-CAP-002",
        "a requirement of an agent that does not stream, and the card declares streaming",
    ),
    ("PUSH-", "the card declares no push notifications"),
    ("CARD-EXT-", "the card declares no extension"),
    (
        "CORE-CAP-004",
        "the card declares no extension, so none is required",
    ),
    ("BIND-CUSTOM-", "the card declares no custom binding"),
    (
        "CARD-CACHE-003",
        "a MAY that munus does not take: the card carries an ETag and no Last-Modified",
    ),
];

/// What the report calls a requirement it judges once, of the card.
const CARD_ONLY: &str = "agent_card";

/// The bindings whose own requirements start so: on any other binding they do not apply.
const OWN: [(&str, &str); 2] = [("JSONRPC-", "jsonrpc"), ("HTTP_JSON-", "http_json")];

/// What holds a requirement the kit does not test, on each binding, by the start of its id: the
/// test of ours that proves it on that binding (a test of `api-a2a`, named `file::test`), or the
/// reason it does not apply. No requirement the kit leaves untested is without one, and each named
/// test is one the tree holds (`named_tests_are_in_the_tree`).
pub const OURS: [(&str, &str, &str); 28] = [
    (
        "AUTH-INTASK-",
        "doesn't apply: munus asks for no authorization within a task (§7.6)",
        "doesn't apply: munus asks for no authorization within a task (§7.6)",
    ),
    (
        "AUTH-SCOPE-001",
        "callers::a_call_with_no_credential_learns_nothing",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "AUTH-SCOPE-002",
        "hidden::another_s_task_and_no_task_read_alike",
        "hidden::another_s_task_and_no_task_read_alike",
    ),
    (
        "AUTH-SCOPE-003",
        "hidden::another_s_task_and_no_task_read_alike",
        "hidden::another_s_task_and_no_task_read_alike",
    ),
    (
        "AUTH-SERVER-001",
        "doesn't apply: a client's duty, to verify the server's certificate",
        "doesn't apply: a client's duty, to verify the server's certificate",
    ),
    (
        "AUTH-SERVER-002",
        "callers::a_call_with_no_credential_learns_nothing",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "AUTH-TLS-",
        "doesn't apply: munus speaks plain HTTP behind the TLS that a deployment ends (docs/a2a.md, In production)",
        "doesn't apply: munus speaks plain HTTP behind the TLS that a deployment ends (docs/a2a.md, In production)",
    ),
    (
        "BIND-EQUIV-001",
        "bindings::what_is_not_served_says_so_on_both_bindings",
        "bindings::what_is_not_served_says_so_on_both_bindings",
    ),
    (
        "BIND-EQUIV-004",
        "callers::a_call_with_no_credential_learns_nothing",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "BIND-EQUIV-",
        "bindings::both_bindings_give_one_result",
        "bindings::both_bindings_give_one_result",
    ),
    (
        "BIND-FIELD-",
        "conforms::the_proto_s_names_are_read_in_a_body_and_not_in_a_query",
        "conforms::the_proto_s_names_are_read_in_a_body_and_not_in_a_query",
    ),
    (
        "CARD-CLIENT-",
        "doesn't apply: a client's duty",
        "doesn't apply: a client's duty",
    ),
    (
        "CARD-SIGN-",
        "doesn't apply: the card carries no signature",
        "doesn't apply: the card carries no signature",
    ),
    (
        "VER-CLIENT-",
        "doesn't apply: a client's duty",
        "doesn't apply: a client's duty",
    ),
    (
        "VER-SERVER-003",
        "bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
        "bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
    ),
    (
        "VER-SERVER-",
        "bindings::both_bindings_give_one_result",
        "bindings::both_bindings_give_one_result",
    ),
    (
        "CORE-HIST-005",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    (
        "CORE-HIST-006",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    (
        "CORE-HIST-",
        "tasks::a_history_is_cut_from_its_old_end",
        "tasks::a_history_is_cut_from_its_old_end",
    ),
    (
        "CORE-CANCEL-",
        "cancels::a_cancel_ends_a_task_and_not_one_that_ended",
        "cancels::a_cancel_ends_a_task_and_not_one_that_ended",
    ),
    (
        "CORE-GET-",
        "hidden::another_s_task_and_no_task_read_alike",
        "hidden::another_s_task_and_no_task_read_alike",
    ),
    (
        "CORE-SEND-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-MULTI-",
        "sends::a_send_on_a_task_joins_it_and_an_ended_task_takes_none",
        "sends::a_send_on_a_task_joins_it_and_an_ended_task_takes_none",
    ),
    (
        "CORE-EXECUTION-MODE-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-CAP-",
        "bindings::what_is_not_served_says_so_on_both_bindings",
        "bindings::what_is_not_served_says_so_on_both_bindings",
    ),
    (
        "CORE-ERR-",
        "conforms::each_standard_error_has_its_code_and_its_shape",
        "bindings::both_bindings_give_one_result",
    ),
    (
        "DM-",
        "types::every_value_munus_needs_is_carried_whole",
        "types::every_value_munus_needs_is_carried_whole",
    ),
    (
        "STREAM-SUB-",
        "streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
        "streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
    ),
];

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

/// The result: each requirement, by its id, and its word on each binding, in `BINDINGS`' order.
pub type Result = BTreeMap<String, Vec<Word>>;

/// What munus does not serve yet: each requirement and binding, by exact id, the committed file
/// reads `not yet`, and the file's reason. A case the kit fails passes the run only here.
pub type NotYet = BTreeMap<(String, String), String>;

/// Returns the start of `id` that a list names, and its reason, where one does.
fn listed<'a>(id: &str, list: &'a [(&'a str, &'a str)]) -> Option<&'a str> {
    list.iter()
        .find(|(start, _)| id.starts_with(start))
        .map(|(_, reason)| *reason)
}

/// Returns the word of `id` on `binding`, whose report reads `status` there, and `ran` on some
/// binding, the requirement's own status `requirement`. The kit's own status comes first: a case it
/// passed is `pass`, and a case it failed is `fail`, whatever list it is on, but the one departure
/// named; the lists speak only of a case the kit skipped or did not run.
fn word(
    (id, binding): (&str, &str),
    (status, ran): (Option<&str>, bool),
    requirement: &str,
    not_yet: &NotYet,
) -> Word {
    let made = |word: &str, reason: &str| Word {
        word: word.to_owned(),
        reason: reason.to_owned(),
        level: String::new(),
    };
    // A requirement the kit judges once for the server, as of its card, reads alike on each.
    let status = if ran { status } else { Some(requirement) };
    let listed_not_yet = not_yet.get(&(id.to_owned(), binding.to_owned()));
    match (status, listed_not_yet) {
        (Some("FAIL"), _) if listed(id, &DEPARTURES).is_some() => {
            return made("departure", listed(id, &DEPARTURES).unwrap_or_default());
        }
        (Some("FAIL"), Some(reason)) => return made("not yet", reason),
        (Some("FAIL"), None) => return made("fail", "the kit's test failed"),
        (_, Some(_)) => {
            return made(
                "fail",
                "the file reads `not yet`, but the kit did not fail it: take the row out of the file",
            );
        }
        (Some("PASS"), None) => return made("pass", ""),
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
    let untested = || {
        ours(id, binding).map_or_else(
            || {
                made(
                    "fail",
                    "the kit does not test it, and no test of ours is named",
                )
            },
            |ours| made("not tested by the kit", ours),
        )
    };
    match (status, requirement) {
        (_, "MANUAL" | "NOT TESTED") => untested(),
        (Some("SKIPPED"), _) => match ours(id, binding) {
            Some(ours) if ours.contains("§3.1.1") => made("not tested by the kit", ours),
            _ => made("fail", "skipped, and the card does not explain it"),
        },
        (None, _) if ran => untested(),
        (_, _) => made("fail", "not tested, and the card does not explain it"),
    }
}

/// Reads the kit's `compatibility.json`, `report`, into the result.
///
/// # Errors
///
/// The words of a report that is not the kit's shape.
pub fn read(report: &Value, not_yet: &NotYet) -> std::result::Result<Result, String> {
    let requirements = report
        .get("per_requirement")
        .and_then(Value::as_object)
        .ok_or("the report holds no `per_requirement`")?;
    let mut result = Result::new();
    for (id, requirement) in requirements {
        let status = requirement
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let transports = requirement.get("transports").and_then(Value::as_object);
        let ran = transports.is_some_and(|transports| !transports.is_empty());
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
                Word {
                    level: level.to_owned(),
                    ..word((id, binding), (on, ran), status, not_yet)
                }
            })
            .collect();
        result.insert(id.clone(), words);
    }
    Ok(result)
}

/// Returns the result's failures: each requirement and binding whose word is `fail`.
#[must_use]
pub fn failures(result: &Result) -> Vec<String> {
    let mut failed = Vec::new();
    for (id, words) in result {
        for ((_, binding), word) in BINDINGS.iter().zip(words) {
            if word.word == "fail" {
                failed.push(format!("{id} {binding}: {}", word.reason));
            }
        }
    }
    failed
}

/// Returns the result's table as the run prints it: one line for each requirement.
#[must_use]
pub fn table(result: &Result) -> String {
    let mut out = String::new();
    for (id, words) in result {
        let _ = write!(out, "{id:<26}");
        for ((_, binding), word) in BINDINGS.iter().zip(words) {
            let _ = write!(out, " {binding} {:<22}", word.word);
        }
        out.push('\n');
    }
    out
}

/// Returns how many of each word the result holds, in a line.
#[must_use]
pub fn counted(result: &Result) -> String {
    let count = |must: bool| {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for word in result
            .values()
            .flatten()
            .filter(|word| (word.level == "MUST") == must)
        {
            *counts.entry(word.word.as_str()).or_default() += 1;
        }
        counts
            .iter()
            .map(|(word, count)| format!("{count} {word}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let musts = result
        .values()
        .filter(|words| words.iter().any(|word| word.level == "MUST"))
        .count();
    format!(
        "{musts} MUST requirements, on each binding: {}; the rest: {}",
        count(true),
        count(false)
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{CARD, DEPARTURES, NotYet, OURS, OWN, failures, read};

    /// Returns a case the kit reports `status` for on both bindings.
    pub(super) fn case(status: &str) -> Value {
        json!({ "status": status, "transports": { "jsonrpc": status, "http_json": status } })
    }

    /// Returns the words of `id` in `report`'s result, binding by binding, with `list` not yet.
    fn words(report: &Value, list: &NotYet, id: &str) -> Vec<String> {
        let result = read(report, list).unwrap_or_default();
        result.get(id).map_or_else(Vec::new, |words| {
            words.iter().map(|word| word.word.clone()).collect()
        })
    }

    /// Returns the `not yet` list naming `ids` on both bindings.
    pub(super) fn listed(ids: &[&str]) -> NotYet {
        ids.iter()
            .flat_map(|id| {
                ["jsonrpc", "http_json"].map(|binding| {
                    (
                        ((*id).to_owned(), binding.to_owned()),
                        "task lists aren't served yet".to_owned(),
                    )
                })
            })
            .collect()
    }

    /// A report is read into the words, binding by binding, and the kit's summary is not trusted.
    ///
    /// Scenario: a report where one requirement passes on both bindings; one passes on JSON-RPC
    /// and is skipped on HTTP+JSON, which the kit's own summary calls passed; the departure
    /// fails; a case on the `not yet` list fails; a push requirement is skipped; and one is
    /// manual.
    ///
    /// Expected behavior:
    /// - the first is `pass` twice;
    /// - the second fails on HTTP+JSON, a skip the card does not explain;
    /// - the departure, the listed case, the push and the manual read `departure`, `not yet`,
    ///   `doesn't apply` and `not tested by the kit`;
    /// - the failures name the second alone.
    #[test]
    fn a_report_is_read_binding_by_binding() {
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": case("PASS"),
            "CORE-GET-001": { "status": "PASS", "transports": { "jsonrpc": "PASS", "http_json": "SKIPPED" } },
            "DM-MSG-001": case("FAIL"),
            "CORE-LIST-001": case("FAIL"),
            "PUSH-GET-001": case("SKIPPED"),
            "CARD-SIGN-001": { "status": "MANUAL", "transports": {} }
        }});
        let list = listed(&["CORE-LIST-001"]);

        assert_eq!(words(&report, &list, "CORE-SEND-001"), ["pass", "pass"]);
        assert_eq!(words(&report, &list, "CORE-GET-001"), ["pass", "fail"]);
        assert_eq!(
            words(&report, &list, "DM-MSG-001"),
            ["departure", "departure"]
        );
        assert_eq!(
            words(&report, &list, "CORE-LIST-001"),
            ["not yet", "not yet"]
        );
        assert_eq!(
            words(&report, &list, "PUSH-GET-001"),
            ["doesn't apply", "doesn't apply"]
        );
        assert_eq!(
            words(&report, &list, "CARD-SIGN-001"),
            ["not tested by the kit", "not tested by the kit"]
        );
        assert_eq!(
            failures(&read(&report, &list).unwrap_or_default()),
            ["CORE-GET-001 http_json: skipped, and the card does not explain it"]
        );
    }

    /// The kit's status comes first, and the `not yet` list is strict both ways.
    ///
    /// Scenario: a made-up report in which the kit failed a case off every list, one under each
    /// start that `doesn't apply` speaks of (the card's and another binding's), and one under each
    /// of our own tests' starts; the departure failed; and, on the `not yet` list, one case the
    /// kit passed, one it skipped, one it never ran and one it failed.
    ///
    /// Expected behavior:
    /// - each failure off the `not yet` list reads `fail`: never `doesn't apply`;
    /// - the departure reads `departure`;
    /// - the listed cases the kit passed, skipped or never ran read `fail`, saying to take the
    ///   row out;
    /// - the listed case the kit failed reads `not yet`.
    #[test]
    fn the_kit_s_status_comes_first_and_the_not_yet_list_is_strict() {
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
        cases.insert("CORE-LIST-001".to_owned(), case("PASS"));
        cases.insert("CORE-LIST-002".to_owned(), case("SKIPPED"));
        cases.insert(
            "CORE-LIST-003".to_owned(),
            json!({ "status": "NOT TESTED", "transports": {} }),
        );
        cases.insert("CORE-LIST-004".to_owned(), case("FAIL"));
        let report = json!({ "per_requirement": cases });
        let list = listed(&[
            "CORE-LIST-001",
            "CORE-LIST-002",
            "CORE-LIST-003",
            "CORE-LIST-004",
        ]);
        let result = read(&report, &list).unwrap_or_default();

        for id in &failed {
            assert_eq!(words(&report, &list, id), ["fail", "fail"], "{id}");
        }
        assert_eq!(
            words(&report, &list, "DM-MSG-001"),
            ["departure", "departure"]
        );
        for id in ["CORE-LIST-001", "CORE-LIST-002", "CORE-LIST-003"] {
            let reasons: Vec<&str> = result[id].iter().map(|word| word.reason.as_str()).collect();
            assert_eq!(words(&report, &list, id), ["fail", "fail"], "{id}");
            assert!(
                reasons
                    .iter()
                    .all(|reason| reason.contains("take the row out")),
                "{id}"
            );
        }
        assert_eq!(
            words(&report, &list, "CORE-LIST-004"),
            ["not yet", "not yet"]
        );
    }

    /// The lists are pinned: the departure, what the card explains, the requirements of one
    /// binding, and the starts of the requirements our own tests hold.
    ///
    /// Scenario: the four lists, by their starts.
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
                "BIND-EQUIV-004",
                "BIND-EQUIV-",
                "BIND-FIELD-",
                "CARD-CLIENT-",
                "CARD-SIGN-",
                "VER-CLIENT-",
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

    /// Each test of ours a row names is one the tree holds, as a `#[test]` that is not ignored.
    ///
    /// Scenario: every name of the form `file::test` in [`OURS`], on each binding.
    ///
    /// Expected behavior:
    /// - each is a function of that name in `api-a2a`'s tests, at that file, marked `#[test]` and
    ///   not `#[ignore]`.
    #[test]
    fn named_tests_are_in_the_tree() {
        let tests = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/contexts/plane/api/api-a2a/tests/api-a2a/"
        );
        let names = OURS
            .iter()
            .flat_map(|(_, jsonrpc, http_json)| [*jsonrpc, *http_json])
            .filter(|reason| !reason.starts_with("doesn't apply"))
            .flat_map(|reason| reason.split([';', ' ']))
            .filter(|word| word.contains("::"));
        for name in names {
            let (path, function) = name.rsplit_once("::").unwrap_or_default();
            let file = std::fs::read_to_string(format!("{tests}{}.rs", path.replace("::", "/")))
                .unwrap_or_default();
            // A `#[test]`, then attributes and documents alone, then the function itself.
            let marked = file.split("#[test]").skip(1).any(|after| {
                let (head, rest) = after.split_once("fn ").unwrap_or_default();
                rest.starts_with(&format!("{function}(")) && !head.contains("#[ignore")
            });
            assert!(marked, "`{name}` is no test of `api-a2a`'s tests that runs");
        }
    }
}
