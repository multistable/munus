// SPDX-License-Identifier: Apache-2.0
//! A wait on a seat that gives `first`: at most that many of the tasks that wait, those opened
//! first, in the order of their ids; no `more`, so that no `after` is its own; and, with no
//! `first`, all that wait.

use munus_machine::{Awaited, Case, Failed, Machine, Worded};
use serde_json::{Value, json};
use store::{Anchor, Beside, Ledger};

use crate::journey::spoken::reads::held::sent;
use crate::journey::spoken::reads::paged::{paged, tasks};
use crate::journey::spoken::who;
use crate::showing::landed;
use crate::space::{World, agent, answered, made, principal, send, take};

/// What bo's wait on his own seat, for no seconds, with `page`, the wait's `first` and `after`,
/// comes to through `world`.
fn waited(world: &World, page: &Value) -> Result<Value, Failed> {
    let mut read = json!({ "as": { "seat": "agent/bo" }, "of": { "seat": "agent/bo" } });
    for (key, value) in page.as_object().unwrap() {
        read[key] = value.clone();
    }
    let read = serde_json::from_value(read).unwrap();
    match answered(world.machine.waited(&who("bo"), &read, Some(0)))? {
        Awaited::Answered(waited) => Ok(serde_json::to_value(&waited).unwrap()),
        Awaited::Refused(refusal) => panic!("the wait was refused: {refusal:?}"),
    }
}

/// The tasks that wait in the answer `waited`, in its order.
fn waiting(waited: &Value) -> Vec<String> {
    (waited["seen"][0]["seat"]["waiting"]
        .as_array()
        .unwrap()
        .iter())
    .map(|task| task.as_str().unwrap().to_owned())
    .collect()
}

/// A wait on a seat holds at most `first` of what waits, and carries no `more` where it cut; one
/// that gives no `first` holds all.
///
/// Scenario: ana sent bo 150 tasks; he waits on his seat with `first` 100, and with none.
///
/// Expected behavior:
/// - with 100: `waiting`, the hundred opened first, in the order of their ids, no `more` beside
///   the answer or in the seat, which counts all 150 unattended;
/// - with none: all 150, in the order of their ids, and the answer holds its two members alone.
#[test]
fn a_wait_on_a_seat_holds_first_of_what_waits_and_carries_no_more() {
    let world = sent("waited-page", 150);
    let sorted = |to: usize| {
        let mut ids: Vec<String> = (1..=to).map(|nth| format!("task-{nth}")).collect();
        ids.sort();
        ids
    };

    let page = waited(&world, &json!({ "first": 100 })).unwrap();
    let whole = waited(&world, &json!({})).unwrap();

    assert_eq!(
        (&page["waited"], waiting(&page)),
        (&json!("waiting"), sorted(100))
    );
    assert_eq!(page["seen"][0]["seat"]["unattended"], "150");
    assert_eq!(
        (page.get("more"), page["seen"][0]["seat"].get("more")),
        (None, None)
    );
    let seen = json!({ "unattended": "150", "gated": "0", "waiting": sorted(150), "held": [] });
    let answer = json!({ "waited": "waiting", "seen": [{ "seat": seen }] });
    assert_eq!(whole.to_string(), answer.to_string());
}

/// The `more` that a read of bo's seat, made as bo, carries where its `waiting` was cut at `place`,
/// or, where `wait`, the one that a wait on that seat would carry, were it to carry any: the sum of
/// the call, FNV-1a of 64 bits, and the place.
fn made_for(wait: bool, place: u64) -> String {
    let bo = json!({ "seat": "agent/bo" });
    let sum = (json!([wait, bo, bo]).to_string().bytes())
        .fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("m{sum:016x}.w{place}")
}

/// Every `after` is refused to a wait on a seat, as `malformed`, in words that name it.
///
/// Scenario: ana sent bo three tasks; he waits on his seat with an `after`: a word; the `more` of
/// his read of the same seat, with a `first` beside it and with none; and a text made by hand for
/// that very wait, as the server makes the `more` of that read.
///
/// Expected behavior:
/// - the text made by hand for the read is the `more` the read carried, to the byte;
/// - each `after` is refused in the case of a form, worded `malformed`, its words naming `after`.
#[test]
fn every_after_is_refused_to_a_wait_on_a_seat() {
    let world = sent("waited-after", 3);
    let page = paged(&world, "seat", &json!({ "first": 1 })).unwrap();
    let more = page["more"].as_str().unwrap_or("none").to_owned();
    let place = more.rsplit_once(".w").unwrap().1.parse().unwrap();
    assert_eq!(made_for(false, place), more);

    for page in [
        json!({ "after": "task-1" }),
        json!({ "after": more }),
        json!({ "first": 1, "after": more }),
        json!({ "after": made_for(true, place) }),
        json!({ "first": 1, "after": made_for(true, place) }),
    ] {
        let Err(Failed::Refuses(refuses)) = waited(&world, &page) else {
            panic!("a wait took {page}");
        };
        assert_eq!(
            (refuses.case, refuses.worded),
            (Case::Form, Worded::Malformed)
        );
        assert!(refuses.words.contains("`after`"), "{}", refuses.words);
    }
}

/// Sends the task `nth` to bo as ana through `machine`.
fn sends<S: Ledger + Beside, A: Anchor>(machine: &Machine<S, A>, nth: usize) {
    let text = format!("the task {nth}");
    let act = made(
        "ana",
        Some(agent("ana")),
        &format!("sent-{nth}"),
        send(agent("bo"), &text),
    );
    landed(answered(machine.admit(
        &principal("ana"),
        &act,
        text.as_bytes(),
    )));
}

/// Where `first` cuts what waits at a seat, the wait keeps the tasks opened first, though two
/// servers of one store number the tasks they open apart.
///
/// Scenario: at one second, ana sends bo a task through one server, three through a second, then
/// two through the first, which opens `task-1`, `task-65`, `task-66`, `task-67`, `task-2` and
/// `task-3`, in that order; bo waits with `first` 2, takes what it gives, and waits again, three
/// times.
///
/// Expected behavior:
/// - he is given `task-1` and `task-65`, then `task-66` and `task-67`, then `task-2` and `task-3`.
#[test]
fn a_cut_keeps_the_tasks_opened_first_where_two_servers_number_them() {
    let mut world = sent("waited-two-servers", 0);
    let second = world.another();
    sends(&world.machine, 1);
    for nth in 2..=4 {
        sends(&second, nth);
    }
    for nth in 5..=6 {
        sends(&world.machine, nth);
    }

    let mut rounds = Vec::new();
    for _ in 0..3 {
        let given = waiting(&waited(&world, &json!({ "first": 2 })).unwrap());
        for task in &given {
            landed(world.act("bo", Some(agent("bo")), take(task)));
        }
        rounds.push(given);
    }

    assert_eq!(
        rounds,
        [
            ["task-1", "task-65"],
            ["task-66", "task-67"],
            ["task-2", "task-3"]
        ]
    );
}

/// Where as many tasks come to a seat as a wait gives, no task waits for ever behind later ones.
///
/// Scenario: twenty tasks wait at bo's seat; at each of six rounds twenty more come, and he takes
/// the twenty a wait with `first` 20 gives him.
///
/// Expected behavior:
/// - after the sixth, the twenty that came last wait, `task-121` to `task-140`, and no other.
#[test]
fn no_task_waits_behind_later_ones_where_a_wait_is_cut_each_time() {
    let mut world = sent("waited-rounds", 20);

    for round in 1..=6 {
        for nth in 1..=20 {
            sends(&world.machine, round * 20 + nth);
        }
        for task in waiting(&waited(&world, &json!({ "first": 20 })).unwrap()) {
            landed(world.act("bo", Some(agent("bo")), take(&task)));
        }
    }

    let left = paged(&world, "seat", &json!({})).unwrap();
    assert_eq!(left["waiting"], tasks(121, 140));
}
