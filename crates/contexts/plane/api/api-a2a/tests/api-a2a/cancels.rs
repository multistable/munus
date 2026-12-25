// SPDX-License-Identifier: Apache-2.0
//! A task canceled over A2A: the act it is, the task it answers, and what is refused.

use machine::{Acted, Case, Failed, Refuses, Worded};
use serde_json::{Value, json};
use wire::{Open, Refusal};

use crate::edge::{BO, Edge, development};
use crate::scripted::{receipt, refused};
use crate::tasks::machine;

/// The machine that shows the guest `task-1`, canceled once its cancel lands.
fn showing() -> crate::scripted::Scripted {
    machine(
        &json!({ "position": "closed", "ending": "canceled", "ended_at": "120" }),
        &[],
    )
}

/// The machine that shows the guest `task-1`, canceled once its cancel lands, and answers each
/// cancel with `answer`.
fn canceling(answer: Acted) -> crate::scripted::Scripted {
    showing().acting("cancel", vec![answer])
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

/// A cancel the machine stops at a check that refuses, worded by the registry's reason, is answered
/// by munus's reason, its registered message and fix, carrying no word of the check, as the plane's
/// refusal of that reason is; one worded `malformed` is answered `malformed`, saying the check's
/// words.
///
/// Scenario: the guest cancels `task-1` over JSON-RPC, over a machine that stops the cancel at a
/// check in the words "an act on a task that does not exist", worded in turn `not_holder`,
/// `not_custodian`, `not_owed` and `no_such_fact`, and beside each of the last three over one whose
/// plane refuses the cancel for that reason; then over one that stops it in the case of a form,
/// worded `malformed`.
///
/// Expected behavior:
/// - each of the four is answered its message the registry's message and fix, munus's reason
///   alone in its details, and no word of the check;
/// - each of the last three, byte for byte as the plane's refusal of its reason (the plane's
///   `not_holder` is answered by taking the caller's seat, which a check's never is);
/// - the form's is answered with the reason `malformed`, saying the check's words.
#[test]
fn a_cancel_stopped_at_a_worded_check_is_answered_as_the_plane_s_refusal() {
    let missed = "an act on a task that does not exist";
    let worded = |case, words: &str, worded| {
        Failed::Refuses(Refuses {
            case,
            words: words.to_owned(),
            worded,
        })
    };
    let cancel = |machine| {
        Edge::start(machine, development())
            .rpc(BO, "CancelTask", &json!({ "id": "task-1" }))
            .send()
    };
    let reasons = [
        Refusal::not_holder(),
        Refusal::not_custodian(),
        Refusal::not_owed(),
        Refusal::no_such_fact(),
    ];

    for refusal in reasons {
        let Open::Known(reason) = *refusal.reason() else {
            panic!("a registered reason");
        };
        let failed = worded(
            Case::Task,
            missed,
            Worded::Refused(Box::new(refusal.clone())),
        );

        let stopped = cancel(showing().failing_act("cancel", failed));

        let error = &stopped.json()["error"];
        assert_eq!(
            (
                error["message"].clone(),
                error["data"][0]["metadata"].clone()
            ),
            (
                json!(format!("{} {}", reason.message(), reason.fix())),
                json!({ "reason": reason })
            ),
            "{reason:?}"
        );
        assert!(!stopped.body().contains(missed), "{reason:?}");
        if refusal != Refusal::not_holder() {
            let plane = cancel(canceling(super::scripted::refused(refusal)));
            assert_eq!(stopped.json(), plane.json(), "{reason:?}");
        }
    }
    let form = "a seat in `as` is written `<role>/<key>`, which `guest` is not";
    let malformed =
        cancel(showing().failing_act("cancel", worded(Case::Form, form, Worded::Malformed)));
    assert_eq!(
        malformed.json()["error"]["data"][0]["metadata"],
        json!({ "reason": "malformed", "said": form })
    );
}
