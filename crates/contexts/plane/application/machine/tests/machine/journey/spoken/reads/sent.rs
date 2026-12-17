// SPDX-License-Identifier: Apache-2.0
//! The tasks a seat sent to another (`Speak::tasks_sent`): those its reader sent to the seat the
//! read names, and no other, each as a read of it shows it, with the name of its conversation and
//! when the question it waits on was asked; and what it is made as.

use munus_machine::{Acted, Failed, Naming, Speak, TasksSent};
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
    answered(Speak::tasks_sent(
        &world.machine,
        &who(by),
        &read(by, &of),
        Naming::Conversations,
    ))
}

/// When each of `sent`'s tasks was opened, in its order.
fn opened_at(sent: &TasksSent) -> Vec<u64> {
    (sent.tasks.iter())
        .map(|sent| sent.task.opened_at.as_ref().map_or(0, wire::Natural::get))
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
/// - ana's are her three, by their ids, opened at 1, 2 and 3, in the order of their ids, each equal to what her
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

    let named: Vec<&str> = anas.tasks.iter().map(|sent| sent.id.as_str()).collect();
    assert_eq!(
        named,
        opened[..3].iter().map(String::as_str).collect::<Vec<_>>()
    );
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
            (context, sent.asked_at.as_ref().map(wire::Natural::get))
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
/// Expected behavior:
/// - both stop as not built.
#[test]
fn the_tasks_sent_are_read_as_a_seat_of_a_seat() {
    let world = world("sent-made-as");
    lands(&world, "ana", &says("ana", "bo", "a1", &json!([]), "one"));
    let owner: Read =
        serde_json::from_value(json!({"as": "owner", "of": {"seat": "agent/bo"}})).unwrap();

    let as_owner = answered(Speak::tasks_sent(
        &world.machine,
        &who("owner"),
        &owner,
        Naming::Conversations,
    ));
    let of_task = answered(Speak::tasks_sent(
        &world.machine,
        &who("ana"),
        &read("ana", &json!({"task": "task-1"})),
        Naming::Conversations,
    ));

    assert!(matches!(as_owner, Err(Failed::NotBuilt(_))), "{as_owner:?}");
    assert!(matches!(of_task, Err(Failed::NotBuilt(_))), "{of_task:?}");
}

/// Several tasks are read with their messages as one read of each would read it, side by side.
///
/// Scenario: ana sends bo three tasks and cy sends bo one; bo takes and answers ana's first, asks
/// her about her second, which she replies to twice; ana reads her three, cy's and an id that
/// names nothing with their newest message, then with their newest ten.
///
/// Expected behavior:
/// - each of her three is what a read of it alone with its messages gives, at both lengths;
/// - cy's task and the id that names nothing read as none, in their places.
#[test]
fn several_tasks_with_their_messages_read_as_one_each() {
    let world = world("sent-several");
    for (n, by) in ["ana", "ana", "ana", "cy"].into_iter().enumerate() {
        let line = says(by, "bo", &format!("s{n}"), &json!([]), &format!("task {n}"));
        lands(&world, by, &line);
    }
    let take = |task: &str, id: &str| {
        format!(
            r#"{{"id":"{id}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
        )
    };
    lands(&world, "bo", &take("task-1", "b1"));
    let answer = r#"{"id":"b2","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"done"}"#;
    lands(&world, "bo", answer);
    lands(&world, "bo", &take("task-2", "b3"));
    let about = json!([["about", ["task", "task-2"]]]);
    lands(&world, "bo", &says("bo", "ana", "b4", &about, "which?"));
    lands(&world, "ana", &says("ana", "bo", "a5", &about, "this"));
    lands(&world, "ana", &says("ana", "bo", "a6", &about, "and that"));
    let ids: Vec<Text> = ["task-1", "task-2", "task-3", "task-4", "task-99"]
        .map(|id| Text::new(id).unwrap())
        .into();
    let as_ana = read("ana", &json!({"seat": "agent/bo"}));

    for newest in [1, 10] {
        let several = answered(Speak::tasks_with_messages(
            &world.machine,
            &who("ana"),
            &as_ana,
            (&ids, newest),
        ))
        .unwrap();
        let one_each: Vec<_> = (ids.iter())
            .map(|id| {
                let one = read("ana", &json!({"task": id.as_str()}));
                answered(Speak::task_with_messages(
                    &world.machine,
                    &who("ana"),
                    &one,
                    newest,
                ))
                .unwrap()
            })
            .collect();

        assert_eq!(several, one_each, "{newest}");
        assert!(several[..3].iter().all(Option::is_some), "{newest}");
        assert_eq!((&several[3], &several[4]), (&None, &None), "{newest}");
    }
}

/// Brings `world` to the tasks of [`the_tasks_sent_are_those_a_read_of_each_shows`]'s scenario,
/// and returns how many tasks it opened.
fn brought(world: &World) -> usize {
    let mut sends: Vec<(&str, &str, serde_json::Value)> =
        (0..7).map(|_| ("ana", "bo", json!([]))).collect();
    sends[4].2 = json!([["deadline", "100"]]);
    sends.extend([
        ("ana", "dee", json!([])),
        ("cy", "bo", json!([])),
        ("bo", "ana", json!([])),
        ("cy", "bo", json!([])),
    ]);
    for (n, (by, to, pairs)) in sends.iter().enumerate() {
        let line = says(by, to, &format!("s{n}"), pairs, &format!("hello {n}"));
        lands(world, by, &line);
    }
    let on = |by: &str, act: &str, task: &str, more: &str| {
        format!(
            r#"{{"id":"{act}-{task}","act":"{act}","as":{{"seat":"agent/{by}"}},"declared":[["task","{task}"]]{more}}}"#
        )
    };
    for task in ["task-2", "task-3", "task-6", "task-7"] {
        lands(world, "bo", &on("bo", "take", task, ""));
    }
    lands(
        world,
        "bo",
        &on("bo", "answer", "task-3", r#","content":"done""#),
    );
    let about = json!([["about", ["task", "task-6"]], ["reply_by", "10000"]]);
    lands(world, "bo", &says("bo", "ana", "ask-6", &about, "which?"));
    lands(world, "bo", &on("bo", "release", "task-7", ""));
    lands(world, "ana", &on("ana", "cancel", "task-4", ""));
    lands(world, "dee", &on("dee", "take", "task-8", ""));
    world.at(200);
    world.react().unwrap();
    sends.len()
}

/// Where each of ana's tasks at bo stands, read by id, from the first: its position and ending.
const STANDING: [[Option<&str>; 2]; 7] = [
    [Some("waiting"), None],
    [Some("taken"), None],
    [Some("closed"), Some("completed")],
    [Some("closed"), Some("canceled")],
    [Some("closed"), Some("expired")],
    [Some("input_required"), None],
    [Some("waiting"), None],
];

/// The position and ending of each of `tasks`, as ana's read of it by id shows it.
fn standing(world: &World, tasks: &[String]) -> Vec<serde_json::Value> {
    (tasks.iter())
        .map(|task| {
            let one = read("ana", &json!({"task": task}));
            let Ok(Seen::Task(seen)) = answered(Speak::viewed(&world.machine, &who("ana"), &one))
            else {
                panic!("{task}");
            };
            let seen = serde_json::to_value(&seen).unwrap();
            json!([seen["position"], seen["ending"]])
        })
        .collect()
}

/// The tasks sent are those a read of each task by id shows its reader among the tasks it sent to
/// that seat, and none else, at every position and ending: the read keeps a task by its sender and
/// receiver and asks the kernel of the reader once, which holds only while the kernel shows a seat
/// every task it sent. A rule the kernel gains that hides a sender's own task, open or ended, fails
/// this test, before a list shows one.
///
/// Scenario: ana sends bo seven tasks, one with a deadline of 100; bo leaves the first, takes the
/// second, answers the third, asks her about the sixth and gives back the seventh; she cancels the
/// fourth; the courier passes at 200, past the fifth's deadline. Ana sends dee one, which dee
/// takes; cy sends bo two; bo sends ana one. Then ana, cy and bo each read the tasks they sent to bo
/// and to dee; and `eve`, a principal that holds no seat, reads as ana.
///
/// Expected behavior:
/// - for each reader and receiver, the ids read are exactly those of the space's tasks that a read
///   of each by id, as that reader, shows sent by its seat to that receiver;
/// - a read of each by id shows ana her seven at bo, waiting, taken, answered, canceled, expired,
///   asked and given back, by their ids; her one at dee; cy his two;
/// - eve's read finds none, as her read of each by id shows her none.
#[test]
fn the_tasks_sent_are_those_a_read_of_each_shows() {
    let world = world("sent-agrees");
    let count = brought(&world);
    let tasks: Vec<String> = (1..=count).map(|n| format!("task-{n}")).collect();
    let mut shown_to_each = Vec::new();

    for (by, seat) in [("ana", "ana"), ("cy", "cy"), ("bo", "bo"), ("eve", "ana")] {
        for to in ["bo", "dee"] {
            let of = json!({"seat": format!("agent/{to}")});
            let sent_read = answered(Speak::tasks_sent(
                &world.machine,
                &who(by),
                &read(seat, &of),
                Naming::Nothing,
            ));
            let mut listed: Vec<String> = (sent_read.unwrap().tasks.iter())
                .map(|sent| sent.id.as_str().to_owned())
                .collect();
            listed.sort_by_key(String::len);
            let shown: Vec<String> = (tasks.iter())
                .filter(|task| {
                    let one = read(seat, &json!({"task": task}));
                    let seen = answered(Speak::viewed(&world.machine, &who(by), &one));
                    matches!(seen, Ok(Seen::Task(seen))
                        if seen.from.as_ref().map(Text::as_str) == Some(&format!("agent/{seat}"))
                            && seen.to.as_ref().map(Text::as_str) == Some(&format!("agent/{to}")))
                })
                .cloned()
                .collect();
            assert_eq!(listed, shown, "{by} as {seat} to {to}");
            shown_to_each.push(shown);
        }
    }
    let named = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let anas = named(&[
        "task-1", "task-2", "task-3", "task-4", "task-5", "task-6", "task-7",
    ]);
    assert_eq!(shown_to_each[0], anas);
    assert_eq!(shown_to_each[1], named(&["task-8"]));
    assert_eq!(shown_to_each[2], named(&["task-9", "task-11"]));
    assert!(shown_to_each[6..].iter().all(Vec::is_empty));
    assert_eq!(standing(&world, &anas), STANDING.map(|pair| json!(pair)));
}

/// The tasks sent are read by the start of their ids among the facts that name the reader, and
/// never by a read of the reader's whole party, which holds its messages and holds besides.
///
/// Scenario: ana sends bo three tasks, and reads the tasks she sent to bo, naming their
/// conversations.
///
/// Expected behavior:
/// - her three are read, and no read of a whole party is made for them.
#[test]
fn the_tasks_sent_are_read_without_a_whole_party() {
    let world = world("sent-no-party");
    for n in 0..3 {
        let line = says(
            "ana",
            "bo",
            &format!("s{n}"),
            &json!([]),
            &format!("hello {n}"),
        );
        lands(&world, "ana", &line);
    }
    let before = world.machine.store().whole_parties_read();

    let read = sent(&world, "ana", "bo").unwrap();

    let whole = world.machine.store().whole_parties_read() - before;
    assert_eq!((read.tasks.len(), whole), (3, 0));
}
