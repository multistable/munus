// SPDX-License-Identifier: Apache-2.0
//! A wait on the system's clock, through the built program and the client: answered `not_ended`
//! at least its seconds after it was made, and less than a second and a half after them, never an
//! interval of the follower's late. A runtime's wait on its own seat, answered `waiting` once a
//! send opens a task there, and refused `not_holder` to a principal that does not attend it.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime};

use client::Class;
use wire::{MadeAs, Open, Read, Reason, Text, Thing};

use super::running::{RULE, Running, act, dev, registration};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// The seconds bo waits.
const SECONDS: u16 = 1;

/// How long after its seconds a wait may be answered: under the second of the store's time it
/// began in, with room for the call.
const PAST: Duration = Duration::from_millis(1_500);

/// Paces the test, by half a second at most, until the system's clock is at least a quarter of a
/// second into a second and at most three quarters, so that a wait counted from the start of the
/// second it began in would be answered at least a quarter of a second early.
#[expect(
    clippy::disallowed_methods,
    reason = "this test starts a wait at a point of the system's clock, which the server reads"
)]
fn inside_a_second() {
    let into = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .subsec_millis();
    let left = match into {
        0..250 => 250 - into,
        250..=750 => 0,
        _ => 1_250 - into,
    };
    // A channel no one sends on paces the test.
    let (_pace, paced) = channel::<()>();
    let _paced = paced.recv_timeout(Duration::from_millis(left.into()));
}

/// On the system's clock, a wait of a second is answered `not_ended` at least a second after it
/// was made and less than a second and a half after that: never early, and never at the
/// follower's next interval.
///
/// Scenario: the built program in memory, on the system's clock, where the owner declared
/// `agent`, ana and bo registered and ana sent bo `status?`. Between a quarter and three quarters
/// into a second of the system's clock, bo waits one second on `task-1` through the client, on a
/// thread of its own.
///
/// Expected behavior:
/// - the ready line says the clock `system`;
/// - the wait is answered `not_ended`;
/// - it is answered at least a second after it was made, and within a second and a half after
///   that.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "this test measures on the system's clock how long the server holds a wait"
)]
fn a_wait_on_the_system_s_clock_is_answered_past_its_seconds_and_within_a_second_after() {
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &act(SEND)).unwrap();
    let bo = running.client("bo");
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
        Thing::Task(Text::new("task-1").unwrap()),
    );
    let (tell, told) = channel();

    inside_a_second();
    let made = Instant::now();
    let _waiting = std::thread::spawn(move || {
        let waited = bo.wait(&dev(), &read, SECONDS);
        let _told = tell.send((waited, Instant::now()));
    });
    let held = Duration::from_secs(SECONDS.into()) + PAST;
    let (waited, answered) = told.recv_timeout(held).unwrap();

    assert_eq!(running.ready().unwrap()["clock"], "system");
    assert_eq!(
        serde_json::to_value(waited.unwrap()).unwrap()["waited"],
        "not_ended"
    );
    let took = answered.duration_since(made);
    assert!(took >= Duration::from_secs(SECONDS.into()), "{took:?}");
    assert!(took < held, "{took:?}");
}

/// A runtime's wait on its own seat is held until a send opens a task there, and answered
/// `waiting` then, its seat seen with that task; another principal's wait on the seat is refused
/// `not_holder`.
///
/// Scenario: the built program, where the owner declared `agent` and ana and bo registered; bo
/// waits on his own seat for ten seconds, through the client; 300 ms later ana sends bo
/// `status?`, opening `task-1`. Then ana waits on bo's seat, made as bo's, for no seconds.
///
/// Expected behavior:
/// - bo's wait is still held when ana sends, and is then answered `waiting`, his seat seen with
///   `task-1` waiting;
/// - ana's is refused 409, `not_holder`.
#[test]
fn a_runtime_s_wait_on_its_seat_is_answered_waiting_once_a_task_waits_there() {
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let seat = Text::new("agent/bo").unwrap();
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
    let (bo, seat_s) = (running.client("bo"), read.clone());
    let waiting = std::thread::spawn(move || bo.wait(&dev(), &seat_s, 10));

    // A channel no one sends on paces the test: bo's wait is still held 300 ms after it was made.
    let (_pace, paced) = channel::<()>();
    let _paused = paced.recv_timeout(Duration::from_millis(300));
    let held = !waiting.is_finished();
    running.client("ana").act(&dev(), &act(SEND)).unwrap();
    let waited = waiting.join().unwrap().unwrap();
    let refused = running.client("ana").wait(&dev(), &read, 0).unwrap_err();

    assert!(held, "the server never held bo's wait");
    let waited = serde_json::to_value(waited).unwrap();
    assert_eq!(waited["waited"], "waiting", "{waited}");
    assert_eq!(
        waited["seen"][0]["seat"]["waiting"],
        serde_json::json!(["task-1"])
    );
    let Class::Refused(problem) = refused.class() else {
        panic!("ana's wait came to {refused:?}");
    };
    assert_eq!(problem.refusal().reason(), &Open::Known(Reason::NotHolder));
}
