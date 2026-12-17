// SPDX-License-Identifier: Apache-2.0
//! A message sent over A2A through the built program, over its own ledger: a caller's seat taken at
//! its first send; a retry under one message id, one task; a seat whose registration was released,
//! taken again at the next send; a new caller's first sends in flight together, each landing; a
//! message's own metadata, which the agent reads and the history gives back; and a whole number
//! past the limit in a message's data or its metadata, which the digest alone judges, refused as
//! the wire's reader refuses it.

use std::io::Write as _;
use std::net::{SocketAddr, TcpStream};

use serde_json::{Value, json};

use super::{BO, GUESTS, a2a, answer};
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// What `who` is answered over JSON-RPC at bo's address for `method` with `params`, stating its
/// principal beside development's token.
fn rpc(running: &Running, who: &str, method: &str, params: &Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    posted(&at(running), who, (BO, &body)).1
}

/// Where A2A is served by `running`, and the token a call carries there.
pub fn at(running: &Running) -> (SocketAddr, String) {
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    (a2a(running), token)
}

/// What `who` is answered, its status and its body, for `body` posted to `path` on A2A's port at
/// `address`, stating its principal beside development's token, `token`.
pub fn posted(
    (address, token): &(SocketAddr, String),
    who: &str,
    (path, body): (&str, &Value),
) -> (u16, Value) {
    let body = body.to_string();
    let call = format!(
        "POST {path} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    answer(&mut stream)
}

/// The request of ana's message `id`, which says `text`, answered at once.
pub fn sending(id: &str, text: &str) -> Value {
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

/// A new caller's first sends in flight together each land, whichever of them takes its seat:
/// none is refused for the seat another took meanwhile, over either binding.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` and `a2a`; twelve new
/// callers, `p0` to `p11`, one after another, each send four messages at once, answered at once, to
/// an address of its own, `agent/r<n>`: two over JSON-RPC, two over HTTP+JSON.
///
/// Expected behavior:
/// - each of the 48 sends is answered 200, a task, submitted;
/// - each caller's four tasks are four.
#[test]
fn a_new_caller_s_first_sends_in_flight_together_each_land() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }

    let at = at(&running);
    let answered: Vec<Vec<(u16, Value)>> = (0..12).map(|n| burst(&[&at, &at], n)).collect();

    assert_eq!(landed(&answered), landing(12));
}

/// A message's own metadata, a plain text's, is kept beside its parts: bo's pull shows it so, and
/// the task's history gives it back as it was sent, over either binding.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` and `a2a`, and bo
/// registered; ana sends bo `what is 2+2?` with the metadata `{"trace":"t-1"}`, answered at once,
/// over JSON-RPC, and `what is 3+3?` with `{"trace":"t-2"}` over HTTP+JSON; bo takes both tasks
/// and pulls them;
/// ana reads the first with `GetTask` over JSON-RPC and the second over HTTP+JSON.
///
/// Expected behavior:
/// - bo is shown each message as its parts with its metadata beside them;
/// - each history gives the message its text and its metadata as sent.
#[test]
fn a_message_s_metadata_reaches_its_agent_and_comes_back() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    let bo = running.client("bo");
    bo.act(&dev(), &registration("bo")).unwrap();
    let at = at(&running);
    let saying = |id: &str, text: &str, trace: &str| {
        let mut request = sending(id, text);
        request["message"]["metadata"] = json!({ "trace": trace });
        request
    };

    let rpc = json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": saying("m1", "what is 2+2?", "t-1") });
    let first = posted(&at, "ana", (BO, &rpc)).1["result"]["task"]["id"].clone();
    let path = format!("{BO}/message:send");
    let second =
        posted(&at, "ana", (&path, &saying("m2", "what is 3+3?", "t-2"))).1["task"]["id"].clone();
    let tasks = [&first, &second].map(|task| task.as_str().unwrap().to_owned());
    for task in &tasks {
        let take = format!(
            r#"{{"id":"take-{task}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
        );
        bo.act(&dev(), &act(&take)).unwrap();
    }
    let pull = json!({ "pull": { "as": { "seat": "agent/bo" }, "turn": "t1", "tasks": tasks } });
    let pulled = bo
        .signal(&dev(), &serde_json::from_value(pull).unwrap())
        .unwrap();
    let read = json!({ "jsonrpc": "2.0", "id": 1, "method": "GetTask", "params": { "id": first } });
    let over_rpc = posted(&at, "ana", (BO, &read)).1["result"]["history"][0].clone();
    let got = format!(
        "GET {BO}/tasks/{} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {}\r\nmunus-principal: ana\r\na2a-version: 1.0\r\n\r\n",
        tasks[1], at.1
    );
    let mut stream = TcpStream::connect(at.0).unwrap();
    stream.write_all(got.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    let over_http = answer(&mut stream).1["history"][0].clone();

    let shown = serde_json::to_value(&pulled).unwrap();
    let texts: Vec<Value> = (shown["pull"]["shown"].as_array().unwrap().iter())
        .map(|task| task["message"]["text"].clone())
        .collect();
    assert_eq!(
        texts,
        [
            json!({ "parts": [{ "text": "what is 2+2?" }], "metadata": { "trace": "t-1" } }),
            json!({ "parts": [{ "text": "what is 3+3?" }], "metadata": { "trace": "t-2" } }),
        ],
        "{shown}"
    );
    let given = |message: &Value| (message["parts"].clone(), message["metadata"].clone());
    assert_eq!(
        given(&over_rpc),
        (
            json!([{ "text": "what is 2+2?" }]),
            json!({ "trace": "t-1" })
        )
    );
    assert_eq!(
        given(&over_http),
        (
            json!([{ "text": "what is 3+3?" }]),
            json!({ "trace": "t-2" })
        )
    );
}

/// At A2A's door the digest alone judges a whole number past ±9007199254740991, which no reader
/// refuses there: a message that holds one, in its data or its metadata, is refused as the wire's
/// reader refuses it, A2A's error for a request that is malformed, naming the number, and opens
/// nothing; one within the limit opens a task.
///
/// Scenario: `munus serve` in development, where the owner declared `agent` and `a2a`, and bo
/// registered; ana sends bo over JSON-RPC, answered at once, a message whose one part is data that
/// holds 9007199254740992, then one of a text whose metadata holds -9007199254740992, then one
/// whose data holds 9007199254740991; then lists her tasks.
///
/// Expected behavior:
/// - each of the first two is answered A2A's error for invalid parameters, munus's `malformed`,
///   with the wire's message and fix, and in `said` what the wire's reader says of its number,
///   and no task;
/// - the third is answered a task, submitted;
/// - ana's tasks are that one task alone.
#[test]
fn at_a2a_s_door_the_digest_alone_judges_a_whole_number_past_the_limit() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let sending = |message: Value| json!({ "message": message, "configuration": { "returnImmediately": true } });
    let holding = |id: &str, count: u64| {
        sending(
            json!({ "messageId": id, "role": "ROLE_USER", "parts": [{ "data": { "count": count } }] }),
        )
    };
    let noting = sending(json!({
        "messageId": "m2", "role": "ROLE_USER", "parts": [{ "text": "hi" }],
        "metadata": { "count": -9_007_199_254_740_992_i64 }
    }));

    let past = rpc(
        &running,
        "ana",
        "SendMessage",
        &holding("m1", 9_007_199_254_740_992),
    );
    let noted = rpc(&running, "ana", "SendMessage", &noting);
    let within = rpc(
        &running,
        "ana",
        "SendMessage",
        &holding("m3", 9_007_199_254_740_991),
    );
    let listed = rpc(&running, "ana", "ListTasks", &json!({}));

    let reason = wire::Reason::Malformed;
    for (answer, number) in [(&past, "9007199254740992"), (&noted, "-9007199254740992")] {
        let error = &answer["error"];
        let said = format!(
            "the number `{number}` is a whole number past ±9007199254740991, which travels as a string"
        );
        assert_eq!(
            (&error["code"], &error["data"][0]["metadata"]),
            (
                &json!(-32602),
                &json!({ "reason": "malformed", "said": said })
            ),
            "{answer}"
        );
        let words = format!("{} {}", reason.message(), reason.fix());
        assert_eq!(error["message"], json!(words), "{answer}");
        assert_eq!(answer.get("result"), None, "{answer}");
    }
    let task = &within["result"]["task"];
    assert_eq!(task["status"]["state"], "TASK_STATE_SUBMITTED", "{within}");
    let ids = (listed["result"]["tasks"].as_array())
        .map(|tasks| tasks.iter().map(|listed| listed["id"].clone()).collect());
    assert_eq!(ids, Some(vec![task["id"].clone()]), "{listed}");
}

/// Returns what caller `p<n>`'s four first sends, made at once to `agent/r<n>`, each answered at
/// once, are each answered: the first and the third over JSON-RPC, the others over HTTP+JSON, the
/// first two to the edge at `edges[0]` and the others to the one at `edges[1]`, each its status and
/// its task's answer.
pub fn burst(edges: &[&(SocketAddr, String); 2], n: usize) -> Vec<(u16, Value)> {
    std::thread::scope(|scope| {
        let sends: Vec<_> = (0..4)
            .map(|k| {
                let (at, who) = (edges[k / 2], format!("p{n}"));
                scope.spawn(move || {
                    let agent = format!("/a2a/dev/agent/r{n}");
                    let request = sending(&format!("m{k}"), &format!("what is {k}+{n}?"));
                    if k % 2 == 0 {
                        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": request });
                        let (status, said) = posted(at, &who, (&agent, &body));
                        let result = said.get("result").cloned().unwrap_or(said);
                        (status, result)
                    } else {
                        posted(at, &who, (&format!("{agent}/message:send"), &request))
                    }
                })
            })
            .collect();
        sends.into_iter().map(|send| send.join().unwrap()).collect()
    })
}

/// Returns, for each caller's sends in `answered`, each one's status and its task's state, and how
/// many tasks they came to.
pub fn landed(answered: &[Vec<(u16, Value)>]) -> Vec<(Vec<(u16, Value)>, usize)> {
    (answered.iter())
        .map(|sends| {
            let states = (sends.iter())
                .map(|(status, result)| (*status, result["task"]["status"]["state"].clone()))
                .collect();
            let mut tasks: Vec<String> = (sends.iter())
                .map(|(_, result)| result["task"]["id"].to_string())
                .collect();
            tasks.sort();
            tasks.dedup();
            (states, tasks.len())
        })
        .collect()
}

/// What each of `callers` new callers' four sends at once come to where each lands: 200, a task
/// submitted, four tasks.
pub fn landing(callers: usize) -> Vec<(Vec<(u16, Value)>, usize)> {
    let submitted = (200, json!("TASK_STATE_SUBMITTED"));
    vec![(vec![submitted; 4], 4); callers]
}
