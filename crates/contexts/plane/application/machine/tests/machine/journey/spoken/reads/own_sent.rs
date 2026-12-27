// SPDX-License-Identifier: Apache-2.0
//! What a read of a seat says it sent that is still open (`sent`): each such task in the order they
//! were opened, whatever their ids, a page at a time where the read asks for one; and a wait on a
//! seat, which says nothing of it.

use munus_machine::{Admission, Awaited, BLOCK, Case, Failed, Worded};
use serde_json::{Value, json};

use super::held;
use crate::journey::spoken::who;
use crate::showing::landed;
use crate::space::{World, agent, answered, made, principal, send, take};

/// What `by` reads of its own seat with `page`, the read's `first` and `after`.
fn own_seat(world: &World, by: &str, page: &Value) -> Result<Value, Failed> {
    let seat = format!("agent/{by}");
    let mut read = json!({ "as": { "seat": seat }, "of": { "seat": seat } });
    for (key, value) in page.as_object().unwrap() {
        read[key] = value.clone();
    }
    let read = serde_json::from_value(read).unwrap();
    let seen = answered(world.machine.viewed(&who(by), &read))?.unwrap();
    Ok(serde_json::to_value(&seen).unwrap()["seat"].take())
}

/// The ids of the tasks `page` names in its `sent`.
fn ids(page: &Value) -> Vec<&str> {
    let sent = page["sent"].as_array().unwrap().iter();
    sent.map(|task| task["id"].as_str().unwrap()).collect()
}

/// The space where ana sent bo three tasks in one second, the second of them through another machine
/// on the same store, whose ids begin past the first machine's: `task-1`, then `task-65`, then
/// `task-2`.
fn by_two_machines(name: &str) -> World {
    let mut world = held::sent(name, 1);
    let other = made(
        "ana",
        Some(agent("ana")),
        "elsewhere",
        send(agent("bo"), "by another machine"),
    );
    let sent = answered((world.another()).admit(&principal("ana"), &other, b"content"));
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "the last")));
    world
}

/// A read of a seat names each open task the seat sent, in the order they were opened, with the seat
/// it is addressed to, where it stands and when it was opened; one that ended is not named, and
/// neither is one the seat was sent.
///
/// Scenario: ana sent bo ten tasks in one second; bo took `task-2`, and took and answered `task-3`;
/// each reads their own seat.
///
/// Expected behavior:
/// - ana's names nine: `task-1`, `task-2`, then `task-4` to `task-10`, the tenth last;
/// - its first is to `agent/bo`, `waiting` and opened at 0, and its second is `taken`;
/// - bo's names none.
#[test]
fn a_seat_read_names_the_open_tasks_it_sent_in_the_order_they_were_opened() {
    let mut world = held::sent("own-sent", 10);
    for task in ["task-2", "task-3"] {
        landed(world.act("bo", Some(agent("bo")), take(task)));
    }
    held::made(&world, "bo", "b1", "answer", r#"["task","task-3"]"#);

    let ana = own_seat(&world, "ana", &json!({})).unwrap();
    let bo = own_seat(&world, "bo", &json!({})).unwrap();

    let open: Vec<String> = ([1, 2].into_iter().chain(4..=10))
        .map(|nth| format!("task-{nth}"))
        .collect();
    assert_eq!(ids(&ana), open);
    assert_eq!(
        ana["sent"][0],
        json!({ "id": "task-1", "to": "agent/bo", "position": "waiting", "opened_at": "0" })
    );
    assert_eq!(ana["sent"][1]["position"], "taken");
    assert_eq!(bo["sent"], json!([]));
}

/// What a seat sent is read a page at a time in the order it was opened, each task once, where
/// that is not the order of the ids.
///
/// Scenario: two machines on one store make their ids in blocks apart; ana sent bo three tasks in
/// one second, by the one machine, the other, and the first again; she reads her seat whole, then
/// with `first` 1, on to the end.
///
/// Expected behavior:
/// - whole, it names `task-1`, the first id of the other machine's block, then `task-2`, and carries
///   no `more`;
/// - the pages name one each, and joined they are the whole;
/// - the last carries no `more`.
#[test]
fn what_a_seat_sent_is_read_a_page_at_a_time_in_the_order_opened_whatever_the_ids() {
    let world = by_two_machines("own-sent-paged");

    let whole = own_seat(&world, "ana", &json!({})).unwrap();
    let mut pages = vec![own_seat(&world, "ana", &json!({ "first": 1 })).unwrap()];
    while let Some(more) = pages.last().unwrap().get("more").cloned() {
        pages.push(own_seat(&world, "ana", &json!({ "first": 1, "after": more })).unwrap());
    }

    let elsewhere = format!("task-{}", BLOCK + 1);
    assert_eq!(ids(&whole), ["task-1", elsewhere.as_str(), "task-2"]);
    assert_eq!(whole.get("more"), None);
    let each_page: Vec<Vec<&str>> = pages.iter().map(ids).collect();
    assert_eq!(each_page, [["task-1"], [elsewhere.as_str()], ["task-2"]]);
}

/// An `after` that is not, to the byte, a `more` of the read is refused, where its place in `sent` is
/// written another way too.
///
/// Scenario: ana sent bo three tasks, and read her seat with `first` 1; she reads on from its `more`
/// with its last number gone, with one number more, and with a zero before its last number.
///
/// Expected behavior:
/// - each is refused in the case of a form, worded `malformed`, its words naming `after`.
#[test]
fn an_after_whose_place_in_sent_is_written_another_way_is_refused() {
    let world = by_two_machines("own-sent-after");
    let page = own_seat(&world, "ana", &json!({ "first": 1 })).unwrap();
    let more = page["more"].as_str().unwrap();
    let (short, last) = more.rsplit_once('-').unwrap();

    for after in [
        short.to_owned(),
        format!("{more}-1"),
        format!("{short}-0{last}"),
    ] {
        let read = own_seat(&world, "ana", &json!({ "first": 1, "after": after }));
        let Err(Failed::Refuses(refuses)) = read else {
            panic!("{after}: {read:?}");
        };
        let form = (Case::Form, Worded::Malformed);
        assert_eq!((refuses.case, refuses.worded), form, "{after}");
        assert!(refuses.words.contains("`after`"), "{after}");
    }
}

/// A wait on a seat says nothing of what the seat sent: the field is left out, and not empty.
///
/// Scenario: ana sent bo one task, which is open; she waits on her own seat for no time, where
/// nothing waits.
///
/// Expected behavior:
/// - the answer is `not_ended`, and the seat it holds has no `sent`.
#[test]
fn a_wait_on_a_seat_leaves_out_what_it_sent() {
    let world = held::sent("own-sent-waited", 1);
    let read = json!({ "as": { "seat": "agent/ana" }, "of": { "seat": "agent/ana" } });
    let read = serde_json::from_value(read).unwrap();

    let waited = answered(world.machine.waited(&who("ana"), &read, Some(0))).unwrap();

    let Awaited::Answered(waited) = waited else {
        panic!("{waited:?}");
    };
    let seat = json!({ "unattended": "0", "gated": "0", "waiting": [], "held": [] });
    assert_eq!(
        serde_json::to_value(&waited).unwrap(),
        json!({ "waited": "not_ended", "seen": [{ "seat": seat }] })
    );
}
