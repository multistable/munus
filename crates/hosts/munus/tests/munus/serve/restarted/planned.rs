// SPDX-License-Identifier: Apache-2.0
//! An apply of a plan of a hundred and twenty keys whose answer its author lost, the built program
//! killed once the plan passed and started again on the same store (§5; §8.1, step 2): its retry
//! under its id is answered the same bytes twice, and nothing opens twice. On the embedded directory
//! here and on Postgres in `postgres/planned.rs`, each with no door: a hand is an entry, and 120 of
//! them take longer on either store than a test may (TEST-027).

use std::io::Write as _;
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};
use wire::{GatedState, Open, Seen, Text, Thing};

use super::super::drain::eventually_within;
use super::super::missing;
use super::super::regions::planned::{
    ADDRESSES, acted, apply, keys, listed, made, planned, read, served,
};
use super::super::running::Running;

/// How long the test waits for the plan to pass.
const LONG: Duration = Duration::from_secs(10);

/// Sends `who`'s act of the wire's `line` to `running` on a connection of its own, and returns the
/// connection, never read, as a client that lost its answer leaves it.
fn unread(running: &Running, who: &str, line: &Value) -> TcpStream {
    let ready = running.ready().unwrap();
    let token = ready["token"].as_str().unwrap();
    let address = running.address();
    let body = line.to_string();
    let call = format!(
        "POST /v1/spaces/dev/acts HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(call.as_bytes()).unwrap();
    stream
}

/// Plays the restart on the servers `start` starts, the second once the first is killed: ana plans
/// `status?` to the 120 keys under the runtime's registration, which opens no door, sends her
/// apply of it on a connection of its own and never reads the answer; once she reads the plan
/// passed and its 120 tasks waiting, the program is killed and started again; she sends the apply
/// again under its id, twice, waits on the message, and reads `task-121`. Returns what each came
/// to.
pub fn applied_across_a_kill(start: impl Fn() -> Running) -> Value {
    let (mut first, ana, _bo) = served(&start, None);
    let keys = keys();
    let (digest, plan) = made(&ana, &planned("p1", "ana", &keys, &[]));
    let line = apply("a1", "ana", &digest);
    let lost = unread(&first, "ana", &line);
    let passed = eventually_within(LONG, || {
        let seen = read(&ana, "ana", Thing::Gated(plan.clone()));
        matches!(seen, Seen::Gated(seen) if seen.state == Open::Known(GatedState::Passed))
    });
    let stood = listed(&ana, "ana");
    let waiting = stood.len() == ADDRESSES && stood.iter().all(|(_, at)| at == "waiting");
    first.killed();
    drop(lost);

    let second = start();
    assert!(second.ready().is_some(), "{}", second.err());
    let ana = second.client("ana");
    let retried = acted(&ana, &line).unwrap();
    let again = acted(&ana, &line).unwrap();
    let waited = listed(&ana, "ana");
    let beyond = read(&ana, "ana", Thing::Task(Text::new("task-121").unwrap()));

    let tos: Vec<&str> = waited.iter().map(|(to, _)| to.as_str()).collect();
    let written = |receipt| serde_json::to_string(receipt).unwrap();
    json!({
        "before": [passed, waiting],
        "retried": written(&retried) == written(&again),
        "waited": [waited.len(), tos == keys],
        "beyond": beyond,
    })
}

/// What the restart [`applied_across_a_kill`] comes to: a plan passed, its 120 tasks waiting; one
/// answer at each retry; and 120 tasks, no 121st.
pub fn applied_once() -> Value {
    json!({
        "before": [true, true],
        "retried": true,
        "waited": [ADDRESSES, true],
        "beyond": {"nothing": {}},
    })
}

/// An apply whose answer was lost before a kill is answered at its retries after the start again,
/// the same bytes each time, and opens nothing twice, its store a directory's.
///
/// Scenario: the built program on a directory of the test's own where nothing is, set up as the
/// journey of `regions/planned.rs` sets it, but that the runtime opens no door; then the restart
/// [`applied_across_a_kill`], the program killed as a crash would end it and started again on the
/// same directory (§5; §8.1, step 2).
///
/// Expected behavior:
/// - before the kill, the plan passed, and each of its 120 tasks waits;
/// - after it, the two retries under the apply's id are answered the same bytes;
/// - the wait on the message lists 120 tasks, each at its key in the plan's order, and `task-121`
///   is nothing.
#[test]
fn an_apply_whose_answer_was_lost_across_a_kill_is_answered_and_opens_nothing_twice() {
    let data = missing("munus-planned");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];

    let came = applied_across_a_kill(|| Running::start(&words));

    assert_eq!(came, applied_once());
}
