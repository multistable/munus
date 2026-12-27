// SPDX-License-Identifier: Apache-2.0
//! A plan through the built program against a running munus (§5), each next action taken as a
//! shell reads the line printed: the plan's read, the apply its read offers, what became of each
//! address; an apply whose pass failed refused with how the plan ended and leading to its read; a
//! plan another seat reads and applies as nothing of its own; a plan that expired, refused at its
//! apply and leading to its making again, on a server whose clock only a call moves; and a plan
//! that asks for a wake left to the server, which names the wake.

use std::process::Command;

use serde_json::{Value, json};
use wire::{Advance, Natural};

use super::{Place, leaf, rule_of, served, served_with};
use crate::serve::running::Running;

/// Returns the words after `munus` of the next action `line` offers first, as a shell reads them:
/// the one it offers, but where it names an address nobody holds, after which it offers the read of
/// the sender's seat.
pub(super) fn next(line: &Value) -> Vec<String> {
    let offered = line["next_actions"].as_array().cloned().unwrap_or_default();
    let commands: Vec<&str> = (offered.iter())
        .filter_map(|next| next["command"].as_str())
        .collect();
    let [command, more @ ..] = commands.as_slice() else {
        panic!("no next action: {line}");
    };
    let unheld = line["result"].get("unheld").is_some();
    let seat = ["munus read seat"];
    assert_eq!(more, if unheld { &seat[..] } else { &[] }, "{line}");
    let words = command.strip_prefix("munus ").unwrap_or_default();
    let read = Command::new("/bin/sh")
        .args([
            "-c",
            r#"eval "set -- $1" && printf '%s\n' "$@""#,
            "sh",
            words,
        ])
        .output()
        .unwrap();
    assert!(read.status.success(), "no line a shell reads: {command}");
    String::from_utf8(read.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Runs `words` as `who` in `place`, and returns the line it printed.
pub(super) fn ran<W: AsRef<str>>(place: &Place, who: &str, words: &[W]) -> Value {
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    leaf(place, who, &words)
}

/// A running munus in `place` whose owner declares the role `agent`, open to any principal and
/// keyed by seat, where `who` each start a session; and its port.
fn started(place: &Place, who: &[&str]) -> (Running, String) {
    seated(place, who, served(place))
}

/// The running munus `serving` in `place`, as [`started`] makes it: its owner declares the role
/// `agent`, and `who` each start a session; and its port.
pub(super) fn seated(place: &Place, who: &[&str], serving: (Running, u16)) -> (Running, String) {
    let (running, port) = serving;
    let port = port.to_string();
    let setup = leaf(place, "setup", &rule_of(&port, &["agent"]));
    assert_eq!(setup["ok"], true, "{setup}");
    for one in who {
        let started = ran(
            place,
            one,
            &[
                "register", "--role", "agent", "--data", "data", "--port", &port,
            ],
        );
        assert_eq!(started["ok"], true, "{started}");
    }
    (running, port)
}

/// The gated act a plan's line names in `opened`, its one fact.
fn gated(planned: &Value) -> &str {
    match planned["result"]["opened"].as_array().map(Vec::as_slice) {
        Some([fact]) if fact["kind"] == "gated_act" => fact["fact"].as_str().unwrap_or_default(),
        _ => panic!("no one gated act: {planned}"),
    }
}

/// A plan leads, by its next actions, to its read, to the apply of what that read shows, and to
/// what became of each address; an apply of it again is refused as a plan that passed.
///
/// Scenario: a running munus whose owner declares the role `agent`; `ana` starts a session and
/// plans `status` to `agent/k1` and `agent/k2`; then runs each line offered, as a shell reads it:
/// the plan's, the read's and the apply's; then the apply again (§5, §4.7).
///
/// Expected behavior:
/// - the plan names its gated act alone, and offers its read;
/// - the read shows the plan waiting, and offers the apply of its digest, the plan's;
/// - the apply names one message, and offers the wait on it for no second, which lists a task at
///   each address in the order planned, then `munus read seat`, since it names each address as one
///   that nobody holds, which the plan's own receipt did not say;
/// - the apply again is refused `plan_ended`, `state` `passed`.
#[test]
fn a_plan_leads_by_its_next_actions_to_its_read_its_apply_and_each_address() {
    let place = Place::made("planned");
    let (_running, _port) = started(&place, &["ana"]);
    let planned = ran(
        &place,
        "ana",
        &["send", "agent/k1", "agent/k2", "--text", "status", "--plan"],
    );
    let to_read = next(&planned);
    let read = ran(&place, "ana", &to_read);
    let to_apply = next(&read);
    let applied = ran(&place, "ana", &to_apply);
    let waited = ran(&place, "ana", &next(&applied));
    let again = ran(&place, "ana", &to_apply);

    assert_eq!(to_read, ["read", "gated", gated(&planned)], "{planned}");
    assert_eq!(read["result"]["gated"]["state"], "waiting", "{read}");
    let digest = planned["result"]["plan"]["digest"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(to_apply, ["apply", digest], "{read}");
    let opened = &applied["result"]["opened"];
    assert_eq!(opened.as_array().map(Vec::len), Some(1), "{applied}");
    assert_eq!(opened[0]["kind"], "message", "{applied}");
    let unheld = &applied["result"]["unheld"];
    assert_eq!(unheld, &json!(["agent/k1", "agent/k2"]), "{applied}");
    assert_eq!(planned["result"].get("unheld"), None, "{planned}");
    let to: Vec<&Value> = (waited["result"]["seen"].as_array().into_iter().flatten())
        .map(|seen| &seen["task"]["to"])
        .collect();
    assert_eq!(to, [&json!("agent/k1"), &json!("agent/k2")], "{waited}");
    assert_eq!(again["error"]["reason"], "plan_ended", "{again}");
    assert_eq!(
        again["error"]["details"],
        json!({ "state": "passed" }),
        "{again}"
    );
}

/// An apply whose pass failed is refused with how its plan ended and the failed check's values, and
/// leads to the read of its plan, which shows that ending and offers no apply; another seat reads
/// the plan as nothing, and its apply names no plan of its own.
///
/// Scenario: a running munus whose owner declares the role `agent`; `ana` and `bo` start sessions;
/// `ana` plans `status` to `agent/k1` and `agnet/k2`, a role no one declared, and runs the lines
/// offered: the read, the apply, then the line the apply's refusal offers, then the apply again.
/// `bo` runs the read and the apply `ana` was offered (§5).
///
/// Expected behavior:
/// - the apply is refused `plan_ended`, its details the state `undeclared`, the nearest role,
///   `agent`, and the address that names no declared role, `agnet/k2`, and offers the read of its
///   gated act;
/// - that read shows the plan ended `undeclared`, and offers nothing;
/// - the apply again is refused `plan_ended` by the server, its `state` `undeclared` alone, and
///   offers to make the plan again, `munus send --help`, the plan never being applied again;
/// - bo's read shows nothing, and bo's apply is refused `plan_digest`.
#[test]
fn an_apply_whose_pass_failed_is_refused_with_its_values_and_leads_to_its_plan_s_read() {
    let place = Place::made("failed");
    let (_running, _port) = started(&place, &["ana", "bo"]);
    let planned = ran(
        &place,
        "ana",
        &["send", "agent/k1", "agnet/k2", "--text", "status", "--plan"],
    );
    let to_read = next(&planned);
    let to_apply = next(&ran(&place, "ana", &to_read));
    let applied = ran(&place, "ana", &to_apply);
    let to_ended = next(&applied);
    let ended = ran(&place, "ana", &to_ended);
    let again = ran(&place, "ana", &to_apply);
    let bo_read = ran(&place, "bo", &to_read);
    let bo_applied = ran(&place, "bo", &to_apply);

    assert_eq!(applied["error"]["reason"], "plan_ended", "{applied}");
    let details = json!({ "state": "undeclared", "nearest": ["agent"], "address": "agnet/k2" });
    assert_eq!(applied["error"]["details"], details, "{applied}");
    assert_eq!(to_ended, ["read", "gated", gated(&planned)], "{applied}");
    assert_eq!(ended["result"]["gated"]["state"], "ended", "{ended}");
    assert_eq!(ended["result"]["gated"]["ending"], "undeclared", "{ended}");
    assert_eq!(ended["next_actions"], json!([]), "{ended}");
    assert_eq!(
        again["error"]["details"],
        json!({ "state": "undeclared" }),
        "{again}"
    );
    assert_eq!(next(&again), ["send", "--help"], "{again}");
    assert_eq!(bo_read["result"], json!({ "nothing": {} }), "{bo_read}");
    assert_eq!(bo_applied["error"]["reason"], "plan_digest", "{bo_applied}");
}

/// A plan that expired is refused at its first apply with its state alone, and leads to its making
/// again, since it is never applied again; its read shows it expired and offers nothing.
///
/// Scenario: a running munus whose clock only a call moves, whose owner declares the role `agent`;
/// `ana` starts a session and plans `status` to `agent/k1` and `agent/k2`, expiring a second on;
/// she runs the read it offers, and keeps the apply that read offers; the owner moves the clock a
/// second past the plan's expiry; then `ana` runs that apply, and the line its refusal offers (§5).
///
/// Expected behavior:
/// - the apply is refused `plan_ended`, its details the state `expired` alone;
/// - it offers to make the plan again, `munus send --help`, which runs;
/// - the read of the plan shows it expired, and offers nothing.
#[test]
fn a_plan_that_expired_is_refused_at_its_apply_and_leads_to_its_making_again() {
    let place = Place::made("expired");
    let (running, _port) = seated(
        &place,
        &["ana"],
        served_with(&place, 0, &["--clock", "held"]),
    );
    let planned = ran(
        &place,
        "ana",
        &[
            "send",
            "agent/k1",
            "agent/k2",
            "--text",
            "status",
            "--plan",
            "--expires-in",
            "1",
        ],
    );
    let to_read = next(&planned);
    let to_apply = next(&ran(&place, "ana", &to_read));
    let expires: u64 = (planned["result"]["plan"]["expires"].as_str())
        .and_then(|expires| expires.parse().ok())
        .unwrap();
    let past = Advance::new(Natural::from(expires + 1));
    assert!(
        running.client("owner").clock(&past).is_ok(),
        "the clock moved"
    );

    let applied = ran(&place, "ana", &to_apply);
    let to_make = next(&applied);
    let made = ran(&place, "ana", &to_make);
    let read = ran(&place, "ana", &to_read);

    assert_eq!(applied["error"]["reason"], "plan_ended", "{applied}");
    assert_eq!(
        applied["error"]["details"],
        json!({ "state": "expired" }),
        "{applied}"
    );
    assert_eq!(to_make, ["send", "--help"], "{applied}");
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(read["result"]["gated"]["state"], "expired", "{read}");
    assert_eq!(read["next_actions"], json!([]), "{read}");
}

/// A plan to one address that asks for a wake is left to the server, which builds no such plan:
/// its refusal's stop names the wake, so that the line says what to drop.
///
/// Scenario: a running munus whose owner declares the role `agent`; `ana` starts a session and
/// plans `status` to `agent/k1` alone with `--wake` (§5; §8.4, rule 7).
///
/// Expected behavior:
/// - the plan is refused `not_built`, and its details name the wake.
#[test]
fn a_plan_that_asks_for_a_wake_is_refused_by_the_server_naming_the_wake() {
    let place = Place::made("woken");
    let (_running, _port) = started(&place, &["ana"]);

    let planned = ran(
        &place,
        "ana",
        &["send", "agent/k1", "--text", "status", "--plan", "--wake"],
    );

    assert_eq!(planned["error"]["reason"], "not_built", "{planned}");
    let said = planned["error"]["details"].to_string();
    assert!(said.contains("wake"), "{planned}");
}
