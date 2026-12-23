// SPDX-License-Identifier: Apache-2.0
//! A start with limits, the lines of §6.7 `MUNUS_CHARTER_LIMITS` sets, through the built program:
//! each line made to stand before the server listens, told to the log after its ready line, so
//! that the first messages read it; a `rule` of each line refused `limit_chartered` while it
//! serves; a restart that leaves a line out keeping it and naming it; a start refused at its port
//! that made its lines stand first; and limits alone, which leave a space's first take to declare
//! its own role.

use std::path::{Path, PathBuf};

use client::{Class, Failure};
use serde_json::{Value, json};
use wire::{Open, Reason, Receipt};

use super::super::missing;
use super::super::running::{RULE, Running, act, dev, registration};

/// The lines: the limit for a pair at 100 a day, the rate and the burst at 100 in their windows.
const LIMITS: &str = r#"{"limit for a pair":"100/24h","rate":"100/1h","burst":"100/1m"}"#;

/// The same lines but the burst.
const UNBURST: &str = r#"{"limit for a pair":"100/24h","rate":"100/1h"}"#;

/// Starts `munus serve` at `port`, its store in the data directory `data` where one is given and
/// in memory otherwise, its limits `limits`.
fn started(port: &str, data: Option<&Path>, limits: &str) -> Running {
    let mut words = vec!["--port", port];
    if let Some(data) = data {
        words.extend(["--data", data.to_str().unwrap()]);
    }
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Running::start_with(&folder, &words, &[("MUNUS_CHARTER_LIMITS", limits)])
}

/// Returns the lines `running` wrote after its ready line, each read as JSON, once it wrote
/// `count` of them, which it must.
fn told(running: &Running, count: usize) -> Vec<Value> {
    after_ready(&running.out_when(|text| text.lines().count() > count))
}

/// Returns the lines of `text` after its first, the ready line, each read as JSON.
fn after_ready(text: &str) -> Vec<Value> {
    (text.lines().skip(1))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Returns the line of `charter.applied` that says `limit` set at `value`, declared, under the id
/// that carries the charter's digest `digest` and the revision 0.
fn declared(limit: &str, value: &str, digest: &Value) -> Value {
    let digits = digest.as_str().unwrap().strip_prefix("sha256:").unwrap();
    json!({
        "event": "charter.applied", "level": "info",
        "limit": limit,
        "value": value,
        "change": "declared",
        "id": format!("charter:{digits}:limit:{limit}:0"),
    })
}

/// Returns the reason and the details of the refusal `answered` came to, panicking where it was
/// no refusal.
fn refused(answered: Result<Receipt, Failure>) -> (u16, Open<Reason>, Value) {
    match answered.map_err(|failure| failure.class().clone()) {
        Err(Class::Refused(problem)) => {
            let refusal = problem.refusal();
            let details = serde_json::to_value(refusal.details()).unwrap();
            (problem.status(), refusal.reason().clone(), details)
        }
        other => panic!("not a refusal: {other:?}"),
    }
}

/// A start makes each line of its limits stand before it listens, tells the log after its ready
/// line, and the first messages read them; while it serves, a `rule` of a line is refused; a
/// restart that leaves the burst out finds the other lines standing, writes nothing, and names
/// the burst at its value.
///
/// Scenario: a start on a data directory where nothing is, with the limit for a pair, the rate
/// and the burst at 100; the owner declares `agent`; ana and bo register; ana sends bo 21
/// messages, each its own; the owner makes a `rule` that sets the rate; the server is stopped by
/// `SIGTERM` and started again on the directory with the same lines but the burst; stopped so
/// again, and started on the directory with no limit at all.
///
/// Expected behavior:
/// - the first start's next lines are `charter.applied` of `burst`, `limit for a pair` and
///   `rate`, each `declared` at its value, under `charter:<digits>:limit:<line>:0`;
/// - each of the 21 messages lands: the default limit for a pair, 20, would refuse the 21st;
/// - the owner's `rule` is refused 409 `limit_chartered`, naming `rate`;
/// - the restart's one line after its ready line is `charter.extra` of `burst` at `100/1m`;
/// - the start with no limit names each line the space holds, in §6.7's order, as
///   `charter.extra` at its value, a window written in its largest whole unit.
#[test]
fn a_start_makes_its_limits_stand_and_a_restart_keeps_the_line_it_leaves_out() {
    let data = missing("munus-limits-applied");
    let mut first = started("0", Some(&data), LIMITS);
    let digest = first.ready().unwrap()["charter"].clone();
    let applied = told(&first, 3);
    let owner = first.client("owner");
    let ruled = owner.act(&dev(), &act(RULE));
    let seated = ["ana", "bo"].map(|who| first.client(who).act(&dev(), &registration(who)));
    let ana = first.client("ana");
    let sent: Vec<_> = (1..=21)
        .map(|k| {
            let line = format!(
                r#"{{"id":"s{k}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"message {k}"}}"#
            );
            ana.act(&dev(), &act(&line))
        })
        .collect();
    let by_hand = refused(owner.act(
        &dev(),
        &act(r#"{"id":"l1","act":"rule","as":"owner","declared":[["limit",[["rate","60/1h"]]]]}"#),
    ));
    let stopped = first.signalled("TERM");

    let mut second = started("0", Some(&data), UNBURST);
    second.ready().unwrap();
    let restarted = told(&second, 1);
    second.signalled("TERM");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let third = Running::start_in(&folder, &["--port", "0", "--data", data.to_str().unwrap()]);
    third.ready().unwrap();
    let unset = told(&third, 3);

    assert_eq!(
        applied,
        [
            declared("burst", "100/1m", &digest),
            declared("limit for a pair", "100/24h", &digest),
            declared("rate", "100/1h", &digest),
        ]
    );
    assert!(ruled.is_ok(), "{ruled:?}");
    assert!(seated.iter().all(Result::is_ok), "{seated:?}");
    assert!(sent.iter().all(Result::is_ok), "{sent:?}");
    assert_eq!(
        by_hand,
        (
            409,
            Open::Known(Reason::LimitChartered),
            json!({ "line": "rate" })
        )
    );
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
    assert_eq!(
        restarted,
        [json!({ "event": "charter.extra", "level": "info", "limit": "burst", "value": "100/1m" })]
    );
    let extra = |limit: &str, value: &str| json!({ "event": "charter.extra", "level": "info", "limit": limit, "value": value });
    assert_eq!(
        unset,
        [
            extra("rate", "100/1h"),
            extra("burst", "100/1m"),
            extra("limit for a pair", "100/1d"),
        ]
    );
}

/// A start refused at its port made its lines stand before it bound: the next start on the same
/// directory finds them standing.
///
/// Scenario: a server in memory at a port the system chose; a start on a data directory where
/// nothing is, at that same port, with the three lines; then a start on the directory at a port
/// the system chooses, with the same lines.
///
/// Expected behavior:
/// - the second start is refused `port_taken`;
/// - the third listens, ends 0 when it is stopped, and wrote no `charter.applied` line before its
///   end: each line was set before the second start's bind. Its log is read whole once it ended,
///   so a line a busy machine held back is in it, or, held past the bound on its stop line, makes
///   it end 1.
#[test]
fn a_start_refused_at_its_port_made_its_limits_stand_before_it_bound() {
    let data = missing("munus-limits-bound");
    let first = Running::start(&["--port", "0"]);
    let port = first.address().port().to_string();

    let mut second = started(&port, Some(&data), LIMITS);
    second.ended();
    let printed = second.out_once(|_| false);
    let mut third = started("0", Some(&data), LIMITS);
    let ready = third.ready();
    let stopped = third.signalled("TERM");
    let applied: Vec<Value> = (after_ready(&third.out_once(|_| false)).into_iter())
        .filter(|line| line["event"] == "charter.applied")
        .collect();

    let line: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(line["error"]["reason"], "port_taken", "{printed}");
    assert!(ready.is_some(), "{}", third.err());
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
    assert_eq!(applied, Vec::<Value>::new());
}

/// Limits alone declare no role: a space's first take declares its own, as a space with no
/// charter does.
///
/// Scenario: a start in memory with the three lines and no role; ana registers at `agent/ana`,
/// the space's first take.
///
/// Expected behavior:
/// - ana's registration lands, declaring `agent`.
#[test]
fn limits_alone_leave_the_first_take_to_declare_its_role() {
    let running = started("0", None, LIMITS);

    let ana = running.client("ana").act(&dev(), &registration("ana"));

    assert!(ana.is_ok(), "{ana:?}");
}

/// The largest values every store keeps: a length and a window of `999999999d`.
pub const LARGEST: &str = r#"{"repeats":"999999999d","limit for a pair":"1/999999999d"}"#;

/// Returns what two sends after a start come to, through `running`: the owner declares `agent`,
/// ana and bo register, and ana sends bo two messages, each its own.
pub fn two_sends(running: &Running) -> Vec<Result<Receipt, Failure>> {
    let owner = running.client("owner");
    assert!(owner.act(&dev(), &act(RULE)).is_ok());
    for who in ["ana", "bo"] {
        assert!(running.client(who).act(&dev(), &registration(who)).is_ok());
    }
    let ana = running.client("ana");
    (1..=2)
        .map(|k| {
            let line = format!(
                r#"{{"id":"s{k}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"message {k}"}}"#
            );
            ana.act(&dev(), &act(&line))
        })
        .collect()
}

/// At the largest length and window every store keeps, a start stands and its space computes
/// with them; one past it is refused at the start, in the check's words, and nothing is kept.
///
/// Scenario: a start on a data directory where nothing is, the repeats guard's window and the
/// limit for a pair's at `999999999d`, the limit for a pair at 1; the owner declares `agent`, ana
/// and bo register, and ana sends bo two messages; then a start on another directory with the
/// repeats guard's window at `1000000000d`.
///
/// Expected behavior:
/// - the first message lands, and the second is refused 409 `pair`: the window is read, with the
///   clock's time, at the send;
/// - the second start prints the refusal `settings_refused` of `charter.limits`, its change
///   giving `repeats` a length, and exits 1.
#[test]
fn the_largest_length_is_kept_and_computed_and_the_next_refused() {
    let data = missing("munus-limits-largest");
    let running = started("0", Some(&data), LARGEST);
    running.ready().unwrap();
    let sent = two_sends(&running);
    let past = missing("munus-limits-past");
    let mut refused_start = started("0", Some(&past), r#"{"repeats":"1000000000d"}"#);
    let status = refused_start.ended();
    let printed = refused_start.out_once(|_| false);

    assert!(sent[0].is_ok(), "{:?}", sent[0]);
    let pair = refused(sent[1].clone());
    assert_eq!((pair.0, pair.1), (409, Open::Known(Reason::Pair)));
    let line: Value = serde_json::from_str(&printed).unwrap();
    let details = &line["error"]["details"];
    assert_eq!(
        (&line["error"]["reason"], &details["setting"]),
        (&json!("settings_refused"), &json!("charter.limits"))
    );
    assert_eq!(
        details["change"],
        "Give `repeats` of `charter.limits` a length, as `24h`."
    );
    assert_eq!(status.and_then(|status| status.code()), Some(1));
}
