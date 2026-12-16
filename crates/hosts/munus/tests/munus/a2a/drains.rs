// SPDX-License-Identifier: Apache-2.0
//! A drain of the built program answers every call it holds as it then stands, a held send over
//! either binding of A2A and a wait of `/v1`, inside the drain's time, and touches no task; the
//! same send made again at the next start finds the same task.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::sends::at;
use super::{BO, GUESTS};
use crate::serve::drain::eventually;
use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// How long a drained server serves on, in seconds, as `listen.drain` says.
const DRAIN: &str = "1";

/// How long a call held at the signal may take to be answered: well inside the drain's second.
const INSIDE: Duration = Duration::from_millis(700);

/// Sends `request`, a whole HTTP request that asks its connection be closed after its answer, to
/// `address`, and keeps the connection to read the answer later.
fn sent(address: SocketAddr, request: &str) -> TcpStream {
    let mut connection = TcpStream::connect(address).unwrap();
    connection.write_all(request.as_bytes()).unwrap();
    connection
}

/// The answer that comes on `connection` within `within`: its status and its body, as JSON; none
/// where no whole answer came in that time.
fn answered(connection: &mut TcpStream, within: Duration) -> Option<(u16, Value)> {
    connection.set_read_timeout(Some(within)).unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let status = head.split(' ').nth(1)?.parse().ok()?;
    Some((status, serde_json::from_str(body).ok()?))
}

/// A request `POST path` of `body` to A2A's port, made by `who`, beside development's `token`.
fn a2a_request(token: &str, who: &str, (path, body): (&str, &Value)) -> String {
    let body = body.to_string();
    format!(
        "POST {path} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// ana's message `id` to bo, saying `text`, held until its task ends or asks unless `at_once`.
fn message(id: &str, text: &str, at_once: Timing) -> Value {
    json!({
        "message": { "messageId": id, "role": "ROLE_USER", "parts": [{ "text": text }] },
        "configuration": { "returnImmediately": at_once == Timing::AtOnce }
    })
}

/// Whether a send is answered at once or held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Timing {
    /// At once.
    AtOnce,
    /// Held.
    Held,
}

/// The id and the state of the task that an answer of either binding holds.
fn task_of(answer: &Value) -> (Value, Value) {
    let task = answer.get("result").unwrap_or(answer)["task"].clone();
    (task["id"].clone(), task["status"]["state"].clone())
}

/// A drain answers each call it holds as it then stands, inside the drain's time, a held send over
/// each binding of A2A and a wait of `/v1`, and touches no task; and the same sends made again at
/// the next start find the same tasks.
///
/// Scenario: the built program on a data directory, its drain a second; the owner declares `agent`
/// and `a2a`, and bo registers; ana sends bo `m1` over JSON-RPC and `m2` over HTTP+JSON, each to be
/// held until its task ends or asks, and bo holds a wait of ten seconds on the first task, over
/// `/v1`; the server is sent `SIGTERM`, and killed once the three are answered. Then the program
/// is started again on the same directory, and ana sends `m1` and `m2` again, each answered at
/// once.
///
/// Expected behavior:
/// - each of the three calls is answered 200 within 700 ms of the signal, inside the drain's second
///   and before its close: each send its task,
///   submitted, and the wait `not_ended`, the task as it stands, waiting;
/// - at the next start, `m1` and `m2` are answered their same two tasks, still submitted.
#[test]
fn a_drain_answers_each_held_call_as_it_stands_and_the_same_send_finds_its_task_again() {
    let data = missing("munus-a2a-drained");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut first = Running::start_with(&folder, &words, &[("MUNUS_LISTEN_DRAIN", DRAIN)]);
    for rule in [RULE, GUESTS] {
        first.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    first.client("bo").act(&dev(), &registration("bo")).unwrap();
    let (a2a, token) = at(&first);
    let rpc = |id: &str, timing| {
        let params = message(id, "what is 10+1?", timing);
        json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": params })
    };
    let rest = |id: &str, timing| message(id, "what is 10+2?", timing);
    let rest_path = format!("{BO}/message:send");
    let mut m1 = sent(
        a2a,
        &a2a_request(&token, "ana", (BO, &rpc("m1", Timing::Held))),
    );
    let mut m2 = sent(
        a2a,
        &a2a_request(&token, "ana", (&rest_path, &rest("m2", Timing::Held))),
    );
    let head = serde_json::from_value(
        json!({ "as": { "seat": "agent/bo" }, "of": { "head": "agent/bo" } }),
    );
    let head: wire::Read = head.unwrap();
    let tasks = || -> Vec<String> {
        let seen = serde_json::to_value(first.client("bo").read(&dev(), &head).unwrap()).unwrap();
        (seen["head"]["items"].as_array().unwrap().iter())
            .filter(|item| item["word"] == "task")
            .map(|item| item["fact"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        eventually(|| tasks().len() == 2),
        "the two sends did not land"
    );
    let tasks = tasks();
    let wait_body = json!({ "as": { "seat": "agent/bo" }, "of": { "task": tasks[0] } }).to_string();
    let mut wait = sent(
        first.address(),
        &format!(
            "POST /v1/spaces/dev/waits?seconds=10 HTTP/1.1\r\nhost: 127.0.0.1\r\nauthorization: Bearer {token}\r\nmunus-principal: bo\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{wait_body}",
            wait_body.len()
        ),
    );

    first.signal("TERM");
    let calls = thread::scope(|scope| {
        [&mut m1, &mut m2, &mut wait]
            .map(|call| scope.spawn(|| answered(call, INSIDE)))
            .map(|reading| reading.join().unwrap())
    });
    first.killed();
    let second = Running::start(&words);
    let (a2a, token) = at(&second);
    let mut again_m1 = sent(
        a2a,
        &a2a_request(&token, "ana", (BO, &rpc("m1", Timing::AtOnce))),
    );
    let mut again_m2 = sent(
        a2a,
        &a2a_request(&token, "ana", (&rest_path, &rest("m2", Timing::AtOnce))),
    );
    let again = [&mut again_m1, &mut again_m2].map(|call| answered(call, Duration::from_secs(3)));

    let [Some((s1, a1)), Some((s2, a2)), Some((s3, waited))] = calls else {
        panic!("a call held at the signal was not answered within the drain's time: {calls:?}");
    };
    assert_eq!((s1, s2, s3), (200, 200, 200));
    let submitted = json!("TASK_STATE_SUBMITTED");
    let (first_m1, first_m2) = (task_of(&a1), task_of(&a2));
    assert_eq!((&first_m1.1, &first_m2.1), (&submitted, &submitted));
    assert_eq!(waited["waited"], "not_ended", "{waited}");
    assert_eq!(waited["seen"][0]["task"]["position"], "waiting", "{waited}");
    let [Some((_, b1)), Some((_, b2))] = again else {
        panic!("a send made again was not answered: {again:?}");
    };
    assert_eq!((task_of(&b1), task_of(&b2)), (first_m1, first_m2));
}
