// SPDX-License-Identifier: Apache-2.0
//! How a stream ends: at the task's end, its answer as an artifact, then its terminal status, then
//! the task whole, in that order; and, with a held send, when its caller's credential stops
//! holding.

use std::sync::Arc;
use std::time::Duration;

use machine::{Development, Identified, Identifying, Identity, Presented};
use serde_json::{Value, json};
use wire::Position;

use super::{Streamed, read_at, said, seen};
use crate::edge::{BO, Edge, TOKEN, development};
use crate::sends::{GUEST, sending};
use crate::tasks::machine;

/// Development's identity, but for a credential that holds for `.1` from each call.
struct Lasting(Development, Duration);

impl Identity for Lasting {
    fn identify<'a>(&'a self, presented: &'a Presented) -> Identifying<'a> {
        let (identified, lasts) = (self.0.identify(presented), self.1);
        Box::pin(async move {
            let identified = identified.await?;
            Ok(Identified {
                lasts: Some(lasts),
                ..identified
            })
        })
    }
}

/// A machine that shows the guest `task-1` waiting, and, read next as it changes and after,
/// answered `4` by bo's `m2`, completed.
pub fn ended_machine() -> crate::scripted::Scripted {
    let opening = (said("m1", GUEST, 100, "what is 2+2?"), 0);
    let answer = (said("m2", "agent/bo", 130, "4"), 1);
    let waiting = read_at(
        seen(&json!({})),
        std::slice::from_ref(&opening),
        &[(0, Position::Waiting)],
        0,
    );
    let ended = seen(&json!({
        "position": "closed", "ending": "completed", "detail": "answer", "answer": "m2",
        "unattended": false, "joined_messages": ["m2"], "ended_at": "130"
    }));
    let steps = [(0, Position::Waiting), (1, Position::Closed)];
    let closed = read_at(ended, &[opening, answer], &steps, 1);
    machine(&json!({}), &[])
        .reading("task-1", vec![waiting, closed.clone()])
        .changing("task-1", vec![Some(closed)])
}

/// A task's end is told in A2A's order: its answer as an artifact, then its terminal status, then
/// the task whole, and the stream ends.
///
/// Scenario: `task-1`, waiting, subscribed to over HTTP+JSON; the next read of it as it changes,
/// and the read after, show it answered `4` by bo's `m2`, completed.
///
/// Expected behavior:
/// - the stream tells the task, submitted; then an `artifactUpdate` of `m2`, saying `4`; then a
///   `statusUpdate`, completed; then the task, completed, its artifact `m2`; and ends.
#[test]
fn a_task_s_end_is_told_its_answer_then_its_status_then_the_task_whole() {
    let edge = Edge::start(ended_machine(), development());

    let call = edge.call("POST", &format!("{BO}/tasks/task-1:subscribe"));
    let mut streamed = Streamed::of(call.held());
    let events = streamed.ended();

    let kinds: Vec<&str> = (events.iter())
        .map(|event| event.as_object().unwrap().keys().next().unwrap().as_str())
        .collect();
    assert_eq!(kinds, ["task", "artifactUpdate", "statusUpdate", "task"]);
    assert_eq!(events[0]["task"]["status"]["state"], "TASK_STATE_SUBMITTED");
    let artifact = &events[1]["artifactUpdate"]["artifact"];
    assert_eq!(
        (&artifact["artifactId"], &artifact["parts"]),
        (&json!("m2"), &json!([{ "text": "4" }]))
    );
    assert_eq!(
        events[2]["statusUpdate"]["status"]["state"],
        "TASK_STATE_COMPLETED"
    );
    let last = &events[3]["task"];
    assert_eq!(last["status"]["state"], "TASK_STATE_COMPLETED");
    assert_eq!(last["artifacts"][0]["artifactId"], "m2");
    assert!(streamed.finished());
}

/// A call held open ends when its caller's credential stops holding, as a new call would then be
/// refused: a stream with no event more, a held send answered the task as it stands.
///
/// Scenario: an edge whose seam says each caller's credential holds for 300 milliseconds, over a
/// machine that opens `task-1` for every send and never answers a wait or a read of it as it
/// changes; the guest subscribes to `task-1`, and sends `m1`, held.
///
/// Expected behavior:
/// - the stream tells the task, then ends;
/// - the send is answered 200, the task as it stands, submitted.
#[test]
fn a_stream_and_a_held_send_end_when_their_caller_s_credential_does() {
    let opening = crate::scripted::receipt("send", &[("message", "m"), ("task", "task-1")]);
    let held = machine(&json!({}), &[])
        .acting("send", vec![opening])
        .holding("task-1");
    let lasting = Lasting(
        Development::new(TOKEN).unstated("guest"),
        Duration::from_millis(300),
    );
    let edge = Edge::by(held, development(), Arc::new(lasting));

    let call = edge.call("POST", &format!("{BO}/tasks/task-1:subscribe"));
    let mut streamed = Streamed::of(call.held());
    let events = streamed.ended();
    let sent = edge
        .rpc(
            BO,
            "SendMessage",
            &sending(&json!([{ "text": "x" }]), &json!({})),
        )
        .send();

    assert!(streamed.finished());
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(events[0].get("task").is_some());
    let task: &Value = &sent.json()["result"]["task"];
    assert_eq!((sent.status(), &task["id"]), (200, &json!("task-1")));
    assert_eq!(task["status"]["state"], "TASK_STATE_SUBMITTED");
}
