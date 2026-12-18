// SPDX-License-Identifier: Apache-2.0
//! The JSON-RPC binding as A2A 1.0's §9 writes it, read from the raw answer and never through the
//! edge's own types: every answer at an agent's JSON-RPC URL is `application/json` (§9.1), every
//! error is `code`, `message` and `data` alone, `data` a list of objects that each carry `@type`,
//! and the standard codes of §9.5's table; a `/` after the agent's URL is that URL; and what
//! a request says its own body is, is not judged on either binding.

use serde_json::{Map, Value, json};

use crate::bindings::edge;
use crate::edge::{Answer, BO, Edge, development};
use crate::sends::{acts, asked, asking};

/// Returns the error object of `answer`, read as plain JSON, once its shape is checked: the answer
/// is 200 or `status`, `application/json`, and its body `jsonrpc`, `id` and `error` alone, the
/// error `code`, `message` and `data` alone, `data` a list whose every object has a text `@type`.
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test's helper: an answer of another shape fails the test that read it"
)]
fn error(answer: &Answer, status: u16) -> Map<String, Value> {
    assert_eq!(answer.status(), status, "{answer:?}");
    assert_eq!(
        answer.header("content-type"),
        Some("application/json"),
        "{answer:?}"
    );
    let body: Value = serde_json::from_str(answer.body()).unwrap();
    let body = body.as_object().unwrap();
    let mut keys: Vec<&str> = body.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["error", "id", "jsonrpc"], "{body:?}");
    assert_eq!(body["jsonrpc"], "2.0");
    let error = body["error"].as_object().unwrap().clone();
    let mut keys: Vec<&str> = error.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["code", "data", "message"], "{error:?}");
    for detail in error["data"].as_array().unwrap() {
        assert!(detail["@type"].is_string(), "{detail}");
    }
    error
}

/// Each of §9.5's standard errors is answered with its code and in its shape, the request's id kept
/// where it was read and `null` where it was not.
///
/// Scenario: posts to bo's JSON-RPC URL of a body that is no JSON, a list, a request of no method
/// A2A has, `GetTask` whose `historyLength` is a text, and `GetTask` of a task nobody has.
///
/// Expected behavior:
/// - their codes are -32700, -32600, -32601, -32602 and -32001, each answered 200 as
///   `application/json`, the error `code`, `message` and `data` alone;
/// - the first two carry the id `null`, the last three the id 1;
/// - the parameter's error names `historyLength` in a `google.rpc.BadRequest`.
#[test]
fn each_standard_error_has_its_code_and_its_shape() {
    let edge = edge();
    let post = |body: &str| edge.call("POST", BO).carrying(body).send();
    let answers = [
        post("{"),
        post("[]"),
        edge.rpc(BO, "Shuffle", &json!({})).send(),
        edge.rpc(
            BO,
            "GetTask",
            &json!({ "id": "task-1", "historyLength": "x" }),
        )
        .send(),
        edge.rpc(BO, "GetTask", &json!({ "id": "task-9" })).send(),
    ];

    let codes = answers
        .each_ref()
        .map(|answer| error(answer, 200)["code"].clone());
    let ids = answers.each_ref().map(|answer| answer.json()["id"].clone());

    assert_eq!(
        codes,
        [-32700, -32600, -32601, -32602, -32001].map(|code| json!(code))
    );
    assert_eq!(
        ids,
        [Value::Null, Value::Null, json!(1), json!(1), json!(1)]
    );
    let bad = &error(&answers[3], 200)["data"][0];
    assert_eq!(bad["@type"], "type.googleapis.com/google.rpc.BadRequest");
    assert_eq!(bad["fieldViolations"][0]["field"], "historyLength");
}

/// A call refused before its request is read, at an agent's JSON-RPC URL, keeps its HTTP status and
/// is still a JSON-RPC error, `application/json`, with no id.
///
/// Scenario: `GetTask` posted to bo's JSON-RPC URL with no token, and with a body past the edge's
/// bound; then a call of an agent at a path that can be none.
///
/// Expected behavior:
/// - the first is 401 and the second 413, each a JSON-RPC error of `code`, `message` and `data`
///   alone, with the id `null`;
/// - the call at no agent's path is HTTP+JSON's 404, as no binding is known there.
#[test]
fn a_call_refused_before_it_is_read_is_still_a_json_rpc_error() {
    let edge = edge();
    let unknown = edge
        .rpc(BO, "GetTask", &json!({ "id": "task-1" }))
        .without("authorization")
        .send();
    let large = edge.call("POST", BO).carrying(&"x".repeat(2 << 20)).send();
    let nowhere = edge.rpc("/a2a/dev/agent", "GetTask", &json!({})).send();

    error(&unknown, 401);
    error(&large, 413);
    for answer in [&unknown, &large] {
        assert_eq!(answer.json()["id"], Value::Null);
    }
    assert_eq!(
        (nowhere.status(), nowhere.header("content-type")),
        (404, Some("application/a2a+json"))
    );
}

/// A `/` after an agent's URL is that URL for a JSON-RPC post, and a request may say it sends
/// either JSON media type on either binding.
///
/// Scenario: `GetTask` of `task-1` posted to bo's URL with a `/` after it; then posted to bo's URL
/// as `application/a2a+json`; then the task read over HTTP+JSON with a request that says
/// `application/json`.
///
/// Expected behavior:
/// - each JSON-RPC answer is 200, `application/json`, its `result` the task `task-1`, and its keys
///   `jsonrpc`, `id` and `result` alone;
/// - the HTTP+JSON read is 200, `application/a2a+json`, the same task.
#[test]
fn a_slash_after_the_url_is_the_url_and_either_media_type_is_taken() {
    let edge = edge();
    let params = json!({ "id": "task-1" });
    let answers = [
        edge.rpc(&format!("{BO}/"), "GetTask", &params).send(),
        edge.rpc(BO, "GetTask", &params)
            .with("content-type", "application/a2a+json")
            .send(),
    ];
    let read = edge
        .call("GET", &format!("{BO}/tasks/task-1"))
        .with("content-type", "application/json")
        .send();

    for answer in &answers {
        assert_eq!(
            (answer.status(), answer.header("content-type")),
            (200, Some("application/json"))
        );
        let body: Value = serde_json::from_str(answer.body()).unwrap();
        let mut keys: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["id", "jsonrpc", "result"]);
        assert_eq!(body["result"]["id"], "task-1");
    }
    assert_eq!(
        (read.status(), read.header("content-type")),
        (200, Some("application/a2a+json"))
    );
    assert_eq!(read.json()["id"], "task-1");
}

/// What a request says its own body is, in its `Content-Type`, is not judged on either binding:
/// A2A 1.0 ties `ContentTypeNotSupportedError` to "A Media Type provided in the request's message
/// parts" (§3.3.2), and asks no server to refuse a request by its header (§9.1, §11.1).
///
/// Scenario: the guest sends `what is 2+2?` to bo, over JSON-RPC and over HTTP+JSON, each over a
/// machine of its own, in a request that says it is `application/json`; then that it is
/// `text/plain`, then `application/x-www-form-urlencoded`, as `curl -d` says where it is told
/// nothing, and then nothing.
///
/// Expected behavior:
/// - every answer of a binding is the first one's: 200, and the task `task-1`;
/// - the machine is asked for the same one act each time.
#[test]
fn a_request_s_own_media_type_is_not_judged() {
    let given = asking(&json!({}));
    let sent = |binding: &str, media: Option<&str>| {
        let edge = Edge::start(asked(0), development());
        let call = if binding == "JSON-RPC" {
            edge.rpc(BO, "SendMessage", &given)
        } else {
            edge.call("POST", &format!("{BO}/message:send"))
                .carrying(&given.to_string())
        };
        let call = match media {
            Some(media) => call.with("content-type", media),
            None => call.without("content-type"),
        };
        let answer = call.send();
        (answer.status(), answer.json(), acts(&edge))
    };

    for binding in ["JSON-RPC", "HTTP+JSON"] {
        let json = sent(binding, Some("application/json"));
        assert_eq!((json.0, json.2.len()), (200, 1), "{binding}");
        assert!(json.1.to_string().contains("task-1"), "{binding}: {json:?}");
        for media in [
            Some("text/plain"),
            Some("application/x-www-form-urlencoded"),
            None,
        ] {
            assert_eq!(sent(binding, media), json, "{binding}, {media:?}");
        }
    }
}

/// An agent whose card declares no extended card answers `GetExtendedAgentCard`
/// `UnsupportedOperationError` on both bindings, as A2A 1.0's §3.3.4 says it MUST ("If
/// `AgentCard.capabilities.extendedAgentCard` is `false` or not present, attempts to call the Get
/// Extended Agent Card operation MUST return `UnsupportedOperationError`"); never
/// `ExtendedAgentCardNotConfiguredError`, which is for an agent that declares one.
///
/// Scenario: bo's card, read; then `GetExtendedAgentCard` over JSON-RPC, and `GET
/// <agent>/extendedAgentCard` over HTTP+JSON.
///
/// Expected behavior:
/// - the card's `capabilities.extendedAgentCard` is `false`;
/// - JSON-RPC answers -32004, its `ErrorInfo` `UNSUPPORTED_OPERATION`;
/// - HTTP+JSON answers 400, its `ErrorInfo` `UNSUPPORTED_OPERATION`.
#[test]
fn no_extended_card_is_an_unsupported_operation() {
    let edge = edge();
    let card = edge
        .call("GET", &format!("{BO}/.well-known/agent-card.json"))
        .send();
    let rpc = edge.rpc(BO, "GetExtendedAgentCard", &json!({})).send();
    let rest = edge.call("GET", &format!("{BO}/extendedAgentCard")).send();

    assert_eq!(card.json()["capabilities"]["extendedAgentCard"], false);
    let error = error(&rpc, 200);
    assert_eq!(error["code"], -32004);
    assert_eq!(error["data"][0]["reason"], "UNSUPPORTED_OPERATION");
    assert_eq!(rest.status(), 400);
    assert_eq!(
        rest.json()["error"]["details"][0]["reason"],
        "UNSUPPORTED_OPERATION"
    );
}

/// A field named by the proto's own name is read as its JSON name in a body, as a `ProtoJSON` parser
/// reads it (ADR-001), and never in a query, which §11 holds to camelCase; one field named both
/// ways in one object is refused.
///
/// Scenario: `GetTask` of `task-1` over JSON-RPC with `history_length` 0, and with `historyLength`
/// 0; then over HTTP+JSON with the query `history_length=0`; then over JSON-RPC with both names.
///
/// Expected behavior:
/// - the two JSON-RPC answers are the same task, with no history;
/// - the query's `history_length` is no parameter of §11, and the task comes with its history;
/// - the last is refused -32602, naming `historyLength`.
#[test]
fn the_proto_s_names_are_read_in_a_body_and_not_in_a_query() {
    let edge = edge();
    let snake = edge
        .rpc(
            BO,
            "GetTask",
            &json!({ "id": "task-1", "history_length": 0 }),
        )
        .send();
    let camel = edge
        .rpc(
            BO,
            "GetTask",
            &json!({ "id": "task-1", "historyLength": 0 }),
        )
        .send();
    let query = edge
        .call("GET", &format!("{BO}/tasks/task-1?history_length=0"))
        .send();
    let twice = edge
        .rpc(
            BO,
            "GetTask",
            &json!({ "id": "task-1", "history_length": 0, "historyLength": 0 }),
        )
        .send();

    assert_eq!(snake.json()["result"], camel.json()["result"]);
    assert!(snake.json()["result"].get("history").is_none(), "{snake:?}");
    assert!(
        query.json()["history"]
            .as_array()
            .is_some_and(|history| !history.is_empty()),
        "{query:?}"
    );
    let error = error(&twice, 200);
    assert_eq!(error["code"], -32602);
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| message.contains("historyLength"))
    );
}

/// What a sender writes under `data` and `metadata` is kept as it came, its keys with `_` among
/// them, while the message's own fields named by the proto are read as their JSON names, over both
/// bindings; and a field of no name the proto has is ignored, never taken for another.
///
/// Scenario: the guest sends, over JSON-RPC and then over HTTP+JSON, a message named by the
/// proto, `message_id` and `parts`, with a part of data `{"key_x": 1, "a_b": {"c_d": 2}}` and
/// metadata `{"trace_id": "t-1"}`; then reads `task-1` over JSON-RPC beside a field `x_` and a
/// field `x`.
///
/// Expected behavior:
/// - what each send gave the machine is the part's data and the metadata with their keys as they
///   came;
/// - the read is answered the task: `x_` is no other spelling of `x`, and neither is a field.
#[test]
fn a_sender_s_own_keys_are_kept_and_a_name_of_no_field_is_ignored() {
    let free = json!({ "data": { "key_x": 1, "a_b": { "c_d": 2 } } });
    let metadata = json!({ "trace_id": "t-1" });
    let message = json!({
        "message_id": "m1",
        "role": "ROLE_USER",
        "parts": [free],
        "metadata": metadata
    });
    let rpc = Edge::start(asked(0), development());
    let http = Edge::start(asked(0), development());

    rpc.rpc(BO, "SendMessage", &json!({ "message": message }))
        .send();
    (http.call("POST", &format!("{BO}/message:send")))
        .carrying(&json!({ "message": message }).to_string())
        .send();
    let read = edge()
        .rpc(BO, "GetTask", &json!({ "id": "task-1", "x_": 1, "x": 2 }))
        .send();

    for edge in [&rpc, &http] {
        let content = acts(edge)[0]["content"].clone();
        assert_eq!(content["parts"][0], free, "{content}");
        assert_eq!(content["metadata"], metadata, "{content}");
    }
    assert_eq!(read.status(), 200);
    assert_eq!(read.json()["result"]["id"], "task-1", "{read:?}");
}
