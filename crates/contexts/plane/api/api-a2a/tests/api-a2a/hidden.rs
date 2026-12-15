// SPDX-License-Identifier: Apache-2.0
//! What a caller is not shown is answered as what does not exist: the same status, the same headers
//! and the same bytes, on either binding.

use serde_json::json;

use crate::edge::{BO, Edge, development};
use crate::scripted::Scripted;
use crate::tasks::machine;

/// Another caller's task, and an id that never was, are answered alike, byte for byte, and so are a
/// task of the caller's at another agent, and one whose message it is no longer shown.
///
/// Scenario: the guest's `task-1` at bo. Ana, whose seat is shown nothing, reads it and `task-9`,
/// which names nothing; the guest reads it at `agent/zed`; and, over a machine that shows the task
/// and none of its messages, as once the caller's seat is no longer its own between two reads, the
/// guest reads it; each over both bindings.
///
/// Expected behavior:
/// - over HTTP+JSON each is answered 404, the same bytes; over JSON-RPC each 200, the same bytes,
///   its error `-32001`, `TASK_NOT_FOUND`;
/// - none of them names the id it was asked.
#[test]
fn another_s_task_and_no_task_read_alike() {
    let edge = Edge::start(machine(&json!({}), &[]), development());
    let untold = Edge::start(
        Scripted::default().showing(
            "a2a/guest",
            r#"{"task":"task-1"}"#,
            r#"{"task":{"position":"waiting","unattended":true,"message":"m1","from":"a2a/guest","to":"agent/bo"}}"#,
        ),
        development(),
    );
    let zed = "/a2a/dev/agent/zed";
    let reads = [
        (&edge, BO, "task-1", "ana"),
        (&edge, BO, "task-9", "ana"),
        (&edge, zed, "task-1", "guest"),
        (&untold, BO, "task-1", "guest"),
    ];

    let rest = reads.map(|(edge, agent, task, who)| {
        let call = edge.call("GET", &format!("{agent}/tasks/{task}"));
        call.with("munus-principal", who).send()
    });
    let rpc = reads.map(|(edge, agent, task, who)| {
        let call = edge.rpc(agent, "GetTask", &json!({ "id": task }));
        call.with("munus-principal", who).send()
    });
    let own = edge.call("GET", &format!("{BO}/tasks/task-1")).send();

    for answers in [&rest, &rpc] {
        for answer in answers {
            assert_eq!(answer, &answers[0]);
            assert!(!answer.body().contains("task-"), "{answer:?}");
        }
    }
    assert_eq!((rest[0].status(), rpc[0].status()), (404, 200));
    let error = &rpc[0].json()["error"];
    assert_eq!(
        (&error["code"], &error["data"][0]["reason"]),
        (&json!(-32001), &json!("TASK_NOT_FOUND"))
    );
    assert_eq!(own.status(), 200);
}
