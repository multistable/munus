// SPDX-License-Identifier: Apache-2.0
//! A wait on the message of a send to a selection, in the wire's words: it names each task the
//! message opened by its own id, never by its place in the list, at its seat, in the list's order
//! (§1.3, §4.7); a wait on a task, and a read of one, which their reader named, give no id.

use munus_machine::Awaited;
use serde_json::Value;
use wire::Read;

use super::{acted, seen, text, to_each, world};
use crate::space::{World, answered};

/// What `by`, as its own seat, is answered at once by a wait on the thing `of` names, through the
/// wire.
fn waited_now(world: &World, by: &str, of: &str) -> Value {
    let line = format!(r#"{{"as":{{"seat":"agent/{by}"}},"of":{of}}}"#);
    let read: Read = serde_json::from_str(&line).unwrap();
    match answered(world.machine.waited(&text(by), &read, Some(0))) {
        Ok(Awaited::Answered(waited)) => serde_json::to_value(&waited).unwrap(),
        other => panic!("the wait was not answered: {other:?}"),
    }
}

/// ana's send of `hello` to `agent/bo` alone, under the id `a0`, which opens a task and a message
/// of its own.
const FIRST: &str = r#"{"id":"a0","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"hello"}"#;

/// The tasks that `waited` lists, each as its `id`, where it gives one, its seat and its message.
fn listed(waited: &Value) -> Vec<(Option<&str>, &str, &str)> {
    (waited["seen"].as_array().into_iter().flatten())
        .map(|seen| {
            let task = &seen["task"];
            (
                task.get("id").and_then(Value::as_str),
                task["to"].as_str().unwrap_or_default(),
                task["message"].as_str().unwrap_or_default(),
            )
        })
        .collect()
}

/// A wait on a selection's message names each task by its own id, so that its waiter can read or
/// cancel one copy with no other read; a reader that named the task is not told its id again.
///
/// Scenario: a space where ana and bo are registered; ana sends `hello` to `agent/bo` alone, which
/// opens `task-1` and `message-1`; then she sends `status?` to `agent/cy`, `agent/bo` and
/// `agent/dee`, in that order, in the list form; then, through the wire, waits on `message-2` for
/// no second, waits on `task-3` for no second, and reads `task-3` (§1.3, §4.7).
///
/// Expected behavior:
/// - the wait on the message lists `task-2` at `agent/cy`, `task-3` at `agent/bo` and `task-4` at
///   `agent/dee`, in that order, each by its id and each of `message-2`: no id is its place in the
///   list, and the task at `agent/bo` is not `task-1`, the first send's, at the same seat;
/// - the wait on `task-3` lists it at `agent/bo` with no id, and the read of it gives no id.
#[test]
fn a_wait_on_a_selection_s_message_names_each_task_by_its_id_in_the_list_s_order() {
    let world = world("selected-waited", 10, &["ana", "bo"]);
    assert!(acted(&world, "ana", FIRST).is_ok(), "{FIRST}");
    assert!(acted(&world, "ana", &to_each("a1", &["cy", "bo", "dee"], "")).is_ok());

    let on_the_message = waited_now(&world, "ana", r#"{"message":"message-2"}"#);
    let on_a_task = waited_now(&world, "ana", r#"{"task":"task-3"}"#);
    let read = seen(&world, "ana", r#"{"task":"task-3"}"#).unwrap_or_default();

    let each = [
        (Some("task-2"), "agent/cy", "message-2"),
        (Some("task-3"), "agent/bo", "message-2"),
        (Some("task-4"), "agent/dee", "message-2"),
    ];
    assert_eq!(listed(&on_the_message), each, "{on_the_message}");
    let named = [(None, "agent/bo", "message-2")];
    assert_eq!(listed(&on_a_task), named, "{on_a_task}");
    let read: Value = serde_json::from_str(&read).unwrap();
    assert_eq!(read["task"]["to"], "agent/bo", "{read}");
    assert_eq!(read["task"].get("id"), None, "{read}");
}
