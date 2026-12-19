// SPDX-License-Identifier: Apache-2.0
//! Acts the plane refuses by a guard of §6.7, or at a seat whose places are held, through the built
//! program: each answered its own reason, with its rule and its details, never `not_built`. The
//! eleventh send at one instant is past the burst, the thirty-first within an hour past the rate,
//! each saying its line and the second its guard admits again, and another principal's take of a
//! seat a registration of a prefix holds finds it full.

use client::{Class, Failure};
use serde_json::json;
use wire::{Open, Problem, Reason};

use super::held::moved;
use super::running::{RULE, Running, act, dev, registration};

/// The owner's rule of `review`: any principal eligible, no lease, matched by prefix, a key's.
const REVIEW: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// The program in memory on its held clock, where the owner declared `agent` and ana registered.
fn started() -> Running {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    running
}

/// Ana's send `n` to a seat of its own, `agent/k<n>`, saying `work <n>`: each to another party, so
/// that only the guards on what one principal says count it.
fn send(running: &Running, n: usize) -> Result<wire::Receipt, Failure> {
    let send = format!(
        r#"{{"id":"s{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/k{n}"],"content":"work {n}"}}"#
    );
    running.client("ana").act(&dev(), &act(&send))
}

/// The problem a refused call answered, panicking where the call was not refused.
fn problem(answered: Result<wire::Receipt, Failure>) -> Problem {
    match answered.map_err(|failure| failure.class().clone()) {
        Err(Class::Refused(problem)) => *problem,
        other => panic!("not a refusal: {other:?}"),
    }
}

/// What a refused act's problem says, as a test compares it: its status, its reason, its rule,
/// its details, and whether its message and fix are its reason's.
fn said(problem: &Problem) -> (u16, Open<Reason>, Option<String>, serde_json::Value, bool) {
    let refusal = problem.refusal();
    let texts = match refusal.reason() {
        Open::Known(reason) => {
            refusal.message() == reason.message() && refusal.fix() == reason.fix()
        }
        Open::Unknown(..) => false,
    };
    (
        problem.status(),
        refusal.reason().clone(),
        problem.rule().map(|rule| rule.as_str().to_owned()),
        serde_json::to_value(refusal.details()).unwrap(),
        texts,
    )
}

/// The eleventh send of one principal at one instant is refused `burst`, by the guard `burst`.
///
/// Scenario: the built program on its held clock, where the owner declared `agent` and ana
/// registered; ana sends eleven tasks, each to a seat of its own, without the clock moving (§6.7:
/// the burst, ten a minute by default).
///
/// Expected behavior:
/// - the first ten are answered their receipts;
/// - the eleventh is refused `burst`, with the status 409 of a refusal, by the guard `burst`,
///   with the registry's message and fix of its reason;
/// - its details name the guard's line, `10/1m`, and, as `until`, the second a minute after the
///   ten, when the first of them leaves the window.
#[test]
fn the_eleventh_send_at_one_instant_is_refused_burst() {
    let running = started();
    let (status, now) = moved(&running, 0);
    assert_eq!(status, 200);
    let start = now.unwrap();

    let sent: Vec<bool> = (0..10).map(|n| send(&running, n).is_ok()).collect();
    let past = problem(send(&running, 10));

    assert_eq!(sent, [true; 10]);
    assert_eq!(
        said(&past),
        (
            409,
            Open::Known(Reason::Burst),
            Some("burst".to_owned()),
            json!({"line": "10/1m", "until": (start + 60).to_string()}),
            true
        )
    );
}

/// The thirty-first send of one principal within an hour is refused `rate`, by the guard `rate`,
/// with the burst set aside by sending ten a minute.
///
/// Scenario: the built program on its held clock, where the owner declared `agent` and ana
/// registered; ana sends ten tasks, each to a seat of its own, then the clock moves 61 seconds on,
/// three times over, so that thirty are sent within three minutes and the thirty-first a minute
/// after the last ten (§6.7: the rate, thirty an hour by default).
///
/// Expected behavior:
/// - the first thirty are answered their receipts;
/// - the thirty-first is refused `rate`, with the status 409, by the guard `rate`, with the
///   registry's message and fix of its reason;
/// - its details name the guard's line, `30/1h`, and, as `until`, the second an hour after the
///   first ten, when they leave the window.
#[test]
fn the_thirty_first_send_within_an_hour_is_refused_rate() {
    let running = started();
    let (status, now) = moved(&running, 0);
    assert_eq!(status, 200);
    let start = now.unwrap();

    let mut sent = Vec::new();
    for round in 0..3 {
        assert_eq!(moved(&running, start + 61 * round).0, 200);
        sent.extend(
            (0..10).map(|n| send(&running, 10 * usize::try_from(round).unwrap() + n).is_ok()),
        );
    }
    assert_eq!(moved(&running, start + 61 * 3).0, 200);
    let past = problem(send(&running, 30));

    assert_eq!(sent, [true; 30]);
    assert_eq!(
        said(&past),
        (
            409,
            Open::Known(Reason::Rate),
            Some("rate".to_owned()),
            json!({"line": "30/1h", "until": (start + 3_600).to_string()}),
            true
        )
    );
}

/// Another principal's take of a seat that a registration of a prefix holds is refused `full`,
/// naming the registration's principal as the seat's holder.
///
/// Scenario: the built program in memory, where the owner declared `agent` and `review`, whose
/// seats match by prefix and whose holds have no lease; the runtime takes `review/cases`; then
/// another runtime, `spare`, takes `review/cases` too (§3.3).
///
/// Expected behavior:
/// - the second take is refused `full`, with the status 409, by no rule, its `holders` naming
///   `runtime`, and the registry's message and fix of its reason.
#[test]
fn another_s_take_of_a_held_prefix_is_refused_full_naming_its_holder() {
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    let take =
        r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;
    running.client("runtime").act(&dev(), &act(take)).unwrap();

    let taken = problem(running.client("spare").act(&dev(), &act(take)));

    assert_eq!(
        said(&taken),
        (
            409,
            Open::Known(Reason::Full),
            None,
            json!({"holders": ["runtime"]}),
            true
        )
    );
}
