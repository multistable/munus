// SPDX-License-Identifier: Apache-2.0
//! A task as A2A writes one: its state at each position and ending, the message of its status, its
//! one conversation, its history and its artifact; and in `lists`, the tasks a caller sent to an
//! agent, listed.

mod extensions;
mod lists;

use serde_json::{Value, json};

use crate::edge::{BO, Edge, development};
use crate::scripted::Scripted;

/// The seat of the caller, who states nobody.
const GUEST: &str = "a2a/guest";

/// A message of the wire, `id`, said by `author` at `at`, saying `text`, its act `act-<id>`; in the
/// thread `thread`.
pub fn message(id: &str, author: &str, (at, thread): (u64, &str), text: &str) -> String {
    json!({ "message": {
        "author": author, "text": text, "id": id, "act": format!("act-{id}"),
        "principal": "someone", "thread": thread, "at": at.to_string()
    }})
    .to_string()
}

/// A machine that shows the guest `task-1`, sent to bo as `m1`, whose fields `task` says more of,
/// and each of `joined`: an id, its author, when, and what it says.
pub fn machine(task: &Value, joined: &[(&str, &str, u64, &str)]) -> Scripted {
    let mut seen = json!({
        "position": "waiting", "unattended": true, "message": "m1", "from": GUEST,
        "to": "agent/bo", "opened_at": "100", "deadline": "86500"
    });
    if !joined.is_empty() {
        seen["joined_messages"] = joined.iter().map(|(id, _, _, _)| json!(id)).collect();
    }
    seen.as_object_mut()
        .unwrap()
        .extend(task.as_object().unwrap().clone());
    let machine = Scripted::default()
        .showing(
            GUEST,
            r#"{"task":"task-1"}"#,
            &json!({ "task": seen }).to_string(),
        )
        .showing(
            GUEST,
            r#"{"message":"m1"}"#,
            &message("m1", GUEST, (100, "m1"), "what is 2+2?"),
        );
    joined
        .iter()
        .fold(machine, |machine, (id, author, at, text)| {
            machine.showing(
                GUEST,
                &json!({ "message": id }).to_string(),
                &message(id, author, (*at, "task-1"), text),
            )
        })
}

/// Reads `task-1` at bo, as the guest, with `query`, and returns it.
pub fn read(machine: Scripted, query: &str) -> Value {
    let edge = Edge::start(machine, development());
    let answer = edge
        .call("GET", &format!("{BO}/tasks/task-1{query}"))
        .send();
    assert_eq!(
        (answer.status(), answer.header("content-type")),
        (200, Some("application/a2a+json")),
        "{answer:?}"
    );
    answer.json()
}

/// Opened, taken on, asked and ended: the seconds 100, 110, 120 and 130, as A2A writes a time.
const AT: [&str; 4] = [
    "1970-01-01T00:01:40Z",
    "1970-01-01T00:01:50Z",
    "1970-01-01T00:02:00Z",
    "1970-01-01T00:02:10Z",
];

/// Bo's one message in a task: what it asked, or its last word, or its answer.
const BO_S: [(&str, &str, u64, &str); 1] = [("m2", "agent/bo", 120, "4")];

/// The state of `task`, its time, its status's text and its artifacts, as the edge answers it.
fn stands(task: &Value, joined: &[(&str, &str, u64, &str)]) -> [Value; 4] {
    let read = read(machine(task, joined), "");
    let status = &read["status"];
    let said = &status["message"]["parts"][0]["text"];
    [
        &status["state"],
        &status["timestamp"],
        said,
        &read["artifacts"],
    ]
    .map(Value::clone)
}

/// Each position an open task may be at has its state and the time it came to it.
///
/// Scenario: a task at each position but `closed`, the one whose question is open with the message
/// of bo's that asks it, each read by its sender (§4.5; A2A 1.0, §4.1.3).
///
/// Expected behavior:
/// - gated, waiting, taken and set aside are submitted, as of when the task was opened; working is
///   working, as of when bo took it on; and one whose question is open requires input, as of when bo
///   asked, the question its status's message;
/// - no other has a message, and none has an artifact.
#[test]
fn an_open_task_s_position_is_its_state() {
    let [opened, taken_on, asked, _] = AT;
    let at = |position: &str, state: &str, time: &str| {
        let task = json!({ "position": position, "taken_on_at": "110" });
        let due = [json!(state), json!(time), Value::Null, Value::Null];
        assert_eq!(stands(&task, &[]), due, "{position}");
    };

    for position in ["gated", "waiting", "taken", "set_aside"] {
        at(position, "TASK_STATE_SUBMITTED", opened);
    }
    at("working", "TASK_STATE_WORKING", taken_on);
    let required = stands(&json!({ "position": "input_required" }), &BO_S);
    let due = [
        json!("TASK_STATE_INPUT_REQUIRED"),
        json!(asked),
        json!("4"),
        Value::Null,
    ];
    assert_eq!(required, due);
}

/// Each way a task ends has its state, its status's message and its artifact, as of when it ended.
///
/// Scenario: a task ended in each way one may end: answered, by its report, by attention, declined
/// and failed with bo's last word, gone, canceled by itself and at its conversation's close, and
/// expired; each read by its sender (§4.5; A2A 1.0, §4.1.3).
///
/// Expected behavior:
/// - each is in the state its row says, at the time it ended;
/// - the last word of a refusal is its status's message, and the one that expired says that its
///   deadline passed;
/// - the one that an answer ended has it as its one artifact, under the answer's id, and no other
///   has any.
#[test]
fn a_task_s_ending_is_its_state() {
    let expired = "The task's deadline passed before it was answered.";
    let rows = [
        ("completed", Some("answer"), true, "COMPLETED", None),
        ("completed", Some("report"), false, "COMPLETED", None),
        ("completed", Some("attention"), false, "COMPLETED", None),
        ("refused", Some("declined"), true, "REJECTED", Some("4")),
        ("refused", Some("failed"), true, "FAILED", Some("4")),
        ("refused", Some("gone"), false, "FAILED", None),
        ("canceled", None, false, "CANCELED", None),
        ("canceled", Some("at_the_close"), false, "CANCELED", None),
        ("expired", None, false, "FAILED", Some(expired)),
    ];

    for (ending, detail, spoke, state, says) in rows {
        let mut task = json!({ "position": "closed", "ending": ending, "ended_at": "130" });
        if let Some(detail) = detail {
            task["detail"] = json!(detail);
        }
        let answered = detail == Some("answer");
        if answered {
            task["answer"] = json!("m2");
        }
        let came = stands(&task, if spoke { &BO_S } else { &[] });
        let artifacts =
            answered.then(|| json!([{ "artifactId": "m2", "parts": [{ "text": "4" }] }]));
        let due = [
            json!(format!("TASK_STATE_{state}")),
            json!(AT[3]),
            json!(says),
            json!(artifacts),
        ];
        assert_eq!(came, due, "{ending} {detail:?}");
    }
}

/// The status's message is the last that the sender did not say, and where only the sender spoke
/// there is none.
///
/// Scenario: a task whose question is open, which bo asked twice, the guest replying after each; the
/// same read with no history, so that the one message read with the task beside its first is the
/// guest's reply, and bo's question is older than any it read; and one that bo declined after the
/// guest alone had spoken again.
///
/// Expected behavior:
/// - the first's status carries bo's second question, as the agent's, and its time, and so does
///   the second's, its question read alone;
/// - the third's carries none.
#[test]
fn the_holder_s_last_word_is_the_status_s_message() {
    let asked = [
        ("m2", "agent/bo", 120, "in which base?"),
        ("m3", GUEST, 121, "ten"),
        ("m4", "agent/bo", 122, "and which sign?"),
        ("m5", GUEST, 123, "plus"),
    ];

    let question = read(
        machine(&json!({ "position": "input_required" }), &asked),
        "",
    );
    let older = read(
        machine(&json!({ "position": "input_required" }), &asked),
        "?historyLength=0",
    );
    let refused = json!({ "position": "closed", "ending": "refused", "detail": "declined", "ended_at": "130" });
    let alone = read(machine(&refused, &asked[1..2]), "");

    assert_eq!(
        question["status"]["message"],
        json!({
            "messageId": "act-m4", "contextId": "m1", "taskId": "task-1", "role": "ROLE_AGENT",
            "parts": [{ "text": "and which sign?" }]
        })
    );
    assert_eq!(question["status"]["timestamp"], "1970-01-01T00:02:02Z");
    assert_eq!(older["status"], question["status"]);
    assert_eq!(alone["status"].get("message"), None);
}

/// A task is one conversation, the thread of the message that opened it, though each message that
/// joined it is in another thread of munus's; and each message carries the id its client gave it.
///
/// Scenario: a finished task read whole: the guest's message `m1`, in its own thread, then bo's
/// `m2` and the guest's `m3`, and bo's answer `m4`, each in the task's thread.
///
/// Expected behavior:
/// - the whole task is asserted: one `contextId` on it and on every message, the answer in no
///   history, each message's id its act's, and its role its author's.
#[test]
fn a_task_is_one_conversation_and_its_answer_an_artifact() {
    let joined = [
        ("m2", "agent/bo", 120, "in which base?"),
        ("m3", GUEST, 121, "ten"),
        ("m4", "agent/bo", 130, "4"),
    ];
    let task = json!({ "position": "closed", "ending": "completed", "detail": "answer", "answer": "m4", "ended_at": "130" });

    let read = read(machine(&task, &joined), "");

    let message = |id: &str, role: &str, text: &str| {
        json!({
            "messageId": format!("act-{id}"), "contextId": "m1", "taskId": "task-1", "role": role,
            "parts": [{ "text": text }]
        })
    };
    assert_eq!(
        read,
        json!({
            "id": "task-1",
            "contextId": "m1",
            "status": { "state": "TASK_STATE_COMPLETED", "timestamp": "1970-01-01T00:02:10Z" },
            "artifacts": [{ "artifactId": "m4", "parts": [{ "text": "4" }] }],
            "history": [
                message("m1", "ROLE_USER", "what is 2+2?"),
                message("m2", "ROLE_AGENT", "in which base?"),
                message("m3", "ROLE_USER", "ten")
            ]
        })
    );
}

/// A history is cut from its old end, and only what the answer carries is read.
///
/// Scenario: a task of sixty messages, its first and fifty-nine that joined it, read with no
/// `historyLength`, and with 0, 1, 2 and 99.
///
/// Expected behavior:
/// - with none it carries the newest fifty; with 0, no `history` at all; with 1 and 2 the newest
///   one and two; and with 99 all sixty;
/// - with 1 the machine is asked one read, of the task with its messages, which carries its first
///   message, which says its conversation, and the last.
#[test]
fn a_history_is_cut_from_its_old_end() {
    let ids: Vec<String> = (2..=60).map(|n| format!("m{n}")).collect();
    let joined: Vec<(&str, &str, u64, &str)> = ids
        .iter()
        .map(|id| (id.as_str(), GUEST, 110, "more"))
        .collect();
    let edge = Edge::start(machine(&json!({}), &joined), development());
    let history = |query: &str| {
        let task = edge
            .call("GET", &format!("{BO}/tasks/task-1{query}"))
            .send()
            .json();
        task.get("history").map(|history| {
            let said = history.as_array().unwrap();
            let of = |message: &Value| message["messageId"].as_str().unwrap().to_owned();
            (said.len(), of(&said[0]), of(&said[said.len() - 1]))
        })
    };

    let cut =
        |count: usize, first: &str| Some((count, format!("act-{first}"), "act-m60".to_owned()));
    assert_eq!(history(""), cut(50, "m11"));
    assert_eq!(history("?historyLength=0"), None);
    assert_eq!(history("?historyLength=2"), cut(2, "m59"));
    assert_eq!(history("?historyLength=99"), cut(60, "m1"));
    let before = edge.machine.asked().len();
    assert_eq!(history("?historyLength=1"), cut(1, "m60"));
    assert_eq!(edge.machine.asked().len() - before, 1);
}

/// A message's metadata, and a part's, come back in the order its sender gave their keys, the same
/// on every read, over both bindings: A2A's types hold a metadata as a map of no order.
///
/// Scenario: the guest's `m1`, kept as one part of text whose metadata is `{"z":1,"a":2}`, its
/// own metadata `{"z":"last","b":"first","a":"mid"}`; `task-1` read ten times over JSON-RPC and
/// ten over HTTP+JSON.
///
/// Expected behavior:
/// - each binding's ten bodies are the same bytes;
/// - each gives the part's metadata and the message's in the order they were sent.
#[test]
fn a_message_s_metadata_comes_back_in_the_order_it_was_sent() {
    let kept = json!({
        "parts": [{ "text": "what is 2+2?", "metadata": { "z": 1, "a": 2 } }],
        "metadata": { "z": "last", "b": "first", "a": "mid" }
    });
    let opening = json!({ "message": {
        "author": GUEST, "text": kept, "id": "m1", "act": "act-m1",
        "principal": "guest", "thread": "m1", "at": "100"
    }});
    let machine =
        machine(&json!({}), &[]).showing(GUEST, r#"{"message":"m1"}"#, &opening.to_string());
    let edge = Edge::start(machine, development());

    let rpc: Vec<String> = (0..10)
        .map(|_| {
            edge.rpc(BO, "GetTask", &json!({ "id": "task-1" }))
                .send()
                .body()
                .to_owned()
        })
        .collect();
    let http: Vec<String> = (0..10)
        .map(|_| {
            edge.call("GET", &format!("{BO}/tasks/task-1"))
                .send()
                .body()
                .to_owned()
        })
        .collect();

    for bodies in [&rpc, &http] {
        assert!(bodies.iter().all(|body| *body == bodies[0]), "{bodies:?}");
        let body = &bodies[0];
        assert!(body.contains(r#""metadata":{"z":1,"a":2}"#), "{body}");
        assert!(
            body.contains(r#""metadata":{"z":"last","b":"first","a":"mid"}"#),
            "{body}"
        );
    }
}
