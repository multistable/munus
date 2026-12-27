// SPDX-License-Identifier: Apache-2.0
//! A door opened again on its registration while its bells are out, through the built program (§8.4,
//! rules 2 and 4): the bells stay out, and how many more it is rung is by the hands at once it says
//! now. With more, a task that waits for its room is rung at once; with fewer, none is rung until
//! it has room, and `munus doctor` finds nothing late meanwhile.

use std::path::Path;

use serde_json::{Value, json};
use wire::Signal;

use super::super::held::moved;
use super::super::running::{RULE, Running, WITHIN, act, dev, registration};
use super::super::started::doctor::{check, doctor, folder};
use super::selected::Held;
use super::{REVIEW, sent, take};

/// Starts the built program serving `folder`'s `data` on the held clock, where the owner declares
/// `agent` and `review`, ana registers and the runtime takes `review/cases`; returns it, and the
/// runtime's registration.
pub(super) fn served(folder: &Path) -> (Running, String) {
    let words = ["--data", "data", "--port", "0", "--clock", "held"];
    let running = Running::start_in(folder, &words);
    for line in [RULE, REVIEW] {
        running.client("owner").act(&dev(), &act(line)).unwrap();
    }
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let receipt = running.client("runtime").act(&dev(), &take("r1", None));
    let hold = receipt.unwrap().opened[0].fact.as_str().to_owned();
    (running, hold)
}

/// The runtime opens `door` on its registration `hold`, with `at_once` hands at once and a wait of
/// 300 seconds.
pub(super) fn opened(running: &Running, hold: &str, door: &Held, at_once: u32) {
    let opening = json!({"door": {"registration": hold, "url": door.url(),
        "at_once": at_once.to_string(), "wait": "300"}});
    let signal: Signal = serde_json::from_value(opening).unwrap();
    running.client("runtime").signal(&dev(), &signal).unwrap();
}

/// The task the next bell `door` is rung is for; none where none comes.
pub(super) fn rung(door: &Held) -> Option<String> {
    let bell = door.next(WITHIN)?;
    bell["task"].as_str().map(ToOwned::to_owned)
}

/// A task that waits for a door's room is rung at once when the door is opened again with more.
///
/// Scenario: the runtime's door takes one hand at once and holds its bells unanswered; ana sends a
/// task to one key, and it is rung; the runtime opens the door again with two at once, and ana sends
/// a task to another key. The clock does not move.
///
/// Expected behavior:
/// - the door is rung the second task while it still holds the first.
#[test]
fn a_task_is_rung_at_once_at_a_door_opened_again_with_more_room() {
    let door = Held::open(None);
    let (running, hold) = served(&folder("more-room"));
    opened(&running, &hold, &door, 1);
    let first = sent(&running, "a1", "k1");
    let before = rung(&door);
    opened(&running, &hold, &door, 2);
    let second = sent(&running, "a2", "k2");

    assert_eq!([before, rung(&door)], [Some(first), Some(second)]);
}

/// `munus doctor` finds the courier not behind while a door opened again with fewer hands at once
/// has none to give: a task waits there for the door's room, and nothing is late.
///
/// Scenario: the runtime's door takes three hands at once and holds its bells unanswered; ana sends
/// a task to each of two keys, and both are rung; the runtime opens the door again with one at once,
/// and ana sends a task to a third key; the held clock moves 200 seconds on, within the bells' wait;
/// `munus doctor`.
///
/// Expected behavior:
/// - its check `courier` is `ok`, and it says the space is healthy.
#[test]
fn doctor_finds_the_courier_not_behind_at_a_door_opened_again_with_less_room() {
    let door = Held::open(None);
    let folder = folder("less-room");
    let (running, hold) = served(&folder);
    let start = moved(&running, 0).1.unwrap();
    opened(&running, &hold, &door, 3);
    let first = [("a1", "k1"), ("a2", "k2")].map(|(id, key)| sent(&running, id, key));
    let mut before = [rung(&door), rung(&door)];
    before.sort();
    opened(&running, &hold, &door, 1);
    sent(&running, "a3", "k3");
    moved(&running, start + 200);

    let output = doctor(&folder, &running, &[]);

    assert_eq!(before, first.map(Some));
    assert_eq!(check(&output, "courier")["state"], "ok", "{output}");
    let healthy = output.pointer("/result/doctor/healthy");
    assert_eq!(healthy, Some(&Value::Bool(true)), "{output}");
}
