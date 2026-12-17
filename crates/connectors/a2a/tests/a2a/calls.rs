// SPDX-License-Identifier: Apache-2.0
//! Each operation as the agent reads it, byte for byte, against the specification's text: over
//! JSON-RPC, a `POST` to the interface whose `method` is the operation (§9); over HTTP+JSON, a
//! `POST` to `/message:send`, a `GET` of `/tasks/<id>` and a `POST` to `/tasks/<id>:cancel` (§11);
//! every one with `A2A-Version: 1.0` (§3.6.1), the credential's header, and the interface's tenant
//! where it names one (§8.3.2).

use munus_a2a::Binding;
use munus_a2a::a2a::{Message, Part, PartContent, Role, SendMessageResponse};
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
pub fn hello() -> Message {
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
/// carries its request as `params`; a message asks to be answered at once, with no history.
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

/// An interface that names a tenant has it in every request, exactly as it came: over JSON-RPC as
/// `tenant` in the params of each, over HTTP+JSON as the first segment of each path; one that names
/// none has none.
///
/// Scenario: the interface `/a2a` of the tenant `acme west`, in each binding; the client sends
/// `m-1`, reads `t-1` and cancels it; then one with no tenant over JSON-RPC, sent `m-1`.
///
/// Expected behavior:
/// - over JSON-RPC, each call's params say `tenant`, `acme west`;
/// - over HTTP+JSON, the paths are `/a2a/acme%20west/message:send`, `.../tasks/t-1` and
///   `.../tasks/t-1:cancel`, and the message's body says the tenant too;
/// - the last one's params have no `tenant`.
#[test]
fn an_interface_s_tenant_is_in_every_request() {
    let answering = || Scripted::answering(vec![(200, "{}".to_owned())]);
    let (over_rpc, over_rest, plain) = (answering(), answering(), answering());
    for (scripted, binding) in [(&over_rpc, Binding::JsonRpc), (&over_rest, Binding::Rest)] {
        let agent = scripted.agent_of("acme west", "/a2a", binding);
        run(async {
            drop(agent.send(hello()).await);
            drop(agent.task("t-1", None).await);
            drop(agent.cancel("t-1").await);
        });
    }
    drop(run(plain
        .agent("/a2a", Binding::JsonRpc, None)
        .send(hello())));

    let tenants: Vec<Value> = (over_rpc.heard().iter())
        .map(|heard| heard.json()["params"]["tenant"].clone())
        .collect();
    let heard = over_rest.heard();
    let lines: Vec<&str> = heard.iter().map(|heard| heard.line.as_str()).collect();
    assert_eq!(tenants, ["acme west"; 3]);
    assert_eq!(
        lines,
        [
            "POST /a2a/acme%20west/message:send HTTP/1.1",
            "GET /a2a/acme%20west/tasks/t-1 HTTP/1.1",
            "POST /a2a/acme%20west/tasks/t-1:cancel HTTP/1.1"
        ]
    );
    assert_eq!(heard[0].json()["tenant"], "acme west");
    assert_eq!(plain.heard()[0].json()["params"].get("tenant"), None);
}

/// What a card's URL escapes stays as it came, in the card's own read and in every call: a munus
/// address whose key holds a `/` writes it `%2F`, and a path that lost it would name another.
///
/// Scenario: the card at `/a2a/dev/desk/cases%2F7/.well-known/agent-card.json` read; then the
/// interface `/a2a/dev/desk/cases%2F7`, in each binding, sent `m-1`.
///
/// Expected behavior:
/// - the card's `GET`, JSON-RPC's `POST` and HTTP+JSON's `POST` to `/message:send` each name
///   `/a2a/dev/desk/cases%2F7` as it came.
#[test]
fn a_url_s_escapes_are_called_as_they_came() {
    let scripted = Scripted::answering(vec![(200, "{}".to_owned())]);
    let path = "/a2a/dev/desk/cases%2F7";
    let egress = egress::Egress::new(
        egress::Policy::read(&["127.0.0.1"]).unwrap(),
        egress::Caps::STANDARD,
    );
    let url = scripted.url(&format!("{path}/.well-known/agent-card.json"));

    run(async {
        let within = std::time::Duration::from_secs(3);
        drop(munus_a2a::card::read(&egress, &url, within).await);
        for binding in [Binding::JsonRpc, Binding::Rest] {
            drop(scripted.agent(path, binding, None).send(hello()).await);
        }
    });

    let lines: Vec<String> = (scripted.heard().into_iter())
        .map(|heard| heard.line)
        .collect();
    assert_eq!(
        lines,
        [
            "GET /a2a/dev/desk/cases%2F7/.well-known/agent-card.json HTTP/1.1",
            "POST /a2a/dev/desk/cases%2F7 HTTP/1.1",
            "POST /a2a/dev/desk/cases%2F7/message:send HTTP/1.1"
        ]
    );
}
