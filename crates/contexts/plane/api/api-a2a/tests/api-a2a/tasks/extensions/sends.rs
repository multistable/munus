// SPDX-License-Identifier: Apache-2.0
//! What send's extension asks of a send and tells of it, and what a refused call tells through
//! any extension: nothing.

use machine::Acted;
use serde_json::{Value, json};
use wire::{Wake, WakeDecision};

use super::{all, bare, every, parts, uri};
use crate::edge::{BO, Edge, development};
use crate::gated::gated;
use crate::sends::{acts, asked, asking};
use crate::tasks::machine;

/// A send's deadline and wake, asked by send's extension in the request's metadata, reach its act
/// only where the call names it; a field it doesn't know is ignored, and one it knows in another
/// form refused, naming it.
///
/// Scenario: the guest sends `m1` with, under send's address, a deadline a fifth of a second past
/// 09:00 on 17 December 2026, `wake: true` and `colour: red`: named, then not named; then named
/// with a deadline of 3, one with a space for its `T`, `wake: "yes"`, and a deadline on a send
/// that joins `task-1`.
///
/// Expected behavior:
/// - named: the act carries `["deadline","1797498001"]` and `wake: true`;
/// - not named: the act carries neither, as a send with no metadata;
/// - the four others are refused `-32602`, naming `metadata.<send>.deadline` or `….wake`, the
///   join's saying that the task's deadline stands, and nothing is sent.
#[test]
fn a_send_s_deadline_and_wake_reach_the_act() {
    let asking_with = |asks: Value| {
        let mut params = asking(&json!({}));
        params["metadata"] = json!({ uri("send"): asks });
        params
    };
    let send = |params: &Value, named: bool| {
        let edge = Edge::start(every(), development());
        let call = edge.rpc(BO, "SendMessage", params);
        let call = if named {
            call.with("a2a-extensions", &uri("send"))
        } else {
            call
        };
        let answer = call.send().json();
        (answer, acts(&edge))
    };
    let asks = json!({ "deadline": "2026-12-17T09:00:00.2Z", "wake": true, "colour": "red" });
    let (_, named) = send(&asking_with(asks.clone()), true);
    let (_, unnamed) = send(&asking_with(asks), false);
    let (_, plain) = send(&asking(&json!({})), false);
    let (late, none_late) = send(&asking_with(json!({ "deadline": 3 })), true);
    let (woken, none_woken) = send(&asking_with(json!({ "wake": "yes" })), true);
    let spaced = json!({ "deadline": "2026-12-17 09:00:00Z" });
    let (spaced, none_spaced) = send(&asking_with(spaced), true);
    let mut joining = asking_with(json!({ "deadline": "2026-12-17T09:00:00Z" }));
    joining["message"]["taskId"] = json!("task-1");
    let (joined, none_joined) = send(&joining, true);

    assert_eq!(
        named[0]["declared"],
        json!(["agent/bo", ["deadline", "1797498001"]])
    );
    assert_eq!(named[0]["wake"], true);
    assert_eq!(unnamed, plain);
    let refusals = [
        (late, "deadline"),
        (spaced, "deadline"),
        (woken, "wake"),
        (joined.clone(), "deadline"),
    ];
    for (refused, field) in refusals {
        assert_eq!(refused["error"]["code"], -32602, "{refused}");
        let named = &refused["error"]["data"][0]["fieldViolations"][0]["field"];
        assert_eq!(
            named,
            &json!(format!("metadata.{}.{field}", uri("send"))),
            "{refused}"
        );
    }
    let why = &joined["error"]["data"][0]["fieldViolations"][0]["description"];
    assert!(
        why.as_str().unwrap().contains("the task's stands"),
        "{joined}"
    );
    let unsent = [none_late, none_spaced, none_woken, none_joined];
    assert!(unsent.iter().all(Vec::is_empty));
}

/// A task the caller isn't shown says nothing through an extension: it is not found, the same
/// bytes as with none named.
///
/// Scenario: the guest reads `task-9`, which it is not shown, naming every extension and naming none.
///
/// Expected behavior:
/// - both answers are the same bytes, 404, and neither echoes any extension.
#[test]
fn a_task_the_caller_isn_t_shown_says_nothing_through_an_extension() {
    let edge = Edge::start(asked(0), development());
    let call = edge.call("GET", &format!("{BO}/tasks/task-9"));

    let none = call.clone().send();
    let named = call.with("a2a-extensions", &all()).send();

    assert_eq!(none.status(), 404, "{none:?}");
    assert_eq!(named, none);
}

/// A refused call says nothing through an extension, on either binding or a stream; a gated send
/// says only what was decided of its wake.
///
/// Scenario: the guest, naming every extension and naming none, reads `task-9`, which it is not shown,
/// over JSON-RPC and HTTP+JSON, and subscribes to it over both; then sends `m1`, which an owner's
/// rule gates, its wake deferred.
///
/// Expected behavior:
/// - each refusal is the same bytes either way, with no `A2A-Extensions`;
/// - the gated send echoes custody and send, its message holds send's decision, and
///   it is the answer with none named once that is taken out.
#[test]
fn a_refused_call_says_nothing_through_an_extension_and_a_gated_send_only_its_wake() {
    let edge = Edge::start(asked(0), development());
    let missing = json!({ "id": "task-9" });
    let refused = [
        edge.rpc(BO, "GetTask", &missing),
        edge.call("GET", &format!("{BO}/tasks/task-9")),
        edge.rpc(BO, "SubscribeToTask", &missing),
        edge.call("POST", &format!("{BO}/tasks/task-9:subscribe")),
    ];
    let mut decided = gated();
    if let Acted::Receipt(receipt) = &mut decided {
        receipt.wake = Some(Wake::new(WakeDecision::Deferred));
    }
    let send = |named: Option<&str>| {
        let machine = machine(&json!({}), &[]).acting("m1", vec![decided.clone()]);
        let edge = Edge::start(machine, development());
        let call = edge.rpc(BO, "SendMessage", &asking(&json!({})));
        match named {
            Some(named) => call.with("a2a-extensions", named),
            None => call,
        }
        .send()
    };

    for call in refused {
        let none = call.clone().send();
        let named = call.with("a2a-extensions", &all()).send();
        assert_eq!(named.header("a2a-extensions"), None, "{named:?}");
        assert_eq!(named, none);
    }
    let none = send(None);
    let named = send(Some(&all()));
    let used = ["custody", "send"].map(uri).join(", ");
    assert_eq!(named.header("a2a-extensions"), Some(used.as_str()));
    let message = &named.json()["result"]["message"];
    assert_eq!(
        message["metadata"][uri("send")],
        json!({ "wake": { "decision": "deferred" } })
    );
    assert_eq!(parts(&none), (parts(&named).0, bare(&named.json())));
}

/// A message refused for a reason of its own is refused in the same bytes whatever the call
/// names, though what it asks under send's address is not in its form either.
///
/// Scenario: the guest sends `m1` in an agent's role, asking under send's address a deadline of
/// 3, over JSON-RPC and over HTTP+JSON, naming every extension and naming none.
///
/// Expected behavior:
/// - each is refused for `message.role`, the same bytes either way, with no `A2A-Extensions`, and
///   nothing is sent.
#[test]
fn a_message_refused_for_its_own_reason_is_refused_alike_whatever_it_names() {
    let mut params = asking(&json!({}));
    params["message"]["role"] = json!("ROLE_AGENT");
    params["metadata"] = json!({ uri("send"): { "deadline": 3 } });
    let edge = Edge::start(every(), development());
    let refused = [
        edge.rpc(BO, "SendMessage", &params),
        (edge.call("POST", &format!("{BO}/message:send")))
            .with("content-type", "application/json")
            .carrying(&params.to_string()),
    ];

    for call in refused {
        let none = call.clone().send();
        let named = call.with("a2a-extensions", &all()).send();
        assert!(none.body().contains("message.role"), "{none:?}");
        assert_eq!(named.header("a2a-extensions"), None, "{named:?}");
        assert_eq!(named, none);
    }
    assert_eq!(acts(&edge), Vec::<Value>::new());
}
