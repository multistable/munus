// SPDX-License-Identifier: Apache-2.0
//! How a stream ends, with a held send, when its caller's credential stops holding.

use std::sync::Arc;
use std::time::Duration;

use machine::{Development, Identified, Identifying, Identity, Presented};
use serde_json::{Value, json};

use super::Streamed;
use crate::edge::{BO, Edge, TOKEN, development};
use crate::sends::sending;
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
