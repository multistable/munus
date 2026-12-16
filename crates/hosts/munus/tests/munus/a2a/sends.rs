// SPDX-License-Identifier: Apache-2.0
//! A message sent over A2A through the built program, over its own ledger: a caller's seat taken at
//! its first send; a retry under one message id, one task; and a seat whose registration was
//! released, taken again at the next send.

use std::io::Write as _;
use std::net::TcpStream;

use serde_json::{Value, json};

use super::{BO, GUESTS, a2a, answer};
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// What `who` is answered over JSON-RPC at bo's address for `method` with `params`, stating its
/// principal beside development's token.
fn rpc(running: &Running, who: &str, method: &str, params: &Value) -> Value {
    let token = running.ready().unwrap()["token"].clone();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let call = format!(
        "POST {BO} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        token.as_str().unwrap(),
        body.len()
    );
    let mut stream = TcpStream::connect(a2a(running)).unwrap();
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    answer(&mut stream).1
}

/// The request of ana's message `id`, which says `text`, answered at once.
fn sending(id: &str, text: &str) -> Value {
    json!({
        "message": { "messageId": id, "role": "ROLE_USER", "parts": [{ "text": text }] },
        "configuration": { "returnImmediately": true }
    })
}

/// A caller that attends no seat has its seat taken at its first send; a retry under one message
/// id is one act, and finds one task, and that id with another message is refused; and once its registration has ended, its next send takes the
/// seat again, so that no caller is left without one.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` and `a2a`, and bo
/// registered; ana, who never registered, sends `m1` to bo over JSON-RPC, answered at once, twice,
/// and then under `m1` another sum;
/// she then takes `a2a/ana` herself over `/v1`, a new start of the registration the edge took, and
/// releases it; and sends `m2`, which asks another sum.
///
/// Expected behavior:
/// - each `m1` is answered the same task, submitted, and `m1` saying another is refused `-32602`;
/// - ana's own take names the registration, and its release lands;
/// - `m2` is answered a second task, submitted.
#[test]
fn a_caller_s_seat_is_taken_at_its_first_send_and_again_once_its_registration_ended() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let ana = running.client("ana");

    let first = [0, 1].map(|_| {
        rpc(
            &running,
            "ana",
            "SendMessage",
            &sending("m1", "what is 2+2?"),
        )
    });
    let other = rpc(
        &running,
        "ana",
        "SendMessage",
        &sending("m1", "what is 5+5?"),
    );
    let taken = r#"{"id":"r1","act":"take","as":{"seat":"a2a/ana"},"declared":["a2a/ana"]}"#;
    let hold = ana.act(&dev(), &act(taken)).unwrap().opened[0].fact.clone();
    let release = format!(
        r#"{{"id":"r2","act":"release","as":{{"seat":"a2a/ana"}},"declared":[["hold","{}"]]}}"#,
        hold.as_str()
    );
    let released = ana.act(&dev(), &act(&release));
    let second = rpc(
        &running,
        "ana",
        "SendMessage",
        &sending("m2", "what is 3+3?"),
    );

    let task = |answer: &Value| {
        let task = &answer["result"]["task"];
        (task["id"].clone(), task["status"]["state"].clone())
    };
    let submitted = json!("TASK_STATE_SUBMITTED");
    assert_eq!(
        task(&first[0]),
        (first[0]["result"]["task"]["id"].clone(), submitted.clone()),
        "{}",
        first[0]
    );
    assert_eq!(task(&first[1]), task(&first[0]));
    assert_eq!(other["error"]["code"], -32602, "{other}");
    assert!(released.is_ok(), "{released:?}");
    assert_eq!(task(&second).1, submitted, "{second}");
    assert_ne!(task(&second).0, task(&first[0]).0);
}
