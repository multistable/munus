// SPDX-License-Identifier: Apache-2.0
//! A task sent past its seat's cap through the built program: it waits gated, and the courier
//! starts it once a place is free, saying no failure on the way (§6.7; §8.2, step 7).

use serde_json::Value;
use wire::{MadeAs, Read, Text, Thing};

use super::held::moved;
use super::running::{RULE, Running, act, dev, registration};

/// Where `task` stands as di, its sender, reads it through the client of `running`.
fn position(running: &Running, task: &str) -> Value {
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/di").unwrap()),
        Thing::Task(Text::new(task).unwrap()),
    );
    let seen = running.client("di").read(&dev(), &read).unwrap();
    serde_json::to_value(seen).unwrap()["task"]["position"].clone()
}

/// The lines of `out` whose event is the courier's: a failure, or a fact a pass held.
fn couriers(out: &str) -> Vec<Value> {
    out.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| {
            line["event"]
                .as_str()
                .is_some_and(|event| event.starts_with("courier."))
        })
        .collect()
}

/// The twenty-first task at one seat waits gated at its cap, and the courier starts it once bo
/// completes one of the twenty, through the built program, the log saying no failure.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent`
/// and ana, cy, di and bo registered. Ana and cy each send bo ten messages, and di one, the
/// twenty-first unattended at bo's seat, `task-21`, past the seat's cap of 20. The clock is moved
/// on a second, which a pass of the courier answers; bo takes `task-1` and reports it complete;
/// the clock is moved on a second more. Then the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - `task-21` reads `gated` after the first move, and `waiting` after the second;
/// - both moves are answered 200, so a pass came after each;
/// - the log says nothing of the courier, no failure and no fact held, and the server exits 0.
#[test]
fn a_task_past_its_seat_s_cap_starts_at_the_courier_once_a_place_is_free() {
    let mut running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "cy", "di", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    for (who, sends) in [("ana", 10), ("cy", 10), ("di", 1)] {
        let client = running.client(who);
        for number in 0..sends {
            let send = format!(
                r#"{{"id":"{who}-{number}","act":"send","as":{{"seat":"agent/{who}"}},"declared":["agent/bo"],"content":"{who} {number}"}}"#
            );
            client.act(&dev(), &act(&send)).unwrap();
        }
    }
    let (first, now) = moved(&running, 0);
    let now = now.unwrap();
    let gated = moved(&running, now + 1).0;
    let before = position(&running, "task-21");
    let bo = running.client("bo");
    let take =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let done = r#"{"id":"b2","act":"report","as":{"seat":"agent/bo"},"declared":["completion",["task","task-1"]]}"#;
    bo.act(&dev(), &act(take)).unwrap();
    bo.act(&dev(), &act(done)).unwrap();
    let started = moved(&running, now + 2).0;
    let after = position(&running, "task-21");
    let status = running.signalled("TERM");
    let out = running.out_once(|_| false);

    assert_eq!((first, gated, started), (200, 200, 200));
    assert_eq!((before, after), ("gated".into(), "waiting".into()));
    assert_eq!(couriers(&out), Vec::<Value>::new(), "{out}");
    assert_eq!(status.and_then(|status| status.code()), Some(0));
}
