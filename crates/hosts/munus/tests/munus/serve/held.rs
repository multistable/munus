// SPDX-License-Identifier: Apache-2.0
//! The held clock of the built program: a move answered once the courier's loop has passed at its
//! time, a wait ended by a move past its deadline in the clock's seconds, and a start again on a
//! directory never behind the time it kept.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::channel;
use std::time::Duration;

use wire::{MadeAs, Read, Text, Thing};

use super::missing;
use super::running::{RULE, Running, WITHIN, act, dev, registration};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// Moves the held clock of `running` to `to`, and returns the status of the answer and the time
/// it says the clock holds.
pub fn moved(running: &Running, to: u64) -> (u16, Option<u64>) {
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    moved_at(running.address(), &token, to, WITHIN)
}

/// Moves the held clock of the server at `address`, whose token is `token`, to `to`, waiting for
/// its answer at most `within`, and returns the status of the answer and the time it says the
/// clock holds.
pub fn moved_at(address: SocketAddr, token: &str, to: u64, within: Duration) -> (u16, Option<u64>) {
    let body = format!(r#"{{"to":"{to}"}}"#);
    let mut stream = TcpStream::connect(address).unwrap();
    let call = format!(
        "POST /v1/clock HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(within)).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let status = answer.split(' ').nth(1).unwrap().parse().unwrap();
    let now = answer
        .split_once("\r\n\r\n")
        .and_then(|(_, body)| serde_json::from_str::<serde_json::Value>(body).ok())
        .and_then(|body| body["now"].as_str().and_then(|now| now.parse().ok()));
    (status, now)
}

/// Waits until the server at `running`'s address, on the held clock, holds `count` waits open, as
/// its clock's route says (`held`, the places its HTTP API's waits' share has given out), asking
/// with a move that moves nothing; and fails the test, saying what it waited for, where that has
/// not come within about [`WITHIN`], looked at every 20 ms. A test sends a signal that races a wait only once this returns.
pub fn holding(running: &Running, count: u64, what: &str) {
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let pause = Duration::from_millis(20);
    let looks = WITHIN.as_millis() / pause.as_millis();
    let mut last = None;
    for _ in 0..looks {
        last = held_at(running.address(), &token);
        if last == Some(count) {
            return;
        }
        let (_kept, paused) = channel::<()>();
        let _paused = paused.recv_timeout(pause);
    }
    panic!(
        "the server did not come to hold {count} wait(s) open within {WITHIN:?}, waiting for \
         {what}: it last said it held {last:?}"
    );
}

/// Returns how many waits the server at `address`, whose token is `token`, says it holds open, by
/// a move of its held clock to 0, which moves nothing.
fn held_at(address: SocketAddr, token: &str) -> Option<u64> {
    let body = r#"{"to":"0"}"#;
    let mut stream = TcpStream::connect(address).ok()?;
    let call = format!(
        "POST /v1/clock HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.write_all(call.as_bytes()).ok()?;
    stream.set_read_timeout(Some(WITHIN)).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    let (_, body) = answer.split_once("\r\n\r\n")?;
    let body: serde_json::Value = serde_json::from_str(body).ok()?;
    body["held"].as_str()?.parse().ok()
}

/// On the held clock, a move is answered once the courier's loop has passed at its time, and a
/// wait held past its deadline in the clock's seconds is answered `not_ended` once the clock moves
/// there.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent`,
/// ana and bo registered and ana sent bo `status?`. The test reads the time the clock holds by a
/// move to `0`. Bo waits ten seconds on `task-1`, through the client on a thread of its own. Then
/// the clock is moved eleven seconds on.
///
/// Expected behavior:
/// - the ready line says the clock `held`;
/// - the move to `0` is answered 200 with a time, which moves nothing;
/// - the wait is still held after a quarter of a second;
/// - the move is answered 200 with the time eleven seconds on;
/// - the wait is then answered `not_ended`, within three seconds.
#[test]
fn a_move_is_answered_after_the_pass_and_ends_a_wait_past_its_deadline() {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &act(SEND)).unwrap();
    let (read_status, now) = moved(&running, 0);
    let now = now.unwrap();
    let bo = running.client("bo");
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
        Thing::Task(Text::new("task-1").unwrap()),
    );
    let (tell, told) = channel();
    let _waiting = std::thread::spawn(move || tell.send(bo.wait(&dev(), &read, 10)));
    let early = told.recv_timeout(Duration::from_millis(250)).ok();

    let after = moved(&running, now + 11);
    let waited = told.recv_timeout(WITHIN).unwrap().unwrap();

    assert_eq!(running.ready().unwrap()["clock"], "held");
    assert_eq!(read_status, 200);
    assert!(early.is_none(), "{early:?}");
    assert_eq!(after, (200, Some(now + 11)));
    assert_eq!(
        serde_json::to_value(&waited).unwrap()["waited"],
        "not_ended"
    );
}

/// A start again on a directory with the held clock starts at the time the first kept, never
/// behind it.
///
/// Scenario: the built program on a directory of the test's own with `--clock held`; the owner
/// declares `agent`, and the clock is moved a hundred thousand seconds on from the time it held.
/// The program is killed, and started again on the directory with `--clock held`, and the time
/// is read by a move to `0`.
///
/// Expected behavior:
/// - the move on is answered 200 with that time;
/// - the clock started again holds that time, or a later one.
#[test]
fn a_held_clock_started_again_on_a_directory_is_never_behind_the_time_it_kept() {
    let data = missing("munus-held-again");
    let words = [
        "--port",
        "0",
        "--clock",
        "held",
        "--data",
        data.to_str().unwrap(),
    ];
    let mut first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    let now = moved(&first, 0).1.unwrap();
    let on = moved(&first, now + 100_000);
    first.killed();

    let second = Running::start(&words);
    let again = moved(&second, 0);

    assert_eq!(on, (200, Some(now + 100_000)));
    assert_eq!(again.0, 200);
    assert!(again.1 >= Some(now + 100_000), "{again:?}");
}
