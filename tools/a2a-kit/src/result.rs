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
    match (status, requirement) {
        (_, "MANUAL" | "NOT TESTED") => untested(),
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
                word((id, binding), (on, ran), status, not_yet)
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

/// Returns whether `id` is in the kit's own form: upper-case words of letters and `_`, then `-`
/// and digits or upper-case letters, a lower-case letter at its end at most, as `CORE-MULTI-001a`.
#[must_use]
pub fn kit_id(id: &str) -> bool {
    let mut parts = id.split('-');
    let first = parts.next().unwrap_or_default();
    let named = !first.is_empty()
        && first
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte == b'_');
    let rest: Vec<&str> = parts.collect();
    let last = rest.len().saturating_sub(1);
    named
        && !rest.is_empty()
        && rest.iter().enumerate().all(|(at, part)| {
            let body = if at == last {
                part.strip_suffix(|letter: char| letter.is_ascii_lowercase())
                    .unwrap_or(part)
            } else {
                part
            };
            !body.is_empty()
                && body
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        })
}

/// Returns the result as the file writes it, by TOML's own writer: a table of each requirement,
/// its word on each binding, and the reason where a word needs one.
///
/// # Errors
///
/// The words of a requirement whose id is not in the kit's form ([`kit_id`]).
pub fn written(result: &Result, header: &str) -> std::result::Result<String, String> {
    use toml_writer::TomlWrite as _;
    let mut out = String::from(header);
    for (id, words) in result {
        if !kit_id(id) {
            return Err(format!(
                "the report names a requirement `{id}`, which is no id of the kit's form"
            ));
        }
        let mut reasons: Vec<&str> = words
            .iter()
            .map(|word| word.reason.as_str())
            .filter(|reason| !reason.is_empty())
            .collect();
        reasons.dedup();
        let why = reasons.join("; ");
        let wrote = out
            .newline()
            .and_then(|()| out.open_table_header())
            .and_then(|()| out.key(id.as_str()))
            .and_then(|()| out.close_table_header())
            .and_then(|()| out.newline())
            .and_then(|()| {
                BINDINGS
                    .iter()
                    .zip(words)
                    .try_for_each(|((_, binding), word)| {
                        out.key(*binding)?;
                        out.keyval_sep()?;
                        out.value(word.word.as_str())?;
                        out.newline()
                    })
            })
            .and_then(|()| {
                if why.is_empty() {
                    return Ok(());
                }
                out.key("why")?;
                out.keyval_sep()?;
                out.value(why.as_str())?;
                out.newline()
            });
        wrote.map_err(|error| error.to_string())?;
    }
    Ok(out)
}

/// Returns the words the committed file holds, by requirement, each binding's in `BINDINGS`'
/// order.
///
/// # Errors
///
/// The words of a file that is no TOML, or not the file's shape.
pub fn committed(text: &str) -> std::result::Result<BTreeMap<String, Vec<String>>, String> {
    use toml::de::{DeTable, DeValue};
    let document =
        DeTable::parse(text).map_err(|error| format!("the result's file is no TOML: {error}"))?;
    let mut held = BTreeMap::new();
    for (id, row) in document.get_ref() {
        let DeValue::Table(row) = row.get_ref() else {
            return Err(format!(
                "`{}` of the result's file is no table",
                id.get_ref()
            ));
        };
        let words = BINDINGS
            .iter()
            .map(
                |(_, binding)| match row.get(*binding).map(toml::Spanned::get_ref) {
                    Some(DeValue::String(word)) => word.to_string(),
                    _ => String::new(),
                },
            )
            .collect();
        held.insert(id.get_ref().to_string(), words);
    }
    Ok(held)
}

/// Returns the `not yet` list of the committed file `text`: each requirement and binding it reads
/// `not yet`, by exact id, with the row's reason.
///
/// # Errors
///
/// The words of a file that is no TOML, or a `not yet` row with no reason.
pub fn not_yet(text: &str) -> std::result::Result<NotYet, String> {
    use toml::de::{DeTable, DeValue};
    let document =
        DeTable::parse(text).map_err(|error| format!("the result's file is no TOML: {error}"))?;
    let mut list = NotYet::new();
    for (id, row) in document.get_ref() {
        let DeValue::Table(row) = row.get_ref() else {
            continue;
        };
        let why = match row.get("why").map(toml::Spanned::get_ref) {
            Some(DeValue::String(why)) => why.to_string(),
            _ => String::new(),
        };
        for (_, binding) in BINDINGS {
            if let Some(DeValue::String(word)) = row.get(binding).map(toml::Spanned::get_ref)
                && word == "not yet"
            {
                if why.is_empty() {
                    return Err(format!("`{}` reads `not yet` with no reason", id.get_ref()));
                }
                list.insert((id.get_ref().to_string(), binding.to_owned()), why.clone());
            }
        }
    }
    Ok(list)
}

/// Returns each row and binding where the run's `result` departs from the committed file `held`
/// in a way only a change of the file may make: a word other than `pass` the file does not hold.
/// A case that now passes where the file holds another word only shrinks the file, and passes.
#[must_use]
pub fn unheld(result: &Result, held: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut found = Vec::new();
    for (id, words) in result {
        for (at, ((_, binding), word)) in BINDINGS.iter().zip(words).enumerate() {
            let filed = held.get(id).and_then(|row| row.get(at)).map(String::as_str);
            if word.word != "pass" && word.word != "fail" && filed != Some(word.word.as_str()) {
                found.push(format!(
                    "{id} {binding}: `{}`, which the committed file does not hold (it holds {})",
                    word.word,
                    filed.map_or_else(|| "nothing".to_owned(), |filed| format!("`{filed}`"))
                ));
            }
        }
    }
    found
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
    use std::collections::BTreeMap;

    use serde_json::{Map, Value, json};

    use super::{
        CARD, DEPARTURES, NotYet, OURS, OWN, failures, kit_id, not_yet, read, unheld, written,
    };

    /// Returns a case the kit reports `status` for on both bindings.
    fn case(status: &str) -> Value {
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
    fn listed(ids: &[&str]) -> NotYet {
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
            .chain(OURS.iter().map(|(start, _)| *start))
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
            starts(&OURS),
            [
                "AUTH-INTASK-",
                "AUTH-SCOPE-",
                "AUTH-SERVER-001",
                "AUTH-SERVER-002",
                "AUTH-TLS-",
                "BIND-EQUIV-",
                "BIND-FIELD-",
                "CARD-CLIENT-",
                "CARD-SIGN-",
                "VER-CLIENT-",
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

    /// The `not yet` list is the committed file's, by exact id and binding, with its reason.
    ///
    /// Scenario: a file with one row `not yet` on both bindings, one `pass`, and one `not yet`
    /// with no reason.
    ///
    /// Expected behavior:
    /// - the first two read into a list of the first row alone, with its reason;
    /// - the third is refused.
    #[test]
    fn the_not_yet_list_is_the_file_s_by_exact_id() {
        let file = "[CORE-LIST-001]\njsonrpc = \"not yet\"\nhttp_json = \"not yet\"\nwhy = \"task lists aren't served yet\"\n\n[CORE-SEND-001]\njsonrpc = \"pass\"\nhttp_json = \"pass\"\n";

        assert_eq!(not_yet(file), Ok(listed(&["CORE-LIST-001"])));
        assert!(not_yet("[CORE-LIST-002]\njsonrpc = \"not yet\"\n").is_err());
    }

    /// A word other than `pass` that the committed file does not hold fails the run, and a case
    /// that now passes only shrinks the file.
    ///
    /// Scenario: a run where one case passes, one reads `doesn't apply` and one `not tested by the
    /// kit`, held to a file that holds `doesn't apply` for the first, nothing for the second, and
    /// `not tested by the kit` for the third.
    ///
    /// Expected behavior:
    /// - the second alone is named, on both bindings, as not in the file.
    #[test]
    fn a_word_the_file_does_not_hold_fails_and_a_pass_only_shrinks_it() {
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": case("PASS"),
            "PUSH-GET-001": case("SKIPPED"),
            "CARD-SIGN-001": { "status": "MANUAL", "transports": {} }
        }});
        let result = read(&report, &NotYet::new()).unwrap_or_default();
        let both = |word: &str| vec![word.to_owned(), word.to_owned()];
        let held = BTreeMap::from([
            ("CORE-SEND-001".to_owned(), both("doesn't apply")),
            ("CARD-SIGN-001".to_owned(), both("not tested by the kit")),
        ]);

        let found = unheld(&result, &held);

        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found.iter().all(|line| line.starts_with("PUSH-GET-001")),
            "{found:?}"
        );
    }

    /// The file is written by TOML's writer, an id of the kit's form alone.
    ///
    /// Scenario: ids of the kit's form, and some that are not, one with a `"` in it; then a
    /// result that names that one.
    ///
    /// Expected behavior:
    /// - the kit's forms are taken and the others are not;
    /// - the result that names it is not written.
    #[test]
    fn only_an_id_of_the_kit_s_form_is_written() {
        for id in ["CORE-MULTI-001a", "HTTP_JSON-ERR-001", "CARD-SIGN-004"] {
            assert!(kit_id(id), "{id}");
        }
        for id in ["core-send-001", "X\"]-1", "CORE", "CORE--1"] {
            assert!(!kit_id(id), "{id}");
        }
        let report = json!({ "per_requirement": { "X\"]-1": case("PASS") } });
        assert!(written(&read(&report, &NotYet::new()).unwrap_or_default(), "").is_err());
    }
}
