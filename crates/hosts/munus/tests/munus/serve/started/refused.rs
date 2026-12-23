// SPDX-License-Identifier: Apache-2.0
//! What the log of the built program says of an act its plane refused: one line, `act.refused`,
//! with no word its caller chose; none for a call refused before it reads as an act; and over A2A,
//! a new caller's first act, which the edge makes again once it takes the caller's seat.

use serde_json::{Value, json};

use super::super::running::{RULE, Running, act, dev, registration};
use super::answered;
use crate::a2a::BO;
use crate::a2a::sends::{at, posted, sending};

/// What a caller chose, planted wherever one may write: an act's id, a seat's role and key, and a
/// text.
const MARKED: &str = "marked-7e2a";

/// Returns each line of `text`, a log, of a refused act, of an act landed as `a2a`, and each
/// `caller.unseated`, as its name and the fields `act`, `as` and `reason`.
fn guests(text: &str) -> Vec<Value> {
    (text.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| {
            let name = &line["event"];
            name == "act.refused" || name == "caller.unseated" || line["as"] == "a2a"
        })
        .map(|line| json!([line["event"], line["act"], line["as"], line["reason"]]))
        .collect()
}

/// Returns the lines `running` has written of a caller over A2A, as [`guests`] gives them, once it
/// has written `count` of them.
fn said(running: &Running, count: usize) -> Vec<Value> {
    guests(&running.out_when(|text| guests(text).len() >= count))
}

/// Returns the status line of `running`'s answer to `body` posted to `path` with `token`, as the
/// principal `who`.
fn status(running: &Running, (path, token, who): (&str, &str, &str), body: &str) -> String {
    let head = format!(
        "POST {path} HTTP/1.1\r\nhost: 127.0.0.1:PORT\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    let answer = answered(running, &head, body.as_bytes());
    answer.lines().next().unwrap_or_default().to_owned()
}

/// An act the plane refused is said one line, with its space, its word, the digest of its id, and
/// the refusal's code, reason and who can clear it, and no word its caller chose, not even the
/// role its seat names; a call refused before it reads as an act is said none.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent` and
/// ana registered. Ana sends, as `marked-7e2a/bo-marked-7e2a`, a seat of a role nobody declared,
/// under the id
/// `a1-marked-7e2a`, a message to `agent/ana` that says `marked-7e2a`. Then four calls that never
/// read as an act: a body that is no JSON, a post to a route the server has not, a valid act with
/// a token that is not the server's, and an act made as `agent`, a seat with no key. Last, ana
/// sends the same message as `agent/cy`, which she does not hold either, under the id `last`,
/// whose line, once written, follows every line told before it.
///
/// Expected behavior:
/// - each send is answered 409, and no other call is answered a success;
/// - the log's `act.refused` lines are two, asserted whole and with no `as`: the first send, its id
///   by its digest, refused `not_holder`, of the code `refused`, the caller's to clear; then the
///   last;
/// - the marked text is nowhere in what the server wrote.
#[test]
fn a_refused_act_is_said_one_line_with_no_word_its_caller_chose() {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let acts_path = "/v1/spaces/dev/acts";
    let id = format!("a1-{MARKED}");
    let sent = format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"{MARKED}/bo-{MARKED}"}},"declared":["agent/ana"],"content":"{MARKED}"}}"#
    );
    let keyless =
        r#"{"id":"a2","act":"send","as":{"seat":"agent"},"declared":["agent/ana"],"content":"x"}"#;

    let refused = status(&running, (acts_path, &token, "ana"), &sent);
    let unread = [
        status(&running, (acts_path, &token, "ana"), "{"),
        status(&running, ("/v1/spaces/dev/nothing", &token, "ana"), &sent),
        status(&running, (acts_path, "dev_not-the-server-s", "ana"), &sent),
        status(&running, (acts_path, &token, "ana"), keyless),
    ];
    let last = sent
        .replace(&id, "last")
        .replace(&format!("{MARKED}/bo-{MARKED}"), "agent/cy");
    let fence = status(&running, (acts_path, &token, "ana"), &last);
    let text = running.out_when(|text| {
        text.contains(r#""reason":"not_holder""#)
            && text.matches(r#""event":"act.refused""#).count() >= 2
    });

    let written = format!("{text}{}", running.err());
    let lines: Vec<Value> = (written.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["event"] == "act.refused")
        .collect();
    let line = |id: &str| {
        json!({
            "event": "act.refused", "level": "info", "space": "dev", "act": "send",
            "id": wire::Content::new(json!(id)).digest().unwrap().as_str(), "code": "refused", "reason": "not_holder", "answers": "caller",
        })
    };
    assert!(refused.starts_with("HTTP/1.1 409"), "{refused}");
    assert!(fence.starts_with("HTTP/1.1 409"), "{fence}");
    for answer in &unread {
        assert!(!answer.starts_with("HTTP/1.1 2"), "{answer}");
    }
    assert_eq!(lines, [line(&id), line("last")]);
    assert!(!written.contains(MARKED), "{written}");
}

/// A new caller's first send over A2A is said refused, then its seat's take and the send made
/// again are each said landed.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` and `a2a`, and bo
/// registered; ana, who never registered, sends `m1` to bo over JSON-RPC, answered at once.
///
/// Expected behavior:
/// - the send is answered a task;
/// - the log's lines of the caller's acts are, in order: the send refused `not_holder` as `a2a`, the take of
///   ana's seat landed as `a2a`, and the send landed as `a2a`.
#[test]
fn a_new_caller_s_first_send_over_a2a_is_said_refused_then_made_again() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, crate::a2a::GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": sending("m1", "status?") });

    let (_, answer) = posted(&at(&running), "ana", (BO, &body));

    let lines = said(&running, 3);
    assert!(answer["result"]["task"]["id"].is_string(), "{answer}");
    assert_eq!(
        lines,
        [
            json!(["act.refused", "send", null, "not_holder"]),
            json!(["act.landed", "take", "a2a", null]),
            json!(["act.landed", "send", "a2a", null]),
        ]
    );
}

/// A caller over A2A whose seat cannot be taken, its role undeclared, is said refused twice, its
/// act and the take of its seat, and unseated.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` alone, and bo
/// registered; ana sends `m1` to bo over JSON-RPC.
///
/// Expected behavior:
/// - the send is answered an error;
/// - the log's lines of the caller's acts are, in order: the send refused `not_holder` as `a2a`, the take of
///   ana's seat refused `undeclared` as `a2a`, and `caller.unseated`.
#[test]
fn a_caller_over_a2a_whose_seat_cannot_be_taken_is_said_refused_twice_and_unseated() {
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": sending("m1", "status?") });

    let (_, answer) = posted(&at(&running), "ana", (BO, &body));

    let lines = said(&running, 3);
    assert!(answer["error"].is_object(), "{answer}");
    assert_eq!(
        lines,
        [
            json!(["act.refused", "send", null, "not_holder"]),
            json!(["act.refused", "take", null, "undeclared"]),
            json!(["caller.unseated", null, null, null]),
        ]
    );
}
