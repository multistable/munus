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

use serde_json::Value;

/// The bindings the kit runs on munus, as the report names them, and as the file does.
pub const BINDINGS: [(&str, &str); 2] = [("jsonrpc", "jsonrpc"), ("http_json", "http_json")];

/// The one departure the design names (§3.9): a send is answered a task, never a bare message.
pub const DEPARTURES: [(&str, &str); 1] = [(
    "DM-MSG-001",
    "a send is answered a Task, since every send is owed and followed; the text allows either",
)];

/// What a later package brings, by the start of the requirement's id, and the package.
pub const NOT_YET: [(&str, &str); 1] = [("CORE-LIST-", "A5, lists")];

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

/// What holds a requirement the kit does not test on a binding, by the start of its id: our own
/// test, or the reason it does not apply. No requirement the kit leaves untested is without one.
pub const OURS: [(&str, &str); 23] = [
    (
        "AUTH-INTASK-",
        "doesn't apply: munus asks for no authorization within a task (§7.6)",
    ),
    (
        "AUTH-SCOPE-",
        "callers::a_principal_acts_as_the_seat_it_is_given",
    ),
    (
        "AUTH-SERVER-001",
        "doesn't apply: a client's duty, to verify the server's certificate",
    ),
    (
        "AUTH-SERVER-002",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "AUTH-TLS-",
        "doesn't apply: munus speaks plain HTTP behind the TLS that a deployment ends (docs/a2a.md, In production)",
    ),
    ("BIND-EQUIV-", "bindings::both_bindings_give_one_result"),
    (
        "BIND-FIELD-",
        "conforms::the_proto_s_names_are_read_in_a_body_and_not_in_a_query",
    ),
    ("CARD-CLIENT-", "doesn't apply: a client's duty"),
    ("CARD-SIGN-", "doesn't apply: the card carries no signature"),
    ("VER-CLIENT-", "doesn't apply: a client's duty"),
    ("VER-SERVER-", "bindings::both_bindings_give_one_result"),
    (
        "CORE-HIST-005",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    (
        "CORE-HIST-006",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    ("CORE-HIST-", "tasks::a_history_is_cut_from_its_old_end"),
    (
        "CORE-CANCEL-",
        "cancels::a_cancel_ends_a_task_and_not_one_that_ended",
    ),
    ("CORE-GET-", "hidden::another_s_task_and_no_task_read_alike"),
    (
        "CORE-SEND-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-MULTI-",
        "sends::a_send_on_a_task_joins_it_and_an_ended_task_takes_none",
    ),
    (
        "CORE-EXECUTION-MODE-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-CAP-",
        "bindings::what_is_not_served_says_so_on_both_bindings",
    ),
    (
        "CORE-ERR-",
        "conforms::each_standard_error_has_its_code_and_its_shape",
    ),
    ("DM-", "types::every_value_munus_needs_is_carried_whole"),
    (
        "STREAM-SUB-",
        "streams::a_stream_s_raw_bytes_are_events_of_the_call_s_binding_and_end",
    ),
];

/// One requirement's word on one binding, with its reason where the word needs one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Word {
    /// The word.
    pub word: String,
    /// Why, where the word is not `pass`.
    pub reason: String,
}

/// The result: each requirement, by its id, and its word on each binding, in `BINDINGS`' order.
pub type Result = BTreeMap<String, Vec<Word>>;

/// Returns the start of `id` that a list names, and its reason, where one does.
fn listed<'a>(id: &str, list: &'a [(&'a str, &'a str)]) -> Option<&'a str> {
    list.iter()
        .find(|(start, _)| id.starts_with(start))
        .map(|(_, reason)| *reason)
}

/// Returns the word of `id` on `binding`, whose report reads `status` there, and `ran` on some
/// binding, the requirement's own status `requirement`.
fn word(id: &str, binding: &str, (status, ran): (Option<&str>, bool), requirement: &str) -> Word {
    let made = |word: &str, reason: &str| Word {
        word: word.to_owned(),
        reason: reason.to_owned(),
    };
    if let Some(package) = listed(id, &NOT_YET) {
        return made("not yet", package);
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
        listed(id, &OURS).map_or_else(
            || {
                made(
                    "fail",
                    "the kit does not test it, and no test of ours is named",
                )
            },
            |ours| made("not tested by the kit", ours),
        )
    };
    // A requirement the kit judges once for the server, as of its card, reads alike on each.
    let status = if ran { status } else { Some(requirement) };
    match (status, requirement) {
        (_, "MANUAL" | "NOT TESTED") => untested(),
        (Some("PASS"), _) => made("pass", ""),
        (Some("FAIL"), _) => listed(id, &DEPARTURES).map_or_else(
            || made("fail", "the kit's test failed"),
            |reason| made("departure", reason),
        ),
        (Some("SKIPPED"), _) => match listed(id, &OURS) {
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
pub fn read(report: &Value) -> std::result::Result<Result, String> {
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
                word(id, binding, (on, ran), status)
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

/// Returns the result as the file writes it: a table of each requirement, its word on each
/// binding, and the reason where a word needs one.
#[must_use]
pub fn written(result: &Result, header: &str) -> String {
    let mut out = String::from(header);
    for (id, words) in result {
        let _ = write!(out, "\n[\"{id}\"]\n");
        for ((_, binding), word) in BINDINGS.iter().zip(words) {
            let _ = writeln!(out, "{binding} = \"{}\"", word.word);
        }
        let mut reasons: Vec<&str> = words
            .iter()
            .map(|word| word.reason.as_str())
            .filter(|reason| !reason.is_empty())
            .collect();
        reasons.dedup();
        if !reasons.is_empty() {
            let _ = writeln!(out, "why = \"{}\"", reasons.join("; "));
        }
    }
    out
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
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for words in result.values() {
        for word in words {
            *counts.entry(word.word.as_str()).or_default() += 1;
        }
    }
    counts
        .iter()
        .map(|(word, count)| format!("{count} {word}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{failures, read};

    /// A report is read into the words, binding by binding, and the kit's summary is not trusted.
    ///
    /// Scenario: a report where one requirement passes on both bindings; one passes on JSON-RPC
    /// and is skipped on HTTP+JSON, which the kit's own summary calls passed; the departure
    /// fails; a list fails; a push requirement is skipped; and one is manual.
    ///
    /// Expected behavior:
    /// - the first is `pass` twice;
    /// - the second fails on HTTP+JSON, a skip the card does not explain;
    /// - the departure, the list, the push and the manual read `departure`, `not yet`,
    ///   `doesn't apply` and `not tested by the kit`;
    /// - the failures name the second alone.
    #[test]
    fn a_report_is_read_binding_by_binding() {
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": { "status": "PASS", "transports": { "jsonrpc": "PASS", "http_json": "PASS" } },
            "CORE-GET-001": { "status": "PASS", "transports": { "jsonrpc": "PASS", "http_json": "SKIPPED" } },
            "DM-MSG-001": { "status": "FAIL", "transports": { "jsonrpc": "FAIL", "http_json": "FAIL" } },
            "CORE-LIST-001": { "status": "FAIL", "transports": { "jsonrpc": "FAIL", "http_json": "FAIL" } },
            "PUSH-GET-001": { "status": "SKIPPED", "transports": { "jsonrpc": "SKIPPED", "http_json": "SKIPPED" } },
            "CARD-SIGN-001": { "status": "MANUAL", "transports": {} }
        }});

        let result = read(&report).unwrap();
        let words =
            |id: &str| -> Vec<String> { result[id].iter().map(|word| word.word.clone()).collect() };

        assert_eq!(words("CORE-SEND-001"), ["pass", "pass"]);
        assert_eq!(words("CORE-GET-001"), ["pass", "fail"]);
        assert_eq!(words("DM-MSG-001"), ["departure", "departure"]);
        assert_eq!(words("CORE-LIST-001"), ["not yet", "not yet"]);
        assert_eq!(words("PUSH-GET-001"), ["doesn't apply", "doesn't apply"]);
        assert_eq!(
            words("CARD-SIGN-001"),
            ["not tested by the kit", "not tested by the kit"]
        );
        assert_eq!(
            failures(&result),
            ["CORE-GET-001 http_json: skipped, and the card does not explain it"]
        );
    }
}
