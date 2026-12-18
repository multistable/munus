// SPDX-License-Identifier: Apache-2.0
//! What each answer of an agent's is read as: one closed sum, the same from JSON-RPC and from
//! HTTP+JSON, of which only an agent out of reach may be called again; the time a message is
//! answered in, which is the caller's alone; and the words of a failure, which never hold the
//! agent's.

use std::time::Duration;

use munus_a2a::{Away, Binding, Credential, Failed, ForGood, Named};
use serde_json::{Value, json};

use crate::calls::hello;
use crate::scripted::{Scripted, run};

/// What an answer of `status` with `body` is read as by a read of the task `t-1` in `binding`.
fn read_as(binding: Binding, status: u16, body: &Value) -> Failed {
    let agent = Scripted::answering(vec![(status, body.to_string())]);
    run(agent.agent("/a2a", binding, None).task("t-1", None)).unwrap_err()
}

/// An error as JSON-RPC writes it, with `code` and the reason of A2A's `reason` in its data.
fn rpc(code: i64, reason: Option<&str>) -> Value {
    let mut error = json!({ "code": code, "message": "the agent's words" });
    if let Some(reason) = reason {
        error["data"] = json!([info(reason)]);
    }
    json!({ "jsonrpc": "2.0", "id": 1, "error": error })
}

/// An error as HTTP+JSON writes it, of `status`, with `reason` in its details.
fn rest(status: u16, reason: Option<&str>) -> Value {
    let mut error = json!({ "code": status, "message": "the agent's words" });
    if let Some(reason) = reason {
        error["details"] = json!([info(reason)]);
    }
    json!({ "error": error })
}

/// The detail of an error that names its `reason`.
fn info(reason: &str) -> Value {
    json!({ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": reason, "domain": "a2a-protocol.org" })
}

/// Refused for good, as `named`, with the agent's words.
fn refused(named: Named) -> Failed {
    Failed::ForGood(ForGood::Refused {
        named,
        said: Some("the agent's words".to_owned()),
    })
}

/// Out of reach, as the agent said by `named`.
const fn away(named: Named) -> Failed {
    Failed::Away(Away::Said(named))
}

/// Both bindings read an agent's answer as the same sum: a task it does not know, by the error's
/// name, or by a 404 of HTTP+JSON to a call that names the task; a refusal for good, by any other
/// error of A2A's or JSON-RPC's and any other 4xx; a credential refused, by 401 and 403; and an
/// agent out of reach, by `-32603`, 408, 429 and a 5xx, alone.
///
/// Scenario: a read of `t-1` answered each of these in turn: over JSON-RPC, the codes -32001,
/// -32004, -32602, -32603 and -32099, a 401 and a 503 with no error, and a 404; over HTTP+JSON,
/// a 404 that names `TASK_NOT_FOUND`, one that names nothing, a 400 that names
/// `UNSUPPORTED_OPERATION`, a 500 that names `INTERNAL_ERROR`, a 403, a 408, a 429, a 502, and a
/// 409 that names nothing; and over both, -32004's error under a status of 500.
///
/// Expected behavior:
/// - each is read as the case it is, named by A2A's own name, the code or the status.
#[test]
fn both_bindings_read_an_answer_as_one_sum() {
    let unsupported = Named::Error("UNSUPPORTED_OPERATION");
    let none = json!({});
    let over_rpc = [
        (200, rpc(-32_001, None)),
        (200, rpc(-32_004, None)),
        (200, rpc(-32_602, None)),
        (200, rpc(-32_603, None)),
        (200, rpc(-32_099, None)),
        (500, rpc(-32_004, Some("UNSUPPORTED_OPERATION"))),
        (401, none.clone()),
        (503, none.clone()),
        (404, none.clone()),
    ];
    let over_rest = [
        (404, rest(404, Some("TASK_NOT_FOUND"))),
        (404, none.clone()),
        (400, rest(400, Some("UNSUPPORTED_OPERATION"))),
        (500, rest(500, Some("INTERNAL_ERROR"))),
        (500, rest(500, Some("UNSUPPORTED_OPERATION"))),
        (403, none.clone()),
        (408, none.clone()),
        (429, none.clone()),
        (502, none),
        (409, rest(409, None)),
    ];

    let rpc_read = over_rpc.map(|(status, body)| read_as(Binding::JsonRpc, status, &body));
    let rest_read = over_rest.map(|(status, body)| read_as(Binding::Rest, status, &body));

    assert_eq!(
        rpc_read,
        [
            Failed::Unknown,
            refused(unsupported),
            refused(Named::Error("INVALID_PARAMS")),
            away(Named::Error("INTERNAL_ERROR")),
            refused(Named::Code(-32_099)),
            refused(unsupported),
            Failed::Credential(Credential::Refused),
            away(Named::Status(503)),
            Failed::ForGood(ForGood::Refused {
                named: Named::Status(404),
                said: None
            }),
        ]
    );
    assert_eq!(
        rest_read,
        [
            Failed::Unknown,
            Failed::Unknown,
            refused(unsupported),
            away(Named::Error("INTERNAL_ERROR")),
            refused(unsupported),
            Failed::Credential(Credential::Refused),
            away(Named::Status(408)),
            away(Named::Status(429)),
            away(Named::Status(502)),
            refused(Named::Status(409)),
        ]
    );
}

/// A 404 of HTTP+JSON to a message that names no task is no task unknown: the agent refused the
/// message, as for a wrong path.
///
/// Scenario: `m-1`, which names no task, then the same on the task `t-1`, each answered 404 with
/// no error.
///
/// Expected behavior:
/// - the first is refused for good, HTTP 404; the second is of a task unknown.
#[test]
fn a_404_says_a_task_is_unknown_only_to_a_call_that_names_one() {
    let missing = Scripted::answering(vec![(404, "{}".to_owned())]);
    let agent = missing.agent("/a2a", Binding::Rest, None);
    let mut on_a_task = hello();
    on_a_task.task_id = Some("t-1".to_owned());

    let (first, joined) = run(async { (agent.send(hello()).await, agent.send(on_a_task).await) });

    assert_eq!(
        first.unwrap_err(),
        Failed::ForGood(ForGood::Refused {
            named: Named::Status(404),
            said: None
        })
    );
    assert_eq!(joined.unwrap_err(), Failed::Unknown);
}

/// An answer in no shape is refused for good, and what is said of it names the shape wanted and
/// where its reader stopped, over both bindings, never a word of the agent's.
///
/// Scenario: a read of `t-1`, and a message, each answered over each binding a task whose status
/// says the marked words `jane doe 4711`, on its second line; the words of each failure, and its
/// debug form; then an answer of JSON-RPC with neither a result nor an error.
///
/// Expected behavior:
/// - each says what it is not, `a task` or `a task or a message`, and line 2, and neither it nor its
///   debug form holds the marked words;
/// - the last is unreadable too, at no place.
#[test]
fn an_unreadable_answer_is_named_by_its_shape_and_place_alone() {
    let task = "{\"id\":\"t-1\",\"contextId\":\"c-1\",\n\"status\":\"jane doe 4711\"}";
    let wrapped = |result: &str| format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{result}}}");
    let sent = format!("{{\"task\":{task}}}");
    let answering =
        |first: String, second: String| Scripted::answering(vec![(200, first), (200, second)]);
    let agents = [
        (answering(task.to_owned(), sent.clone()), Binding::Rest),
        (answering(wrapped(task), wrapped(&sent)), Binding::JsonRpc),
    ];

    let failed = agents.map(|(scripted, binding)| {
        let agent = scripted.agent("/a2a", binding, None);
        let read = run(agent.task("t-1", None)).unwrap_err();
        (read, run(agent.send(hello())).unwrap_err())
    });
    let neither = read_as(Binding::JsonRpc, 200, &json!({ "jsonrpc": "2.0", "id": 1 }));

    for (read, sent) in failed {
        for (failed, wanted) in [(read, "a task"), (sent, "a task or a message")] {
            let said = failed.to_string();
            let placed = format!("not {wanted}: line 2, column");
            assert!(said.contains(&placed), "{said}");
            assert!(!format!("{said} {failed:?}").contains("jane"), "{failed:?}");
        }
    }
    assert_eq!(
        neither,
        Failed::ForGood(ForGood::Unreadable {
            wanted: "a task",
            at: None
        })
    );
}

/// A message is waited for as long as its answer is wanted, past the time a read of a task is
/// given: an agent may answer with a message once its work is done.
///
/// Scenario: an agent that answers each call 600 ms after it came; a client that gives a read
/// 200 ms; a message, then a read of `t-1`.
///
/// Expected behavior:
/// - the message is answered, `done`; the read is out of reach, timed out.
#[test]
fn a_message_is_waited_for_past_the_time_of_a_read() {
    let done = json!({ "message": { "messageId": "a-1", "role": "ROLE_AGENT", "parts": [{ "text": "done" }] } });
    let slow = Scripted::pausing(Duration::from_millis(600), vec![(200, done.to_string())]);
    let agent = slow.agent_within("/a2a", Binding::Rest, Duration::from_millis(200));

    let (sent, read) = run(async { (agent.send(hello()).await, agent.task("t-1", None).await) });

    let sent = serde_json::to_value(sent.unwrap()).unwrap();
    assert_eq!(sent["message"]["parts"][0]["text"], "done", "{sent}");
    assert_eq!(
        read.unwrap_err(),
        Failed::Away(Away::Unanswered(egress::Unanswered::TimedOut))
    );
}
