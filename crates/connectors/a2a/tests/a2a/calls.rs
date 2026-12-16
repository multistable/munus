// SPDX-License-Identifier: Apache-2.0
//! Each operation as the agent reads it, byte for byte, against the specification's text: over
//! JSON-RPC, a `POST` to the interface whose `method` is the operation (§9); over HTTP+JSON, a
//! `POST` to `/message:send`, a `GET` of `/tasks/<id>` and a `POST` to `/tasks/<id>:cancel` (§11);
//! every one with `A2A-Version: 1.0` (§3.6.1) and the credential's header. What each answer is
//! read as: a task, a JSON-RPC error, another status, or no shape.

use munus_a2a::a2a::{Message, Part, PartContent, Role, SendMessageResponse};
use munus_a2a::{Binding, Failed};
use serde_json::{Value, json};

use crate::scripted::{Heard, Scripted, run};

/// A task the agent answers: `t-1` of the context `c-1`, in `state`.
fn task(state: &str) -> Value {
    json!({ "id": "t-1", "contextId": "c-1", "status": { "state": state } })
}

/// The answers of JSON-RPC to the three calls, in turn: the result `{"task": ...}` submitted, then
/// the task working, then canceled.
fn results() -> Vec<(u16, String)> {
    [
        json!({ "jsonrpc": "2.0", "id": 1, "result": { "task": task("TASK_STATE_SUBMITTED") } }),
        json!({ "jsonrpc": "2.0", "id": 2, "result": task("TASK_STATE_WORKING") }),
        json!({ "jsonrpc": "2.0", "id": 3, "result": task("TASK_STATE_CANCELED") }),
    ]
    .iter()
    .map(|answer| (200, answer.to_string()))
    .collect()
}

/// The message `m-1` of the user, saying `hello`.
fn hello() -> Message {
    Message {
        message_id: "m-1".to_owned(),
        context_id: None,
        task_id: None,
        role: Role::User,
        parts: vec![Part {
            content: PartContent::Text("hello".to_owned()),
            metadata: None,
            filename: None,
            media_type: None,
        }],
        metadata: None,
        extensions: None,
        reference_task_ids: None,
    }
}

/// The three operations over JSON-RPC: each a `POST` to the interface's URL, with `A2A-Version:
/// 1.0`, JSON, and the credential's header, whose body names the operation as its `method` and
/// carries its request as `params`; a message asks to be answered at once.
///
/// Scenario: an agent at `/a2a` that answers every call with the result `{"task": ...}`, then a
/// task, then a task canceled; the client, with a bearer, sends `m-1`, reads `t-1` with two
/// messages of history, and cancels it.
///
/// Expected behavior:
/// - the send is answered the task `t-1`, submitted; the read `t-1`, working; the cancel `t-1`,
///   canceled;
/// - the agent read three `POST /a2a`, each with `a2a-version: 1.0`, `content-type:
///   application/json` and `authorization: Bearer s3cret`, of JSON-RPC 2.0 with the methods
///   `SendMessage`, `GetTask` and `CancelTask`, their ids 1, 2 and 3;
/// - the send's params hold `m-1`, `ROLE_USER`, its text, and `returnImmediately: true`; the
///   read's `{"id":"t-1","historyLength":2}`; the cancel's `{"id":"t-1"}`.
#[test]
fn the_operations_over_json_rpc_are_the_specification_s_bytes() {
    let scripted = Scripted::answering(results());
    let agent = scripted.agent(
        "/a2a",
        Binding::JsonRpc,
        Some(("authorization", "Bearer s3cret")),
    );

    let (sent, read, canceled) = run(async {
        (
            agent.send(hello()).await,
            agent.task("t-1", Some(2)).await,
            agent.cancel("t-1").await,
        )
    });

    let Ok(SendMessageResponse::Task(sent)) = sent else {
        panic!("the send came to {sent:?}");
    };
    let states = [&sent, &read.unwrap(), &canceled.unwrap()]
        .map(|task| serde_json::to_value(&task.status.state).unwrap());
    assert_eq!(sent.id, "t-1");
    assert_eq!(
        states,
        [
            "TASK_STATE_SUBMITTED",
            "TASK_STATE_WORKING",
            "TASK_STATE_CANCELED"
        ]
        .map(Value::from)
    );
    let heard = scripted.heard();
    let bodies: Vec<Value> = heard.iter().map(Heard::json).collect();
    let heads: Vec<(&str, [Option<&str>; 3])> = (heard.iter())
        .map(|heard| {
            (
                heard.line.as_str(),
                ["a2a-version", "content-type", "authorization"].map(|name| heard.header(name)),
            )
        })
        .collect();
    let calls: Vec<Value> = (bodies.iter())
        .map(|body| json!([body["jsonrpc"], body["id"], body["method"]]))
        .collect();
    let each = (
        "POST /a2a HTTP/1.1",
        [Some("1.0"), Some("application/json"), Some("Bearer s3cret")],
    );
    assert_eq!(heads, [each; 3]);
    assert_eq!(
        calls,
        [
            json!(["2.0", 1, "SendMessage"]),
            json!(["2.0", 2, "GetTask"]),
            json!(["2.0", 3, "CancelTask"])
        ]
    );
    let message = &bodies[0]["params"]["message"];
    assert_eq!(
        (
            &message["messageId"],
            &message["role"],
            &message["parts"][0]["text"]
        ),
        (&json!("m-1"), &json!("ROLE_USER"), &json!("hello"))
    );
    assert_eq!(
        bodies[0]["params"]["configuration"]["returnImmediately"],
        json!(true)
    );
    assert_eq!(
        bodies[1]["params"],
        json!({ "id": "t-1", "historyLength": 2 })
    );
    assert_eq!(bodies[2]["params"], json!({ "id": "t-1" }));
}

/// The three operations over HTTP+JSON: a `POST` of the request to `/message:send`, a `GET` of
/// `/tasks/<id>` with `historyLength` in the query, and a `POST` to `/tasks/<id>:cancel`, the id
/// written as one segment; each with `A2A-Version: 1.0` and the API key's header.
///
/// Scenario: an agent at `/a2a/` that answers `{"task": ...}`, then a task, then a task canceled;
/// the client, with the API key `x-agent-key`, sends `m-1`, reads `t 1/2` with two messages of
/// history, and cancels it.
///
/// Expected behavior:
/// - the agent read `POST /a2a/message:send`, `GET /a2a/tasks/t%201%2F2?historyLength=2` with no
///   body, and `POST /a2a/tasks/t%201%2F2:cancel`, each with `a2a-version: 1.0` and
///   `x-agent-key: s3cret`;
/// - the send's body is the request itself, its message `m-1`, asking to be answered at once.
#[test]
fn the_operations_over_http_json_are_the_specification_s_bytes() {
    let answers = vec![
        (
            200,
            json!({ "task": task("TASK_STATE_SUBMITTED") }).to_string(),
        ),
        (200, task("TASK_STATE_WORKING").to_string()),
        (200, task("TASK_STATE_CANCELED").to_string()),
    ];
    let scripted = Scripted::answering(answers);
    let agent = scripted.agent("/a2a/", Binding::Rest, Some(("x-agent-key", "s3cret")));

    let (sent, read, canceled) = run(async {
        (
            agent.send(hello()).await,
            agent.task("t 1/2", Some(2)).await,
            agent.cancel("t 1/2").await,
        )
    });

    assert!(matches!(sent, Ok(SendMessageResponse::Task(_))), "{sent:?}");
    assert_eq!(
        (read.map(|task| task.id), canceled.map(|task| task.id)),
        (Ok("t-1".to_owned()), Ok("t-1".to_owned()))
    );
    let heard = scripted.heard();
    let lines: Vec<&str> = heard.iter().map(|heard| heard.line.as_str()).collect();
    assert_eq!(
        lines,
        [
            "POST /a2a/message:send HTTP/1.1",
            "GET /a2a/tasks/t%201%2F2?historyLength=2 HTTP/1.1",
            "POST /a2a/tasks/t%201%2F2:cancel HTTP/1.1"
        ]
    );
    for heard in &heard {
        assert_eq!(
            [heard.header("a2a-version"), heard.header("x-agent-key")],
            [Some("1.0"), Some("s3cret")]
        );
    }
    assert_eq!(heard[1].body, "");
    let sent = heard[0].json();
    assert_eq!(
        (
            &sent["message"]["messageId"],
            &sent["configuration"]["returnImmediately"]
        ),
        (&json!("m-1"), &json!(true))
    );
}

/// What a call that is not answered its operation's shape fails with: a JSON-RPC error its code and
/// message; another status its status and body; and a body of no shape what the reader said.
///
/// Scenario: an agent over JSON-RPC that answers an error of the code -32001, then one over
/// HTTP+JSON that answers 404, then one that answers 200 with a body that is no task; each read
/// for `t-1`.
///
/// Expected behavior:
/// - rejected, -32001, `Task not found`; refused, 404; not the shape.
#[test]
fn an_answer_of_no_task_is_read_as_what_it_is() {
    let error = json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32001, "message": "Task not found" } });
    let rejecting = Scripted::answering(vec![(200, error.to_string())]);
    let refusing =
        Scripted::answering(vec![(404, json!({ "error": { "code": 404 } }).to_string())]);
    let shapeless = Scripted::answering(vec![(200, json!({ "nothing": true }).to_string())]);

    let (rejected, refused, unshaped) = run(async {
        (
            rejecting
                .agent("/a2a", Binding::JsonRpc, None)
                .task("t-1", None)
                .await,
            refusing
                .agent("/a2a", Binding::Rest, None)
                .task("t-1", None)
                .await,
            shapeless
                .agent("/a2a", Binding::Rest, None)
                .task("t-1", None)
                .await,
        )
    });

    assert_eq!(
        rejected,
        Err(Failed::Rejected {
            code: -32001,
            message: "Task not found".to_owned()
        })
    );
    assert!(
        matches!(refused, Err(Failed::Refused { status: 404, .. })),
        "{refused:?}"
    );
    assert!(
        matches!(unshaped, Err(Failed::NotTheShape(_))),
        "{unshaped:?}"
    );
}
