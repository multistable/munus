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

/// Another caller's task is not found by any operation on it, on both bindings: a cancel, a
/// subscription and a send that joins it are answered as a task that never was, and change nothing.
///
/// Scenario: the guest's `task-1` at bo. Ana, whose seat is shown nothing, cancels it, subscribes
/// to it and sends a message that names it; then does the same to `task-9`, which names nothing;
/// each over JSON-RPC and over HTTP+JSON.
///
/// Expected behavior:
/// - each of Ana's calls on `task-1` is answered as the same call on `task-9`, byte for byte;
/// - over JSON-RPC each is `-32001`, `TASK_NOT_FOUND`; over HTTP+JSON each is 404;
/// - none names the id it was asked.
#[test]
fn another_s_task_is_found_by_no_operation_on_it() {
    // The plane refuses an act on a task it does not show the actor as on one that never was.
    let hidden = || crate::scripted::refused(wire::Refusal::no_such_fact());
    let edge = Edge::start(
        machine(&json!({}), &[])
            .acting("cancel", vec![hidden(), hidden(), hidden(), hidden()])
            .acting("m7", vec![hidden(), hidden(), hidden(), hidden()]),
        development(),
    );
    let calls = |task: &str| {
        let sent = json!({ "message": { "messageId": "m7", "role": "ROLE_USER", "taskId": task, "parts": [{ "text": "x" }] } });
        [
            edge.rpc(BO, "CancelTask", &json!({ "id": task })),
            edge.rpc(BO, "SubscribeToTask", &json!({ "id": task })),
            edge.rpc(BO, "SendMessage", &sent),
            edge.call("POST", &format!("{BO}/tasks/{task}:cancel")),
            edge.call("POST", &format!("{BO}/tasks/{task}:subscribe")),
            edge.call("POST", &format!("{BO}/message:send"))
                .carrying(&sent.to_string()),
        ]
        .map(|call| call.with("munus-principal", "ana").send())
    };

    let theirs = calls("task-1");
    let none = calls("task-9");

    for (one, other) in theirs.iter().zip(&none) {
        assert_eq!(one, other);
        assert!(!one.body().contains("task-"), "{one:?}");
    }
    for answer in &theirs[..3] {
        assert_eq!(answer.json()["error"]["code"], json!(-32001), "{answer:?}");
    }
    for answer in &theirs[3..] {
        assert_eq!(answer.status(), 404, "{answer:?}");
    }
}
