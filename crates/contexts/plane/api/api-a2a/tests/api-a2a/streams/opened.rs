// SPDX-License-Identifier: Apache-2.0
//! How a stream's call is read and refused before it opens, read raw: its body as any call's is,
//! in either spelling of the protobuf's names; and a refusal over JSON-RPC as that binding's own
//! error, `application/json`, never as a stream.

use serde_json::{Value, json};

use super::Streamed;
use crate::edge::{BO, Edge, development};
use crate::tasks::machine;

/// A stream refused before it opens is JSON-RPC's own error over that binding: `application/json`,
/// the call's id kept, the error `code`, `message` and `data` alone; and a streamed send written in
/// the protobuf's own names opens as one written in JSON's.
///
/// Scenario: on an edge that shows the guest `task-1`, waiting, and nothing else, the guest
/// subscribes to `task-9`, under the id `s-9`; then sends a message as a stream whose fields are
/// the protobuf's names, `message_id` among them, under the id `s-1`, on a machine that opens
/// `task-1` for it.
///
/// Expected behavior:
/// - the subscription is answered 200, `application/json`, an object of `error`, `id` `s-9` and
///   `jsonrpc` alone, its error `-32001` of `code`, `message` and `data` alone, each item of `data`
///   with its `@type`;
/// - the send opens a stream of `text/event-stream`, its first event the task, under the id `s-1`.
#[test]
fn a_stream_is_read_as_a_call_is_and_refused_as_json_rpc_refuses() {
    let opening = crate::scripted::receipt("send", &[("message", "m"), ("task", "task-1")]);
    let edge = Edge::start(
        machine(&json!({}), &[]).acting("send", vec![opening]),
        development(),
    );
    let call = |id: &str, method: &str, params: &Value| {
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        (edge.call("POST", BO))
            .with("content-type", "application/json")
            .carrying(&request.to_string())
    };
    let snake = json!({ "message": {
        "message_id": "m1", "role": "ROLE_USER", "parts": [{ "text": "what is 2+2?" }]
    }});

    let refused = call("s-9", "SubscribeToTask", &json!({ "id": "task-9" })).send();
    let mut sent = Streamed::of(call("s-1", "SendStreamingMessage", &snake).held());
    let first = sent.events(1);

    assert_eq!(
        (refused.status(), refused.header("content-type")),
        (200, Some("application/json"))
    );
    let body = refused.json();
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["error", "id", "jsonrpc"]);
    assert_eq!(
        (&body["id"], &body["error"]["code"]),
        (&json!("s-9"), &json!(-32001))
    );
    let mut said: Vec<&str> = (body["error"].as_object().unwrap().keys())
        .map(String::as_str)
        .collect();
    said.sort_unstable();
    assert_eq!(said, ["code", "data", "message"]);
    assert!(
        (body["error"]["data"].as_array().unwrap().iter()).all(|item| item["@type"].is_string()),
        "{body}"
    );
    assert!(sent.head().contains("text/event-stream"), "{}", sent.head());
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["id"], "s-1");
    assert_eq!(first[0]["result"]["task"]["id"], "task-1");
}
