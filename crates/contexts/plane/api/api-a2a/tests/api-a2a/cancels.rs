// SPDX-License-Identifier: Apache-2.0
//! A task canceled over A2A: the act it is, the task it answers, and what is refused.

use machine::Acted;
use serde_json::{Value, json};
use wire::Refusal;

use crate::edge::{BO, Edge, development};
use crate::scripted::{receipt, refused};
use crate::tasks::machine;

/// The machine that shows the guest `task-1`, canceled once its cancel lands, and answers each
/// cancel with `answer`.
fn canceling(answer: Acted) -> crate::scripted::Scripted {
    machine(
        &json!({ "position": "closed", "ending": "canceled", "ended_at": "120" }),
        &[],
    )
    .acting("cancel", vec![answer])
}

/// Each act the machine was asked, as the wire writes it.
fn acts(edge: &Edge) -> Vec<Value> {
    (edge.machine.asked().into_iter())
        .filter_map(|(_, asked)| serde_json::from_str::<Value>(&asked).ok())
        .filter(|asked| asked.get("act").is_some())
        .collect()
}

/// A cancel of a task the caller sent is munus's `cancel` of it, under one id for the caller and
/// the task, answered with the task; one the plane finds ended is `TaskNotCancelableError`; and a
/// task the caller is not shown at this agent is not found, and nothing is canceled.
///
/// Scenario: the guest cancels `task-1` over JSON-RPC, then over HTTP+JSON; over a machine of its
/// own that refuses the cancel `closed`; then cancels `task-9`, which it is not shown, and `task-1`
/// at the agent `agent/cy`.
///
/// Expected behavior:
/// - the first two are each answered the task, `TASK_STATE_CANCELED`, the same over both bindings;
/// - each is the cancel of the pair `task` alone, made as `a2a/guest`, under one id, `cancel:` and
///   64 hexadecimal digits;
/// - the ended one is refused `-32002` `TASK_NOT_CANCELABLE`;
/// - the last two are refused `-32001` `TASK_NOT_FOUND`, and nothing more is asked to cancel.
#[test]
fn a_cancel_ends_a_task_and_not_one_that_ended() {
    let edge = Edge::start(canceling(receipt("cancel", &[])), development());
    let ended = Edge::start(canceling(refused(Refusal::closed())), development());

    let rpc = edge
        .rpc(BO, "CancelTask", &json!({ "id": "task-1" }))
        .send();
    let http = edge
        .call("POST", &format!("{BO}/tasks/task-1:cancel"))
        .carrying("{}")
        .send();
    let not_cancelable = ended
        .rpc(BO, "CancelTask", &json!({ "id": "task-1" }))
        .send();
    let unknown = [
        edge.rpc(BO, "CancelTask", &json!({ "id": "task-9" }))
            .send(),
        edge.rpc(
            "/a2a/dev/agent/cy",
            "CancelTask",
            &json!({ "id": "task-1" }),
        )
        .send(),
    ];

    let task = rpc.json()["result"].clone();
    assert_eq!(
        (task["id"].clone(), task["status"]["state"].clone()),
        (json!("task-1"), json!("TASK_STATE_CANCELED"))
    );
    assert_eq!((http.status(), http.json()), (200, task));
    let cancels = acts(&edge);
    assert_eq!(cancels.len(), 2);
    assert_eq!(cancels[0], cancels[1]);
    assert_eq!(
        (cancels[0]["as"].clone(), cancels[0]["declared"].clone()),
        (json!({ "seat": "a2a/guest" }), json!([["task", "task-1"]]))
    );
    let digits = cancels[0]["id"]
        .as_str()
        .unwrap()
        .strip_prefix("cancel:")
        .unwrap();
    assert!(
        digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{digits}"
    );
    let error = |answer: &crate::edge::Answer| {
        let error = answer.json()["error"].clone();
        (error["code"].clone(), error["data"][0]["reason"].clone())
    };
    assert_eq!(
        error(&not_cancelable),
        (json!(-32002), json!("TASK_NOT_CANCELABLE"))
    );
    for answer in &unknown {
        assert_eq!(error(answer), (json!(-32001), json!("TASK_NOT_FOUND")));
    }
}
