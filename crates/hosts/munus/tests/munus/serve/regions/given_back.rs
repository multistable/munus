// SPDX-License-Identifier: Apache-2.0
//! A task given back at a key its door was rung at for another, through the built program (§8.4,
//! rules 2 and 4): while that one's bell is out, `munus doctor` finds nothing late, since no pass
//! can ring it; once the door has said `gone` for that one, it is rung.

use std::path::Path;

use serde_json::{Value, json};
use wire::{Position, Signal};

use super::super::held::moved;
use super::super::running::{Running, act, dev};
use super::super::started::doctor::{check, doctor, folder};
use super::reopened::{opened, rung, served};
use super::selected::Held;
use super::{Door, sent, stands};

/// The runtime's act `verb` on `task`, made as the key `k1` it holds under its registration.
fn on(running: &Running, verb: &str, task: &str) {
    let line = json!({"id": verb, "act": verb, "as": {"seat": "review/cases/k1"},
        "declared": [["task", task]]});
    let runtime = running.client("runtime");
    runtime.act(&dev(), &act(&line.to_string())).unwrap();
}

/// Ana's second send to the key `k1`, which says something else than [`sent`]'s, and the task it
/// opened.
pub(super) fn second(running: &Running) -> String {
    let line = json!({"id": "a2", "act": "send", "as": {"seat": "agent/ana"},
        "declared": ["review/cases/k1"], "content": "another"});
    let ana = running.client("ana");
    let receipt = ana.act(&dev(), &act(&line.to_string())).unwrap();
    receipt.opened[0].fact.as_str().to_owned()
}

/// What `munus doctor` says of the courier once the held clock is each of `seconds` on: its
/// state each time.
fn courier(folder: &Path, running: &Running, seconds: &[u64]) -> Vec<(u64, Value)> {
    let start = moved(running, 0).1.unwrap();
    (seconds.iter())
        .map(|&on| {
            moved(running, start + on);
            let output = doctor(folder, running, &[]);
            (on, check(&output, "courier")["state"].clone())
        })
        .collect()
}

/// `munus doctor` finds the courier not behind while a task given back waits for the bell that is
/// out at its key.
///
/// Scenario: ana sends two tasks to one key; the runtime's door, whose wait is 300 seconds, is rung
/// the first, which the runtime takes, then the second, which it leaves unanswered; the runtime
/// gives the first back; `munus doctor` 60, 120 and 290 seconds on.
///
/// Expected behavior:
/// - its check `courier` is `ok` each time.
#[test]
fn doctor_finds_the_courier_not_behind_where_a_task_given_back_waits_for_a_bell() {
    let door = Held::open(None);
    let folder = folder("busy-key");
    let (running, hold) = served(&folder);
    opened(&running, &hold, &door, 3);
    let first = sent(&running, "a1", "k1");
    let mut bells = vec![rung(&door)];
    on(&running, "take", &first);
    let second = second(&running);
    bells.push(rung(&door));
    on(&running, "release", &first);

    let came = courier(&folder, &running, &[60, 120, 290]);

    assert_eq!(bells, [Some(first), Some(second)]);
    assert_eq!(came, [60, 120, 290].map(|on| (on, "ok".into())));
}

/// Where the door said `gone` at the key for another task, the one given back is rung there again.
///
/// Scenario: as above, but the door says `taken` for the first task and `gone` for the second, and
/// then the runtime gives the first back; the door says `taken` for it again.
///
/// Expected behavior:
/// - the door is rung the first task, the second and the first again, which is in hand again.
#[test]
fn a_task_given_back_at_a_key_the_door_said_gone_for_is_rung_again() {
    let mut door = Door::answering(|bell| match bell["task"].as_str() {
        Some("task-1") => "taken",
        _ => "gone",
    });
    let folder = folder("gone-key");
    let (running, hold) = served(&folder);
    let opening = json!({"door": {"registration": hold, "url": door.url()}});
    let signal: Signal = serde_json::from_value(opening).unwrap();
    running.client("runtime").signal(&dev(), &signal).unwrap();
    let first = sent(&running, "a1", "k1");
    let taken = stands(&running, &first, Position::Taken);
    let second = second(&running);
    let closed = stands(&running, &second, Position::Closed);
    on(&running, "release", &first);

    let rung = door.rung(3);

    assert_eq!((first.as_str(), taken, closed), ("task-1", true, true));
    assert_eq!(rung, [first.clone(), second, first.clone()]);
    assert!(stands(&running, &first, Position::Taken));
}
