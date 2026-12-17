// SPDX-License-Identifier: Apache-2.0
//! A2A's two HTTP bindings, held to one result for each call, its errors paired as its
//! specification pairs them (A2A 1.0, §5.4); what is not served here; and what JSON-RPC alone can
//! get wrong.

use serde_json::{Value, json};

use crate::edge::{Answer, BO, Edge, development};
use crate::tasks::machine;

/// An edge where the guest is shown `task-1` at bo, with two messages.
pub fn edge() -> Edge {
    let joined = [("m2", "agent/bo", 120, "in which base?")];
    Edge::start(
        machine(&json!({ "position": "input_required" }), &joined),
        development(),
    )
}

/// Each call of one table gives one result over both bindings: equal tasks, and errors paired as
/// A2A pairs them.
///
/// Scenario: `GetTask` of `task-1` with no length, with 0 and with 1; of `task-9`; with a length of
/// -1 and of `x`; and of `task-1` in version 0.3 and in none; each over both bindings.
///
/// Expected behavior:
/// - the three tasks are equal;
/// - each error has the same message and the same details, its JSON-RPC code beside its HTTP status
///   and that status's name: -32001 and 404, -32602 and 400 twice, and -32009 and 400 twice;
/// - every JSON-RPC answer is 200, as `application/json`.
#[test]
fn both_bindings_give_one_result() {
    let edge = edge();
    let table = [
        ("task-1", None, Some("1.0")),
        ("task-1", Some(json!(0)), Some("1.0")),
        ("task-1", Some(json!(1)), Some("1.0.4")),
        ("task-9", None, Some("1.0")),
        ("task-1", Some(json!(-1)), Some("1.0")),
        ("task-1", Some(json!("x")), Some("1.0")),
        ("task-1", None, Some("0.3")),
        ("task-1", None, None),
    ];

    let came = table.map(|(id, length, version)| {
        let mut params = json!({ "id": id });
        let mut path = format!("{BO}/tasks/{id}");
        if let Some(length) = length {
            let written = length
                .as_str()
                .map_or_else(|| length.to_string(), str::to_owned);
            path = format!("{path}?historyLength={written}");
            params["historyLength"] = length;
        }
        [edge.call("GET", &path), edge.rpc(BO, "GetTask", &params)].map(|call| match version {
            Some(version) => call.with("a2a-version", version).send(),
            None => call.without("a2a-version").send(),
        })
    });

    let mut errors = Vec::new();
    for [rest, rpc] in &came {
        assert_eq!(
            (rpc.status(), rpc.header("content-type")),
            (200, Some("application/json"))
        );
        let (plain, wrapped) = (rest.json(), rpc.json());
        assert_eq!(
            (&wrapped["jsonrpc"], &wrapped["id"]),
            (&json!("2.0"), &json!(1))
        );
        if rest.status() == 200 {
            assert_eq!(wrapped["result"], plain);
            continue;
        }
        let (one, other) = (&plain["error"], &wrapped["error"]);
        assert_eq!(one["code"], rest.status());
        assert_eq!(
            (&one["message"], &one["details"]),
            (&other["message"], &other["data"])
        );
        errors.push((
            other["code"].as_i64().unwrap(),
            rest.status(),
            one["status"].clone(),
        ));
    }
    let due = [
        (-32001, 404, "NOT_FOUND"),
        (-32602, 400, "INVALID_ARGUMENT"),
        (-32602, 400, "INVALID_ARGUMENT"),
        (-32009, 400, "FAILED_PRECONDITION"),
        (-32009, 400, "FAILED_PRECONDITION"),
    ];
    assert_eq!(
        errors,
        due.map(|(code, http, status)| (code, http, json!(status)))
    );
}

/// A call that states no version, and one that states an empty one, are read as version 0.3, which
/// munus does not speak, on both bindings alike and whatever it asks (A2A 1.0, §3.6.2).
///
/// Scenario: `GetTask` of `task-1`, `ListTasks`, `CancelTask` of `task-1` and `SendMessage`, each
/// with no `A2A-Version` and with an empty one, over both bindings.
///
/// Expected behavior:
/// - each is refused `VersionNotSupportedError`: -32009 over JSON-RPC, in a 200, and 400
///   `FAILED_PRECONDITION` over HTTP+JSON, with the same message;
/// - the machine is asked nothing.
#[test]
fn no_version_and_an_empty_one_are_read_as_0_3_and_refused() {
    let edge = edge();
    let sent = json!({ "message": { "messageId": "m7", "role": "ROLE_USER", "parts": [{ "text": "x" }] } });
    let calls = || {
        [
            (
                edge.call("GET", &format!("{BO}/tasks/task-1")),
                edge.rpc(BO, "GetTask", &json!({ "id": "task-1" })),
            ),
            (
                edge.call("GET", &format!("{BO}/tasks")),
                edge.rpc(BO, "ListTasks", &json!({})),
            ),
            (
                edge.call("POST", &format!("{BO}/tasks/task-1:cancel"))
                    .carrying("{}"),
                edge.rpc(BO, "CancelTask", &json!({ "id": "task-1" })),
            ),
            (
                edge.call("POST", &format!("{BO}/message:send"))
                    .carrying(&sent.to_string()),
                edge.rpc(BO, "SendMessage", &sent),
            ),
        ]
    };

    for version in [None, Some("")] {
        for (rest, rpc) in calls() {
            let [rest, rpc] = [rest, rpc].map(|call| match version {
                Some(version) => call.with("a2a-version", version).send(),
                None => call.without("a2a-version").send(),
            });
            let (plain, wrapped) = (rest.json(), rpc.json());
            assert_eq!((rest.status(), rpc.status()), (400, 200), "{rest:?}");
            assert_eq!(
                (&plain["error"]["status"], &wrapped["error"]["code"]),
                (&json!("FAILED_PRECONDITION"), &json!(-32009))
            );
            assert_eq!(plain["error"]["message"], wrapped["error"]["message"]);
        }
    }
    assert_eq!(edge.machine.asked(), []);
}

/// What the edge does not serve says so, by A2A's own error, on both bindings, and asks the machine
/// nothing.
///
/// Scenario: each other operation of A2A over both bindings: the extended card, and the four on push
/// notifications.
///
/// Expected behavior:
/// - the first is `UNSUPPORTED_OPERATION`, and each of the four
///   `PUSH_NOTIFICATION_NOT_SUPPORTED`, 400 over HTTP+JSON and in a 200 over JSON-RPC;
/// - the machine is asked nothing.
#[test]
fn what_is_not_served_says_so_on_both_bindings() {
    let edge = edge();
    let configs = "/tasks/task-1/pushNotificationConfigs";
    let rest = [
        ("GET", "/extendedAgentCard".to_owned()),
        ("POST", configs.to_owned()),
        ("GET", format!("{configs}/c1")),
        ("GET", configs.to_owned()),
        ("DELETE", format!("{configs}/c1")),
    ];
    let rpc = [
        "GetExtendedAgentCard",
        "CreateTaskPushNotificationConfig",
        "GetTaskPushNotificationConfig",
        "ListTaskPushNotificationConfigs",
        "DeleteTaskPushNotificationConfig",
    ];

    let rest = rest.map(|(method, path)| {
        let answer = edge
            .call(method, &format!("{BO}{path}"))
            .carrying("{}")
            .send();
        (
            answer.status(),
            answer.json()["error"]["details"][0]["reason"].clone(),
        )
    });
    let rpc = rpc.map(|method| {
        let answer = edge.rpc(BO, method, &json!({})).send();
        (
            answer.status(),
            answer.json()["error"]["data"][0]["reason"].clone(),
        )
    });

    let (unsupported, push) = (
        json!("UNSUPPORTED_OPERATION"),
        json!("PUSH_NOTIFICATION_NOT_SUPPORTED"),
    );
    let due = |status: u16, first: usize, all: usize| -> Vec<(u16, Value)> {
        (0..all)
            .map(|at| if at < first { &unsupported } else { &push })
            .map(|reason| (status, reason.clone()))
            .collect()
    };
    assert_eq!(rest.to_vec(), due(400, 1, 5));
    assert_eq!(rpc.to_vec(), due(200, 1, 5));
    assert_eq!(edge.machine.asked(), []);
}

/// A body that is no call of JSON-RPC, an operation no A2A has, a method its path does not take and
/// a body past its bound are each refused in the form of what was read of them.
///
/// Scenario: on an agent's own URL, a body that is no JSON, a list of calls, a call with no id and
/// one of a method nobody has, its id a text; then `PUT` on that URL; a path under it that names no
/// operation; and a body of two mebibytes.
///
/// Expected behavior:
/// - the first four are answered 200 with the codes -32700, -32600 twice and -32601, the last with
///   its own id and the others with `null`;
/// - the others are answered as HTTP: 405 naming `POST`, 404, and 413.
#[test]
fn a_call_that_is_none_is_refused_in_its_own_form() {
    let edge = edge();
    let bodies = [
        "{",
        r#"[{"jsonrpc":"2.0","id":1,"method":"GetTask"}]"#,
        r#"{"jsonrpc":"2.0","method":"GetTask"}"#,
        r#"{"jsonrpc":"2.0","id":"seven","method":"tasks/get"}"#,
    ];

    let rpc = bodies.map(|body| {
        let answer = edge.call("POST", BO).carrying(body).send();
        let json = answer.json();
        (
            answer.status(),
            json["error"]["code"].clone(),
            json["id"].clone(),
        )
    });
    let put = edge.call("PUT", BO).send();
    let nowhere = edge.call("GET", &format!("{BO}/tasks/task-1/more")).send();
    let long = edge
        .call("POST", BO)
        .carrying(&"a".repeat(2 * wire::BODY_BOUND))
        .send();

    let due = |code: i32, id: Value| (200, json!(code), id);
    assert_eq!(
        rpc,
        [
            due(-32700, Value::Null),
            due(-32600, Value::Null),
            due(-32600, Value::Null),
            due(-32601, json!("seven")),
        ]
    );
    assert_eq!((put.status(), put.header("allow")), (405, Some("POST")));
    let statuses = [&nowhere, &long].map(Answer::status);
    assert_eq!(statuses, [404, 413]);
}
