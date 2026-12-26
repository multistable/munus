// SPDX-License-Identifier: Apache-2.0
//! A wait on a message that asks for a page of the tasks it opened (`first`, `after`): each of
//! them by its id, in the order the send opened them, read on from `more` to the end; its answer
//! decided on them all; and an `after` that is another call's, refused.

use munus_machine::{Awaited, Case, Failed, Worded};
use serde_json::{Value, json};
use wire::Text;

use super::{acted, to_each, world};
use crate::space::{World, answered};

/// A space where ana sent `status?` to `count` addresses of bo's role in one act, `message-1`,
/// which opened `task-1` to the last in their order, the first bo's own, whom he attends.
fn sent(name: &str, count: usize) -> World {
    let world = world(name, 200, &["ana", "bo"]);
    let points: Vec<String> = (1..count).map(|nth| format!("k{nth}")).collect();
    let each: Vec<&str> = (std::iter::once("bo"))
        .chain(points.iter().map(String::as_str))
        .collect();
    let line = to_each("a1", &each, "");
    assert!(acted(&world, "ana", &line).is_ok(), "{line}");
    world
}

/// What ana's wait for no seconds, or her read, of `of` comes to with `page`, its `first` and
/// `after`.
fn asked(world: &World, waits: Asks, of: &Value, page: &Value) -> Result<Value, Failed> {
    let mut read = json!({ "as": { "seat": "agent/ana" }, "of": of });
    for (key, value) in page.as_object().unwrap() {
        read[key] = value.clone();
    }
    let (read, ana) = (
        serde_json::from_value(read).unwrap(),
        Text::new("ana").unwrap(),
    );
    match waits {
        Asks::Read => {
            let seen = answered(world.machine.viewed(&ana, &read))?;
            Ok(serde_json::to_value(&seen).unwrap())
        }
        Asks::Wait => match answered(world.machine.waited(&ana, &read, Some(0)))? {
            Awaited::Answered(waited) => Ok(serde_json::to_value(&waited).unwrap()),
            Awaited::Refused(refusal) => panic!("the wait was refused: {refusal:?}"),
        },
    }
}

/// Which call asks.
#[derive(Clone, Copy)]
enum Asks {
    /// A read.
    Read,
    /// A wait, for no seconds.
    Wait,
}

/// The ids of the tasks the wait's answer `waited` lists, in its order.
fn listed(waited: &Value) -> Vec<Value> {
    (waited["seen"].as_array().unwrap().iter())
        .map(|seen| seen["task"]["id"].clone())
        .collect()
}

/// The ids of the tasks `from` to `to`.
fn tasks(from: usize, to: usize) -> Vec<Value> {
    (from..=to)
        .map(|nth| json!(format!("task-{nth}")))
        .collect()
}

/// `message-1`, as a read names it.
fn message() -> Value {
    json!({ "message": "message-1" })
}

/// A wait on a message holds at most `first` of the tasks it opened, and is read on from its
/// `more` to the end; one that gives no `first` lists them all.
///
/// Scenario: ana sent 150 addresses `status?` in one act; she waits on it with `first` 100, then
/// on from its `more`, then with no `first`.
///
/// Expected behavior:
/// - `task-1` to `task-100`, with `more`; then `task-101` to `task-150`, with none; then all 150,
///   the answer holding its two members alone;
/// - each answer is `not_ended`.
#[test]
fn a_wait_on_a_message_holds_first_of_its_tasks_and_is_read_on_from_its_more() {
    let world = sent("message-page", 150);

    let page = asked(&world, Asks::Wait, &message(), &json!({ "first": 100 })).unwrap();
    let more = page["more"].clone();
    let next = json!({ "first": 100, "after": more });
    let rest = asked(&world, Asks::Wait, &message(), &next).unwrap();
    let whole = asked(&world, Asks::Wait, &message(), &json!({})).unwrap();

    assert_eq!(listed(&page), tasks(1, 100));
    assert!(page["more"].is_string(), "{page}");
    assert_eq!(listed(&rest), tasks(101, 150));
    assert_eq!((listed(&whole), rest.get("more")), (tasks(1, 150), None));
    let keys: Vec<&String> = whole.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["waited", "seen"]);
    for answer in [&page, &rest, &whole] {
        assert_eq!(answer["waited"], "not_ended");
    }
}

/// An `after` that is another call's is refused as `malformed`, and a call whose answer holds no
/// list takes a `first` and no `after`.
///
/// Scenario: ana sent three addresses `status?`; she waits on the message with `first` 1, and
/// gives its `more` to a read of the message, a wait on and a read of `task-1`, and a wait on
/// another message's id; then each of the three first with `first` 1 alone, and with neither.
///
/// Expected behavior:
/// - each `after` is refused in the case of a form, worded `malformed`, its words naming `after`;
/// - each `first` alone changes nothing.
#[test]
fn a_more_of_a_wait_on_a_message_is_no_other_call_s_after() {
    let world = sent("message-after", 3);
    let task = json!({ "task": "task-1" });
    let page = asked(&world, Asks::Wait, &message(), &json!({ "first": 1 })).unwrap();
    let after = json!({ "after": page["more"].as_str().unwrap_or("none") });

    for (asks, of) in [
        (Asks::Read, message()),
        (Asks::Wait, task.clone()),
        (Asks::Read, task.clone()),
        (Asks::Wait, json!({ "message": "message-2" })),
    ] {
        let Err(Failed::Refuses(refuses)) = asked(&world, asks, &of, &after) else {
            panic!("a call of {of} took {after}");
        };
        assert_eq!(
            (refuses.case, refuses.worded),
            (Case::Form, Worded::Malformed)
        );
        assert!(refuses.words.contains("`after`"), "{}", refuses.words);
    }
    for (asks, of) in [
        (Asks::Read, message()),
        (Asks::Wait, task.clone()),
        (Asks::Read, task),
    ] {
        assert_eq!(
            asked(&world, asks, &of, &json!({ "first": 1 })).unwrap(),
            asked(&world, asks, &of, &json!({})).unwrap()
        );
    }
}
