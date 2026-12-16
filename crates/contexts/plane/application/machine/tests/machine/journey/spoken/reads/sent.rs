// SPDX-License-Identifier: Apache-2.0
//! The tasks a seat sent to another (`Speak::tasks_sent`): those its reader sent to the seat the
//! read names, and no other, each as a read of it shows it, with the name of its conversation and
//! when the question it waits on was asked; and what it is made as.

use munus_machine::{Acted, Failed, Speak, TasksSent};
use serde_json::json;
use wire::{Read, Seen, Text};

use super::super::{spoken, who};
use crate::space::{World, answered, lines};

/// The owner's rule of `agent`, which any principal may take a seat of.
const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// A space in which the owner declared `agent`, and ana, bo, cy and dee each took their seat.
fn world(place: &str) -> World {
    let world = World::new(place, lines());
    lands(&world, "owner", RULE);
    for who in ["ana", "bo", "cy", "dee"] {
        let take = json!({"id": "r1", "act": "take", "as": {"seat": format!("agent/{who}")}, "declared": [format!("agent/{who}")]});
        lands(&world, who, &take.to_string());
    }
    world
}

/// Makes the act `line` by `who` through the wire, which lands, and returns the first fact it
/// opened or said.
fn lands(world: &World, who: &str, line: &str) -> Option<String> {
    match spoken(world, who, line) {
        Ok(Acted::Receipt(receipt)) => {
            let receipt = serde_json::to_value(&receipt).unwrap();
            receipt["opened"][0]["fact"].as_str().map(str::to_owned)
        }
        other => panic!("{line}: {other:?}"),
    }
}

/// `by`'s send to `to` under `id`, with `pairs` declared beside the receiver, as the wire writes it.
fn says(by: &str, to: &str, id: &str, pairs: &serde_json::Value, text: &str) -> String {
    let mut declared = vec![json!(format!("agent/{to}"))];
    declared.extend(pairs.as_array().unwrap().iter().cloned());
    json!({"id": id, "act": "send", "as": {"seat": format!("agent/{by}")}, "declared": declared, "content": text}).to_string()
}

/// A read made as `agent/<by>` of `thing`, as the wire carries it.
fn read(by: &str, thing: &serde_json::Value) -> Read {
    serde_json::from_value(json!({"as": {"seat": format!("agent/{by}")}, "of": thing})).unwrap()
}

/// The tasks `by` sent to `agent/<to>`, as the machine reads them.
fn sent(world: &World, by: &str, to: &str) -> Result<TasksSent, Failed> {
    let of = json!({"seat": format!("agent/{to}")});
    answered(Speak::tasks_sent(&world.machine, &who(by), &read(by, &of)))
}

/// When each of `sent`'s tasks was opened, in its order.
fn opened_at(sent: &TasksSent) -> Vec<u64> {
    (sent.tasks.iter())
        .map(|sent| sent.task.opened_at.as_ref().map_or(0, |at| at.get()))
        .collect()
}

/// A seat's tasks to one receiver are read in one call: those it sent to that receiver, each as a
/// read of it shows it, and none it sent elsewhere, none another sent to the same receiver and none
/// sent to it.
///
/// Scenario: at 1, 2 and 3 ana sends bo a task each, at 4 she sends dee one; at 5 and 6 cy sends bo
/// two; at 7 bo sends ana one. Ana reads the tasks she sent to bo, and cy his.
///
/// Expected behavior:
/// - ana's are her three, opened at 1, 2 and 3, in the order of their ids, each equal to what her
///   read of it by id shows, but for its answer, which a read of it with its messages names;
/// - cy's are his two; and the revision they were read at is the head's.
#[test]
fn a_seat_s_tasks_to_one_receiver_are_read_in_one_call() {
    let world = world("sent-to-one");
    let mut opened = Vec::new();
    for (at, (by, to)) in [
        ("ana", "bo"),
        ("ana", "bo"),
        ("ana", "bo"),
        ("ana", "dee"),
        ("cy", "bo"),
        ("cy", "bo"),
        ("bo", "ana"),
    ]
    .into_iter()
    .enumerate()
    {
        world.at(at as u64 + 1);
        let line = says(
            by,
            to,
            &format!("s{at}"),
            &json!([]),
            &format!("hello {at}"),
        );
        opened.push(lands(&world, by, &line).unwrap());
    }

    let anas = sent(&world, "ana", "bo").unwrap();
    let cys = sent(&world, "cy", "bo").unwrap();

    assert_eq!(opened_at(&anas), [1, 2, 3]);
    assert_eq!(opened_at(&cys), [5, 6]);
    let by_id: Vec<_> = (opened.iter().take(3))
        .map(|task| {
            let seen = answered(Speak::viewed(
                &world.machine,
                &who("ana"),
                &read("ana", &json!({"task": task})),
            ))
            .unwrap();
            let Seen::Task(seen) = seen else {
                panic!("{task} reads as {seen:?}");
            };
            seen
        })
        .collect();
    let listed: Vec<_> = anas.tasks.iter().map(|sent| sent.task.clone()).collect();
    assert_eq!(listed, by_id);
    assert_eq!(anas.at, cys.at);
}

/// Each task read carries the name of its conversation and, where it waits on a question, when the
/// question was asked.
///
/// Scenario: at 1 ana sends bo `task-1` naming its conversation `trip`; at 2 she sends bo `task-2`
/// naming none; bo takes `task-2`, and at 10 asks her about it; at 20 she sends `task-3` about the
/// first message, in its thread.
///
/// Expected behavior:
/// - `task-1` is in `trip` and waits on nothing;
/// - `task-2` is in the thread of the message that opened it, and its question was asked at 10;
/// - `task-3` is in `message-1`'s thread.
#[test]
fn the_tasks_read_carry_their_context_and_question_time() {
    let world = world("sent-named");
    world.at(1);
    lands(
        &world,
        "ana",
        &says("ana", "bo", "a1", &json!([["context", "trip"]]), "one"),
    );
    world.at(2);
    lands(&world, "ana", &says("ana", "bo", "a2", &json!([]), "two"));
    let take =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#;
    lands(&world, "bo", take);
    world.at(10);
    let pairs = json!([["about", ["task", "task-2"]], ["reply_by", "60"]]);
    lands(&world, "bo", &says("bo", "ana", "b2", &pairs, "which?"));
    world.at(20);
    let pairs = json!([["about", ["message", "message-1"]]]);
    lands(&world, "ana", &says("ana", "bo", "a3", &pairs, "three"));

    let read = sent(&world, "ana", "bo").unwrap();
    let named: Vec<(Option<&str>, Option<u64>)> = (read.tasks.iter())
        .map(|sent| {
            let context = sent.context.as_ref().map(Text::as_str);
            (context, sent.asked_at.as_ref().map(|at| at.get()))
        })
        .collect();

    let opening = read.tasks[1].task.message.clone().unwrap();
    assert_eq!(
        named,
        [
            (Some("trip"), None),
            (Some(opening.as_str()), Some(10)),
            (Some("message-1"), None),
        ]
    );
}

/// The tasks sent are read as a seat, of a seat: made as the owner, or of a task, the read stops
/// as not built, and nothing is read.
///
/// Scenario: ana sends bo a task; the owner reads the tasks sent to bo; ana reads the tasks sent to
/// `task-1`.
///
/// Expected behavior: both stop as not built.
#[test]
fn the_tasks_sent_are_read_as_a_seat_of_a_seat() {
    let world = world("sent-made-as");
    lands(&world, "ana", &says("ana", "bo", "a1", &json!([]), "one"));
    let owner: Read =
        serde_json::from_value(json!({"as": "owner", "of": {"seat": "agent/bo"}})).unwrap();

    let as_owner = answered(Speak::tasks_sent(&world.machine, &who("owner"), &owner));
    let of_task = answered(Speak::tasks_sent(
        &world.machine,
        &who("ana"),
        &read("ana", &json!({"task": "task-1"})),
    ));

    assert!(matches!(as_owner, Err(Failed::NotBuilt(_))), "{as_owner:?}");
    assert!(matches!(of_task, Err(Failed::NotBuilt(_))), "{of_task:?}");
}
