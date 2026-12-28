// SPDX-License-Identifier: Apache-2.0
//! A reply at the door of a registration that has since ended, through the built program (§8.4,
//! rule 2): it ends its bell and no task, and the task is rung again at the door that serves the key
//! now.

use serde_json::json;
use wire::{DoorState, MadeAs, Open, Position, Read, Seen, Signal, Text, Thing};

use super::super::drain::eventually;
use super::super::held::moved;
use super::super::running::{Running, act, dev};
use super::super::started::doctor::folder;
use super::given_back::second;
use super::reopened::{opened, rung, served};
use super::selected::Held;
use super::{sent, stands, take};

/// Whether the runtime comes to read its door on `hold` as unreached.
fn unreached(running: &Running, hold: &str) -> bool {
    let read = Read::new(
        MadeAs::Seat(Text::new("review/cases").unwrap()),
        Thing::Door(Text::new(hold).unwrap()),
    );
    let runtime = running.client("runtime");
    eventually(|| {
        matches!(
            runtime.read(&dev(), &read),
            Ok(Seen::Door(door)) if door.state == Open::Known(DoorState::Unreached)
        )
    })
}

/// How many entries `hand` on `task` the server says landed, once it has said so of `count`.
fn hands(running: &Running, task: &str, count: usize) -> usize {
    let on = format!(r#""task":"{task}""#);
    let landed = |text: &str| {
        (text.lines())
            .filter(|line| line.contains(r#""event":"act.landed""#))
            .filter(|line| line.contains(r#""act":"hand""#) && line.contains(&on))
            .count()
    };
    landed(&running.out_when(|text| landed(text) >= count))
}

/// A task whose bell at the former registration's door is still out is rung again at the door of the
/// runtime's next registration, though the former door then answers it `refused`.
///
/// Scenario: ana sends two tasks to one key; the runtime's door, whose wait is 300 seconds, is rung
/// the first and holds its reply; the runtime releases its registration, takes `review/cases` again
/// and opens another door, whose wait is 30, which is rung the first too and never answers. Once 31
/// seconds have passed and that door reads as unreached, the former door says `refused`; then the
/// held clock moves to 90.
///
/// Expected behavior:
/// - the former door's reply is recorded as a `hand`, the fourth on the first task after its two
///   bells and the one that ran out, and the first task then waits;
/// - the new door is rung the first task again.
#[test]
fn a_task_is_rung_again_at_the_new_door_after_a_late_refusal_at_the_former_one() {
    let (former, anew) = (Held::open(None), Held::open(None));
    let (running, hold) = served(&folder("late-refusal"));
    let start = moved(&running, 0).1.unwrap();
    opened(&running, &hold, &former, 1);
    let first = sent(&running, "a1", "k1");
    second(&running);
    let mut bells = vec![rung(&former)];
    let runtime = running.client("runtime");
    let release = json!({"id": "r2", "act": "release", "as": {"seat": "review/cases"},
        "declared": [["hold", hold]]});
    runtime.act(&dev(), &act(&release.to_string())).unwrap();
    let receipt = runtime.act(&dev(), &take("r3", None)).unwrap();
    let next = receipt.opened[0].fact.as_str();
    let opening = json!({"door": {"registration": next, "url": anew.url(), "wait": "30"}});
    let signal: Signal = serde_json::from_value(opening).unwrap();
    runtime.signal(&dev(), &signal).unwrap();
    bells.push(rung(&anew));
    moved(&running, start + 31);
    let ran_out = unreached(&running, next);

    former.answer("refused");
    let recorded = hands(&running, &first, 4);
    let waits = stands(&running, &first, Position::Waiting);
    moved(&running, start + 90);

    assert_eq!(bells, [Some(first.clone()), Some(first.clone())]);
    assert_eq!((ran_out, recorded, waits), (true, 4, true));
    assert_eq!(rung(&anew), Some(first));
}
