// SPDX-License-Identifier: Apache-2.0
//! A wake's call through the built program (§8.4, rule 7): the runtime's card says what runs at
//! its door may be woken, ana's send asks for a wake at its seat, and the plane calls the door on
//! this machine beside the bell it rings for the task; the door answers the call `ok`.

use serde_json::Value;
use wire::Signal;

use super::super::running::{RULE, Running, act, dev, registration};
use super::{Door, REVIEW};

/// The runtime's take of `review/cases`, its registration over every key under it.
const TAKE: &str =
    r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;

/// Ana's send to `review/cases` itself, asking for a wake there.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["review/cases"],"content":"wake up","wake":true}"#;

/// The reply a door that may be woken gives each call: `ok` to a wake's call, `taken` to a bell.
fn reply(came: &Value) -> &'static str {
    if came.get("wake").is_some() {
        "ok"
    } else {
        "taken"
    }
}

/// A wake that a send asks for, where the runtime's card says it may be woken, is granted on the
/// send's receipt, and called at the runtime's door on this machine, beside the bell for the task;
/// the call names the wake, its address and its attempt, and carries nothing that was said.
///
/// Scenario: the built program in memory, whose development settings let a call reach
/// `127.0.0.1`; a door there that answers a bell `taken` and a wake's call `ok`. The owner
/// declares `agent` and `review`, whose seats match by prefix; ana registers; the runtime takes
/// `review/cases`, says on its card that what runs there may be woken, and opens its door; ana
/// sends a task to `review/cases` asking for a wake (§8.4, rule 7).
///
/// Expected behavior:
/// - the receipt says the wake was granted, with no reason;
/// - the door is rung once for the task and called once for its wake;
/// - the call names the task as the wake, `review/cases` as its address and attempt 1, and holds
///   those and the time by which its answer counts alone, in the order the wire writes them.
#[test]
fn a_wake_a_send_asks_for_is_called_at_a_door_on_this_machine_which_answers_ok() {
    let door = Door::answering(reply);
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    let runtime = running.client("runtime");
    let receipt = runtime.act(&dev(), &act(TAKE)).unwrap();
    let hold = receipt.opened[0].fact.as_str().to_owned();
    let url = door.url();
    for line in [
        format!(r#"{{"card":{{"registration":"{hold}","wakeable":true}}}}"#),
        format!(r#"{{"door":{{"registration":"{hold}","url":"{url}"}}}}"#),
    ] {
        let signal: Signal = serde_json::from_str(&line).unwrap();
        runtime.signal(&dev(), &signal).unwrap();
    }

    let sent = running.client("ana").act(&dev(), &act(SEND)).unwrap();
    let came: Vec<Value> = (0..2).filter_map(|_| door.next()).collect();

    let task = sent.opened[0].fact.as_str();
    let (calls, bells): (Vec<&Value>, Vec<&Value>) =
        came.iter().partition(|body| body.get("wake").is_some());
    let wake = sent.wake.as_ref().map(serde_json::to_string).transpose();
    assert_eq!(wake.unwrap().as_deref(), Some(r#"{"decision":"granted"}"#));
    assert_eq!((calls.len(), bells.len()), (1, 1), "{came:?}");
    let call = calls[0];
    assert_eq!(
        (&call["wake"], &call["address"], &call["attempt"]),
        (
            &Value::from(task),
            &Value::from("review/cases"),
            &Value::from("1")
        )
    );
    let named: Vec<&str> = (call.as_object().into_iter())
        .flat_map(|fields| fields.keys().map(String::as_str))
        .collect();
    assert_eq!(named, ["wake", "address", "attempt", "counts_until"]);
}

/// A message that a task's holder says on it to its sender, asking for a wake, is granted one at
/// the sender's seat, and the plane calls the sender's door, naming the message.
///
/// Scenario: as above, with a door that answers a bell `taken` and a wake's call `ok`; ana's card
/// says too that what runs at her door may be woken, and she opens a door there. ana sends a task
/// to `review/cases` asking no wake; the runtime takes it at its door, and says on it to ana,
/// asking for a wake (§4.3; §8.4, rule 7).
///
/// Expected behavior:
/// - the message's receipt names the message, and says the wake was granted;
/// - after the task's bell, ana's door is called once for the message's wake: the call names the
///   message as the wake, `agent/ana` as its address and attempt 1.
#[test]
fn a_holder_s_message_asking_a_wake_is_called_at_its_sender_s_door_naming_the_message() {
    let door = Door::answering(reply);
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    let ana = running.client("ana");
    let registered = ana.act(&dev(), &registration("ana")).unwrap();
    let runtime = running.client("runtime");
    let receipt = runtime.act(&dev(), &act(TAKE)).unwrap();
    let url = door.url();
    for (client, hold) in [(&runtime, &receipt), (&ana, &registered)] {
        let hold = hold.opened[0].fact.as_str().to_owned();
        for line in [
            format!(r#"{{"card":{{"registration":"{hold}","wakeable":true}}}}"#),
            format!(r#"{{"door":{{"registration":"{hold}","url":"{url}"}}}}"#),
        ] {
            let signal: Signal = serde_json::from_str(&line).unwrap();
            client.signal(&dev(), &signal).unwrap();
        }
    }

    let quiet = r#"{"id":"a2","act":"send","as":{"seat":"agent/ana"},"declared":["review/cases"],"content":"what is 10+1?"}"#;
    let sent = ana.act(&dev(), &act(quiet)).unwrap();
    let task = sent.opened[0].fact.as_str().to_owned();
    let bell = door.next();
    let said = format!(
        r#"{{"id":"r2","act":"send","as":{{"seat":"review/cases"}},"declared":["agent/ana",["about",["task","{task}"]]],"content":"in which base?","wake":true}}"#
    );
    let asked = runtime.act(&dev(), &act(&said)).unwrap();
    let call = door.next();

    let message = asked.opened[0].fact.as_str();
    let kind = serde_json::to_value(&asked.opened[0]).unwrap_or_default();
    assert_eq!(kind["kind"], "message", "{kind}");
    let wake = asked.wake.as_ref().map(serde_json::to_string).transpose();
    assert_eq!(wake.unwrap().as_deref(), Some(r#"{"decision":"granted"}"#));
    assert_eq!(
        bell.as_ref().map(|bell| &bell["task"]),
        Some(&Value::from(task.as_str()))
    );
    let call = call.unwrap_or_default();
    assert_eq!(
        (&call["wake"], &call["address"], &call["attempt"]),
        (
            &Value::from(message),
            &Value::from("agent/ana"),
            &Value::from("1")
        ),
        "{call}"
    );
}
