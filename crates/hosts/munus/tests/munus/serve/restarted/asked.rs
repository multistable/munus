// SPDX-License-Identifier: Apache-2.0
//! A question and its reply between two sessions of the built program, killed and started again
//! between them: one task from start to end, on the embedded store here, and on Postgres in
//! `postgres/asked.rs`.

use client::Client;
use serde_json::{Value, json};
use wire::{MadeAs, Read, Signal, Text, Thing};

use super::super::missing;
use super::super::running::{RULE, Running, act, dev, registration};

/// The first fact `client`'s act of the wire's `line` opened or said, its kind and its id.
pub fn said(client: &Client, line: &Value) -> (String, String) {
    let receipt = client.act(&dev(), &act(&line.to_string())).unwrap();
    let opened = serde_json::to_value(&receipt.opened[0]).unwrap();
    let text = |key: &str| opened[key].as_str().unwrap().to_owned();
    (text("kind"), text("fact"))
}

/// What `who`, as its own seat, reads of `thing`, under the kind it is of.
pub fn read(client: &Client, who: &str, kind: &str, thing: Thing) -> Value {
    let made_as = MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap());
    let seen = client.read(&dev(), &Read::new(made_as, thing)).unwrap();
    serde_json::to_value(&seen).unwrap()[kind].clone()
}

/// `who`'s send to `to` of `content` under `id`, stating `pairs`, as the wire writes it.
pub fn send(who: &str, to: &str, id: &str, pairs: &[Value], content: &str) -> Value {
    let mut declared = vec![json!(format!("agent/{to}"))];
    declared.extend_from_slice(pairs);
    let seat = json!({ "seat": format!("agent/{who}") });
    json!({"id": id, "act": "send", "as": seat, "declared": declared, "content": content})
}

/// Plays the journey on the servers `start` starts, the second once the first is killed, as one
/// store's: bo asks ana about the task she sent him; the program is killed and started again; bo,
/// who lost his answer, asks again under the same id; ana reads the task and the question, and
/// replies; bo pulls the task, reads what joined it last, and answers; and ana reads the task.
/// Returns what each of them read.
pub fn one_task_from_start_to_end(start: impl Fn() -> Running) -> Value {
    let mut first = start();
    assert!(first.ready().is_some(), "{}", first.err());
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let (ana, bo) = (first.client("ana"), first.client("bo"));
    let (_, task) = said(&ana, &send("ana", "bo", "a1", &[], "what is 10+1?"));
    let on = |text: &str| Thing::Task(Text::new(text).unwrap());
    let of_task = json!([["task", task]]);
    let holds = json!({"id": "b1", "act": "take", "as": {"seat": "agent/bo"}, "declared": of_task});
    said(&bo, &holds);
    let opened = read(&ana, "ana", "task", on(&task))["opened_at"].clone();
    let due = opened.as_str().unwrap().parse::<u64>().unwrap() + 3_600;
    let pairs = [
        json!(["about", ["task", task]]),
        json!(["reply_by", due.to_string()]),
    ];
    let question = send("bo", "ana", "b2", &pairs, "in which base?");
    let asked = said(&bo, &question);
    first.killed();

    let second = start();
    assert!(second.ready().is_some(), "{}", second.err());
    let (ana, bo) = (second.client("ana"), second.client("bo"));
    let again = said(&bo, &question);
    let waits = read(&ana, "ana", "task", on(&task));
    let message = |id: &str| Thing::Message(Text::new(id).unwrap());
    let heard = read(&ana, "ana", "message", message(&asked.1));
    let reply = said(&ana, &send("ana", "bo", "a2", &pairs[..1], "ten"));
    let pull = json!({"pull": {"as": {"seat": "agent/bo"}, "turn": "u1", "tasks": [task]}});
    let pull: Signal = serde_json::from_value(pull).unwrap();
    let pulled = serde_json::to_value(bo.signal(&dev(), &pull).unwrap()).unwrap();
    let shown = &pulled["pull"]["shown"][0];
    let last = shown["joined_messages"][1].as_str().unwrap();
    let told = read(&bo, "bo", "message", message(last));
    let answer = json!({"id": "b3", "act": "answer", "as": {"seat": "agent/bo"},
        "declared": of_task, "content": "11"});
    bo.act(&dev(), &act(&answer.to_string())).unwrap();
    let ended = read(&ana, "ana", "task", on(&task));

    json!({
        "question": [asked.0, heard["text"], again == asked],
        "waits": [waits["position"], waits["reply_by"] == json!(due.to_string())],
        "joined": [waits["joined_messages"] == json!([asked.1]),
            shown["joined_messages"] == json!([asked.1, reply.1])],
        "reply": [told["text"], told["author"]],
        "ended": [ended["position"], ended["detail"],
            ended["joined_messages"].as_array().map(Vec::len)],
    })
}

/// What the journey [`one_task_from_start_to_end`] comes to: one question, sent twice and said once;
/// a task that waits for it alone, until the hour is over; a pull that names it and the reply; and
/// the task answered, with three messages joined.
pub fn one_task() -> Value {
    json!({
        "question": ["message", "in which base?", true],
        "waits": ["input_required", true],
        "joined": [true, true],
        "reply": ["ten", "agent/ana"],
        "ended": ["closed", "answer", 3],
    })
}

/// A question, its reply and the answer are one task, and the question one message, though the
/// program was killed after the question and started again, its store a directory's.
///
/// Scenario: the built program on a directory of the test's own where nothing is, killed as a crash
/// would end it and started again on the same directory, at another port, and the journey
/// [`one_task_from_start_to_end`] tells, through the client (§4.3, §5, §8.1, step 2).
///
/// Expected behavior:
/// - the question sent again after the kill is answered as before it, with the same message;
/// - the task then waits for ana, to be replied to within the hour, with the one question joined;
/// - bo's pull names the question and the reply, which reads `ten`, said by ana;
/// - his answer ends the one task, which three messages joined.
#[test]
fn a_question_and_its_reply_are_one_task_across_a_kill() {
    let data = missing("munus-asked");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];

    let read = one_task_from_start_to_end(|| Running::start(&words));

    assert_eq!(read, one_task());
}
