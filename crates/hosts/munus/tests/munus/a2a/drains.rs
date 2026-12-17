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
use crate::serve::drain::{eventually, status};
use crate::serve::held::holding;
use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// How long a drained server serves on, in seconds, as `listen.drain` says: far longer than the
/// calls a test makes inside it could take on a slow machine, so that none races its end; a test
/// kills the server once it has what it needs, so the length costs no time.
const DRAIN: u64 = 60;

/// How long a call made inside the drain may take to be answered: far inside the drain, so that
/// one answered within it was answered at its start, not at its close.
const INSIDE: Duration = Duration::from_secs(20);

/// Sends `request`, a whole HTTP request that asks its connection be closed after its answer, to
/// `address`, and keeps the connection to read the answer later.
fn sent(address: SocketAddr, request: &str) -> TcpStream {
    let mut connection = TcpStream::connect(address).unwrap();
    connection.write_all(request.as_bytes()).unwrap();
    connection
}

/// The answer that comes on `connection` within `within`, every byte of it; none where no whole
/// answer came in that time.
fn whole(connection: &mut TcpStream, within: Duration) -> Option<String> {
    connection.set_read_timeout(Some(within)).unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).ok()?;
    Some(answer)
}

/// The answer that comes on `connection` within `within`: its status and its body, as JSON; none
/// where no whole answer came in that time.
fn answered(connection: &mut TcpStream, within: Duration) -> Option<(u16, Value)> {
    let answer = whole(connection, within)?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let status = head.split(' ').nth(1)?.parse().ok()?;
    Some((status, serde_json::from_str(body).ok()?))
}

/// Starts the built program with `words`, its `listen.drain` `drain` seconds, where the owner
/// declared `agent` and `a2a` and bo registered.
fn fronted(words: &[&str], drain: &str) -> Running {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let running = Running::start_with(&folder, words, &[("MUNUS_LISTEN_DRAIN", drain)]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    running
}

/// The tasks on bo's head, as `running` serves it, in the order served.
fn bo_s_tasks(running: &Running) -> Vec<String> {
    let head = json!({ "as": { "seat": "agent/bo" }, "of": { "head": "agent/bo" } });
    let head: wire::Read = serde_json::from_value(head).unwrap();
    let seen = serde_json::to_value(running.client("bo").read(&dev(), &head).unwrap()).unwrap();
    (seen["head"]["items"].as_array().unwrap().iter())
        .filter(|item| item["word"] == "task")
        .map(|item| item["fact"].as_str().unwrap().to_owned())
        .collect()
}

/// ana's message `id`, saying `text`, over JSON-RPC.
fn rpc(id: &str, text: &str, timing: Timing) -> Value {
    let params = message(id, text, timing);
    json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": params })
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
/// Scenario: the built program on a data directory and the held clock, its drain a minute; the owner declares `agent`
/// and `a2a`, and bo registers; ana sends bo `m1` over JSON-RPC and `m2` over HTTP+JSON, each to be
/// held until its task ends or asks, and bo holds a wait of ten seconds on the first task, over
/// `/v1`, which the held clock's route comes to say it holds; the server is sent `SIGTERM`, and killed once the three are answered. Then the program
/// is started again on the same directory, and ana sends `m1` and `m2` again, each answered at
/// once.
///
/// Expected behavior:
/// - each of the three calls is answered 200 within 20 s of the signal, far inside the drain's
///   minute and so at its start, not its close: each send its task,
///   submitted, and the wait `not_ended`, the task as it stands, waiting;
/// - at the next start, `m1` and `m2` are answered their same two tasks, still submitted.
#[test]
fn a_drain_answers_each_held_call_as_it_stands_and_the_same_send_finds_its_task_again() {
    let data = missing("munus-a2a-drained");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let held = ["--clock", "held"];
    let mut first = fronted(&[&words[..], &held[..]].concat(), &DRAIN.to_string());
    let (a2a, token) = at(&first);
    let rpc = |id: &str, timing| rpc(id, "what is 10+1?", timing);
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
    let landed = eventually(|| bo_s_tasks(&first).len() == 2);
    assert!(landed, "the two sends did not land");
    let tasks = bo_s_tasks(&first);
    let wait_body = json!({ "as": { "seat": "agent/bo" }, "of": { "task": tasks[0] } }).to_string();
    let mut wait = sent(
        first.address(),
        &format!(
            "POST /v1/spaces/dev/waits?seconds=10 HTTP/1.1\r\nhost: 127.0.0.1\r\nauthorization: Bearer {token}\r\nmunus-principal: bo\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{wait_body}",
            wait_body.len()
        ),
    );
    holding(&first, 1, "bo's wait on the first task");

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

    let [Some((s1, a1)), Some((s2, a2)), Some((s3, waited))] = calls.clone() else {
        panic!("a call held at the signal was not answered within the drain's time: {calls:?}");
    };
    assert_eq!((s1, s2, s3), (200, 200, 200), "{calls:?}");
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

/// From a drain's start the server holds nothing new: a send to be held that comes during it is
/// refused busy, told to try again once the drain is over, before anything is recorded; a send
/// answered at once is served; and the refused send, made again at the next start, is one task.
///
/// Scenario: the built program on a data directory, its drain a minute; the owner declares
/// `agent` and `a2a`, and bo registers; the server is sent `SIGTERM`. Once `/readyz` fails, ana
/// sends bo `m1` over JSON-RPC, to be held, and `m2` over HTTP+JSON, answered at once, and bo reads
/// his head. The server is killed and started again on the same directory; ana sends `m1` again,
/// answered at once, and bo reads his head.
///
/// Expected behavior:
/// - `m1` is refused in a 200, its error `BUSY`, with a `Retry-After` of what is left of the
///   drain, between 50 and 60 seconds, its message saying that the server is stopping;
/// - `m2` is answered its task, submitted, the one task on bo's head;
/// - at the next start `m1` is answered a task of its own, and bo's head holds the two.
#[test]
fn a_send_to_be_held_during_a_drain_is_refused_and_made_again_is_one_task() {
    let data = missing("munus-a2a-drained-sent");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let mut first = fronted(&words, &DRAIN.to_string());
    let (a2a, token) = at(&first);
    let rest = message("m2", "what is 10+2?", Timing::AtOnce);

    first.signal("TERM");
    let draining = eventually(|| status(&first, "/readyz").contains(" 503 "));
    let m1 = rpc("m1", "what is 10+1?", Timing::Held);
    let refused = whole(
        &mut sent(a2a, &a2a_request(&token, "ana", (BO, &m1))),
        INSIDE,
    );
    let path = format!("{BO}/message:send");
    let m2 = (path.as_str(), &rest);
    let at_once = answered(&mut sent(a2a, &a2a_request(&token, "ana", m2)), INSIDE);
    let during = bo_s_tasks(&first);
    first.killed();
    let second = Running::start(&words);
    let (a2a, token) = at(&second);
    let again = rpc("m1", "what is 10+1?", Timing::AtOnce);
    let again = answered(
        &mut sent(a2a, &a2a_request(&token, "ana", (BO, &again))),
        INSIDE,
    );
    let after = bo_s_tasks(&second);

    assert!(
        draining,
        "`/readyz` was never answered 503 after the signal"
    );
    let refused = refused.expect("the send to be held was not answered");
    let (head, body) = refused.split_once("\r\n\r\n").unwrap();
    let error: Value = serde_json::from_str(body).unwrap();
    assert_eq!(error["error"]["data"][0]["reason"], "BUSY", "{body}");
    let said = error["error"]["message"].as_str().unwrap();
    assert!(said.starts_with("This server is stopping"), "{said}");
    let pause = (head.lines())
        .find_map(|line| line.strip_prefix("retry-after: "))
        .and_then(|seconds| seconds.parse::<u64>().ok());
    assert!(
        pause.is_some_and(|pause| (DRAIN - 10..=DRAIN).contains(&pause)),
        "{head}"
    );
    let Some((200, at_once)) = at_once else {
        panic!("the send answered at once was not served: {at_once:?}");
    };
    let (task, state) = task_of(&at_once);
    assert_eq!(state, "TASK_STATE_SUBMITTED");
    assert_eq!(during, [task.as_str().unwrap()]);
    let Some((200, again)) = again else {
        panic!("the refused send made again was not served: {again:?}");
    };
    let (again, _) = task_of(&again);
    assert_eq!(after, [task.as_str().unwrap(), again.as_str().unwrap()]);
}
