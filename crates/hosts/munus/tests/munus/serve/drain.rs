// SPDX-License-Identifier: Apache-2.0
//! Readiness and a drain, of the built program: `/readyz` answers 200 while the store and the
//! anchor answer, and a server stopped by `SIGTERM` fails it first, serving on for `listen.drain`,
//! so that a call in flight still gets its answer; then it stops.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use super::held::{holding, moved};
use super::running::{RULE, Running, WITHIN, act, dev, registration};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// Returns the status line the server at `running`'s address answers `GET path` with; `refused`
/// where it takes no connection.
pub fn status(running: &Running, path: &str) -> String {
    let address = running.address();
    let Ok(mut stream) = TcpStream::connect(address) else {
        return "refused".to_owned();
    };
    let head = format!(
        "GET {path} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
        address.port()
    );
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    let mut answer = String::new();
    if stream.write_all(head.as_bytes()).is_err() || stream.read_to_string(&mut answer).is_err() {
        return "refused".to_owned();
    }
    answer.lines().next().unwrap_or_default().to_owned()
}

/// Says whether `holds` comes to hold within [`WITHIN`], looked at every few hundredths of a
/// second.
pub fn eventually(holds: impl Fn() -> bool) -> bool {
    eventually_within(WITHIN, holds)
}

/// Says whether `holds` comes to hold within `within`, looked at every few hundredths of a second.
pub fn eventually_within(within: Duration, holds: impl Fn() -> bool) -> bool {
    let (_kept, pause) = std::sync::mpsc::channel::<()>();
    for _ in 0..within.as_millis() / 30 {
        if holds() {
            return true;
        }
        let _paused = pause.recv_timeout(Duration::from_millis(30));
    }
    holds()
}

/// A server stopped by `SIGTERM` fails its readiness first and serves on for `listen.drain`, so
/// that a call in flight gets its answer; then it accepts no more, and its process ends.
///
/// Scenario: the built program in memory with `--clock held`, its `listen.drain` a second from
/// `MUNUS_LISTEN_DRAIN`, where the owner declared `agent`, ana and bo registered and ana sent bo
/// `status?`. `/readyz` is asked, and the time the clock holds read by a move to `0`; ana holds a
/// wait of ten seconds on `task-1`, which the clock's route comes to say it holds; the server is
/// sent `SIGTERM`; then, while it serves on,
/// `/readyz` and `/livez` are asked, and the clock is moved eleven seconds on.
///
/// Expected behavior:
/// - `/readyz` is answered 200 before the signal, then comes to be answered 503 after it, while
///   `/livez` is still answered 200;
/// - the move is answered 200, and the wait, in flight at the signal, is answered 200 at it,
///   `not_ended`, as a wait of no length would be;
/// - the server's last line is `server.stopped`, why `terminated`, its process ends with `0`, and
///   it then takes no connection.
#[test]
fn a_terminated_server_fails_readiness_first_and_answers_its_call_in_flight() {
    let mut running = sent(&["--port", "0", "--clock", "held"], "1");
    let address = running.address();
    let before = status(&running, "/readyz");
    let now = moved(&running, 0).1.unwrap();
    let mut wait = waiting(&running);
    holding(&running, 1, "ana's wait on `task-1`");

    running.signal("TERM");
    let unready = eventually(|| status(&running, "/readyz").contains(" 503 "));
    let lived = status(&running, "/livez");
    let after = moved(&running, now + 11);
    let mut answer = String::new();
    wait.read_to_string(&mut answer).unwrap();
    let ended = running.ended();
    let out = running.out_once(|_| false);

    assert_eq!(before, "HTTP/1.1 200 OK");
    assert!(unready, "`/readyz` was never answered 503 after the signal");
    assert_eq!(lived, "HTTP/1.1 200 OK");
    assert_eq!(after, (200, Some(now + 11)));
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert!(answer.contains(r#""waited":"not_ended""#), "{answer}");
    assert_eq!(
        out.lines().last(),
        Some(r#"{"event":"server.stopped","level":"info","why":"terminated"}"#)
    );
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert!(TcpStream::connect(address).is_err());
}

/// A client that waits again in a loop makes a handful of calls through a drain, not thousands: the
/// wait it holds at the signal is answered then, and the next is refused `busy`, told to try again
/// once the drain is over, while every other call is still served.
///
/// Scenario: the built program in memory on the held clock, its `listen.drain` a minute, far longer
/// than the calls could take on a slow machine, which the test ends by killing it, where
/// the owner declared `agent`, ana and bo registered and ana sent bo `status?`; ana holds a wait of
/// ten seconds on `task-1`, which the clock's route comes to say it holds, and the server is sent
/// `SIGTERM`. Ana then waits again each time she is answered
/// `not_ended`, and stops when she is told to pause, or at her hundredth call; then reads
/// `task-1`. The server is then killed.
///
/// Expected behavior:
/// - ana makes two calls: the wait held at the signal, answered 200 `not_ended`, and one refused
///   503 `busy` with a `Retry-After` of the rest of the drain, 50 to 60 seconds, past which she
///   pauses;
/// - her read is answered, `task-1` waiting.
#[test]
fn a_client_that_waits_again_through_a_drain_makes_a_handful_of_calls() {
    let mut running = sent(&["--port", "0", "--clock", "held"], "60");
    let mut wait = waiting(&running);
    holding(&running, 1, "ana's first wait on `task-1`");

    running.signal("TERM");
    let mut answers = Vec::new();
    while answers.len() < 100 {
        let mut answer = String::new();
        wait.read_to_string(&mut answer).unwrap();
        let again = answer.contains(r#""waited":"not_ended""#);
        answers.push(answer);
        if !again {
            break;
        }
        wait = waiting(&running);
    }
    let read = running.client("ana").read(&dev(), &of_task_1()).unwrap();
    running.killed();

    let statuses: Vec<&str> = (answers.iter())
        .filter_map(|answer| answer.lines().next())
        .collect();
    assert_eq!(
        statuses,
        ["HTTP/1.1 200 OK", "HTTP/1.1 503 Service Unavailable"],
        "{answers:?}"
    );
    let refused = answers.last().unwrap();
    assert!(refused.contains(r#""reason":"busy""#), "{refused}");
    let pause = (refused.lines())
        .find_map(|line| line.strip_prefix("retry-after: "))
        .and_then(|seconds| seconds.parse::<u64>().ok());
    assert!(
        pause.is_some_and(|pause| (50..=60).contains(&pause)),
        "{refused}"
    );
    let read = serde_json::to_value(read).unwrap();
    assert_eq!(read["task"]["position"], "waiting", "{read}");
}

/// A drain answers a wait on a seat it holds as it stands, and holds no new one.
///
/// Scenario: the built program in memory on a held clock, its `listen.drain` three seconds, where
/// the owner declared `agent`, ana and bo registered and ana sent bo `status?`; ana holds a wait of
/// ten seconds on her own seat, where nothing waits; once the server counts it held, it is sent
/// `SIGTERM`; then she waits
/// on her seat again. The server is then killed.
///
/// Expected behavior:
/// - the wait held at the signal is answered 200 `not_ended`, her seat seen with nothing waiting;
/// - the next is refused 503 `busy`, its `Retry-After` what is left of the drain, 2 or 3 seconds.
#[test]
fn a_drain_answers_a_seat_s_wait_and_holds_no_new_one() {
    let seat = r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#;
    let mut running = sent(&["--port", "0", "--clock", "held"], "3");
    let mut held = waiting_on(&running, seat);
    holding(&running, 1, "ana's wait on her seat");
    held.set_read_timeout(Some(WITHIN)).unwrap();

    running.signal("TERM");
    let mut answered = String::new();
    held.read_to_string(&mut answered).unwrap();
    let mut refused = String::new();
    waiting_on(&running, seat)
        .read_to_string(&mut refused)
        .unwrap();
    running.killed();

    assert!(answered.starts_with("HTTP/1.1 200 OK"), "{answered}");
    let nothing_waits = r#"{"waited":"not_ended","seen":[{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[]}}]}"#;
    assert!(answered.ends_with(nothing_waits), "{answered}");
    assert!(refused.starts_with("HTTP/1.1 503"), "{refused}");
    assert!(refused.contains(r#""reason":"busy""#), "{refused}");
    let pause = (refused.lines())
        .find_map(|line| line.strip_prefix("retry-after: "))
        .and_then(|seconds| seconds.trim().parse::<u64>().ok());
    assert!(matches!(pause, Some(2 | 3)), "{refused}");
}

/// Ana's read of `task-1`, as her seat.
fn of_task_1() -> wire::Read {
    let read = serde_json::json!({ "as": { "seat": "agent/ana" }, "of": { "task": "task-1" } });
    serde_json::from_value(read).unwrap()
}

/// Starts the built program in memory with `words`, its `listen.drain` `drain` seconds, where the
/// owner declared `agent`, ana and bo registered and ana sent bo `status?`, which opened `task-1`.
fn sent(words: &[&str], drain: &str) -> Running {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let running = Running::start_with(&folder, words, &[("MUNUS_LISTEN_DRAIN", drain)]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &act(SEND)).unwrap();
    running
}

/// Returns a connection on which ana holds a wait of ten seconds on `task-1`, its call sent whole.
fn waiting(running: &Running) -> TcpStream {
    waiting_on(
        running,
        r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-1"}}"#,
    )
}

/// Returns a connection on which ana holds a wait of ten seconds as `body` says, its call sent
/// whole.
fn waiting_on(running: &Running, body: &str) -> TcpStream {
    let address = running.address();
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut stream = TcpStream::connect(address).unwrap();
    let call = format!(
        "POST /v1/spaces/dev/waits?seconds=10 HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\nmunus-principal: ana\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    stream
}
