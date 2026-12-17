// SPDX-License-Identifier: Apache-2.0
//! The result: what the kit's report says of each requirement, on each binding, read by our code
//! into one of the design's words (§3.9), and the file that holds what a run must come to,
//! `docs/a2a-kit.toml`. The report is data: the file is written from what this module reads of
//! it, never copied from it, and the kit's own summary is not read, since it calls a requirement
//! passed where one binding passed and the other skipped.
//!
//! The words: `pass`; `departure`, a failure the design names; `doesn't apply`, a skip the card
//! explains, or a binding the card declares not; `not tested by the kit`, a requirement it lists
//! with no automated test. A failure, and a skip the
//! card does not explain, read `fail`, which no file may hold.

use std::collections::BTreeMap;
use std::fmt::Write as _;

mod file;
mod lists;

pub use file::{claim, committed, unheld, written};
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

/// The result: each requirement, by its id, and its word on each binding, in `BINDINGS`' order.
pub type Result = BTreeMap<String, Vec<Word>>;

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
                    ..word((id, binding), (on, ran), status)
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

    use super::{CARD, DEPARTURES, OURS, OWN, failures, read};

    /// Returns a case the kit reports `status` for on both bindings.
    pub(super) fn case(status: &str) -> Value {
        json!({ "status": status, "transports": { "jsonrpc": status, "http_json": status } })
    }

    /// Returns the words of `id` in `report`'s result, binding by binding.
    fn words(report: &Value, id: &str) -> Vec<String> {
        let result = read(report).unwrap_or_default();
        result.get(id).map_or_else(Vec::new, |words| {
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
    /// - the second fails on HTTP+JSON, a skip the card does not explain;
    /// - the departure, the push and the manual read `departure`, `doesn't apply` and `not tested
    ///   by the kit`;
    /// - the failures name the second alone.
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
        assert_eq!(words(&report, "CORE-GET-001"), ["pass", "fail"]);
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
            failures(&read(&report).unwrap_or_default()),
            ["CORE-GET-001 http_json: skipped, and the card does not explain it"]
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
}
