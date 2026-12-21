// SPDX-License-Identifier: Apache-2.0
//! An apply of a plan of a hundred and twenty keys whose answer its author lost, the built program
//! killed once the plan passed and started again on the same store (§5; §8.1, step 2): its retry
//! under its id is answered the same bytes twice, nothing opens twice, and, on the embedded
//! directory here, the two keys behind a door are each handed once. On Postgres, in
//! `postgres/planned.rs`, no key is behind a door, and the other 118 keys here are behind none: a
//! hand is an entry, and the two of them already take the restart on Postgres past the 4 s a test
//! may take (TEST-027), as 120 of them would here.

use std::io::Write as _;
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};
use wire::{GatedState, Open, Seen, Text, Thing};

use super::super::drain::eventually_within;
use super::super::missing;
use super::super::regions::Door;
use super::super::regions::planned::{
    ADDRESSES, QUIET, acted, apply, keys, listed, made, planned, quiet, read, served,
};
use super::super::running::{Running, act, dev};

/// How long the test waits for the plan to pass, and for the two keys behind a door to be taken.
const LONG: Duration = Duration::from_secs(10);

/// Whether two of the plan's keys are behind a door that takes their tasks, or none is.
#[derive(Clone, Copy)]
pub enum Handed {
    /// The porter opens a door on `127.0.0.1` over two of the keys, which answers each bell
    /// `taken`.
    ByDoor,
    /// No door is opened, and each task waits.
    Never,
}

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

/// How many of the plan's keys are behind a door where the restart is `handed` so: two, its last,
/// under `review/door`, or none.
const fn doors(handed: Handed) -> usize {
    match handed {
        Handed::ByDoor => 2,
        Handed::Never => 0,
    }
}

/// Returns the plan's keys: the runtime's, under `review/cases`, then the `doors` the porter's
/// registration covers, under `review/door`, 120 in all.
fn doored(doors: usize) -> Vec<String> {
    let mut keys = keys();
    keys.truncate(ADDRESSES - doors);
    keys.extend((ADDRESSES - doors..ADDRESSES).map(|key| format!("review/door/k{key:03}")));
    keys
}

/// The porter takes `review/door` on `running` and opens `door` there.
fn porter(running: &Running, door: &Door) {
    let porter = running.client("porter");
    let take = r#"{"id":"d1","act":"take","as":{"seat":"review/door"},"declared":["review/door"]}"#;
    let receipt = porter.act(&dev(), &act(take)).unwrap();
    let opening = json!({"door": {"registration": receipt.opened[0].fact, "url": door.url()}});
    porter
        .signal(&dev(), &serde_json::from_value(opening).unwrap())
        .unwrap();
}

/// Plays the restart on the servers `start` starts, the second once the first is killed: ana plans
/// `status?` to the 120 keys of [`doored`], the last [`doors`] of them behind the porter's door,
/// where `handed` is [`Handed::ByDoor`], and the others under the runtime's registration, which
/// opens none; she sends her apply of it on a connection of its own and never reads the answer;
/// once she reads the plan passed, the door rung at each of its keys and the tasks there taken,
/// the program is killed and started again; she sends the apply again under its id, twice, waits
/// on the message, and reads `task-121`; and the door is watched for a bell more. Returns what
/// each came to.
pub fn applied_across_a_kill(start: impl Fn() -> Running, handed: Handed) -> Value {
    let doors = doors(handed);
    let door = Door::open();
    let (mut first, ana, _bo) = served(&start, None);
    if doors > 0 {
        porter(&first, &door);
    }
    let keys = doored(doors);
    let (digest, plan) = made(&ana, &planned("p1", "ana", &keys, &[]));
    let line = apply("a1", "ana", &digest);
    let lost = unread(&first, "ana", &line);
    let passed = eventually_within(LONG, || {
        let seen = read(&ana, "ana", Thing::Gated(plan.clone()));
        matches!(seen, Seen::Gated(seen) if seen.state == Open::Known(GatedState::Passed))
    });
    let mut rung: Vec<Value> = (0..doors).map_while(|_| quiet(&door, LONG)).collect();
    let stood = eventually_within(LONG, || {
        let at: Vec<String> = listed(&ana, "ana").into_iter().map(|(_, at)| at).collect();
        let (waiting, taken) = at.split_at(at.len().min(ADDRESSES - doors));
        at.len() == ADDRESSES
            && waiting.iter().all(|at| at == "waiting")
            && taken.iter().all(|at| at == "taken")
    });
    first.killed();
    drop(lost);

    let second = start();
    assert!(second.ready().is_some(), "{}", second.err());
    let ana = second.client("ana");
    let retried = acted(&ana, &line).unwrap();
    let again = acted(&ana, &line).unwrap();
    let waited = listed(&ana, "ana");
    let beyond = read(&ana, "ana", Thing::Task(Text::new("task-121").unwrap()));
    rung.extend(quiet(&door, QUIET));

    let tos: Vec<&str> = waited.iter().map(|(to, _)| to.as_str()).collect();
    let written = |receipt| serde_json::to_string(receipt).unwrap();
    let mut addresses: Vec<&str> = rung
        .iter()
        .filter_map(|bell| bell["address"].as_str())
        .collect();
    addresses.sort_unstable();
    json!({
        "before": [passed, stood],
        "retried": written(&retried) == written(&again),
        "waited": [waited.len(), tos == keys],
        "beyond": beyond,
        "rung": [rung.len(), addresses == keys[ADDRESSES - doors..]],
    })
}

/// What the restart [`applied_across_a_kill`] comes to, handed as `handed` says: a plan passed, its
/// tasks behind no door waiting and those behind the door taken; one answer at each retry; 120
/// tasks, no 121st; and each key behind the door rung once, across the kill and both retries.
pub fn applied_once(handed: Handed) -> Value {
    json!({
        "before": [true, true],
        "retried": true,
        "waited": [ADDRESSES, true],
        "beyond": {"nothing": {}},
        "rung": [doors(handed), true],
    })
}

/// An apply whose answer was lost before a kill is answered at its retries after the start again,
/// the same bytes each time, and opens and hands nothing twice, its store a directory's.
///
/// Scenario: the built program on a directory of the test's own where nothing is, set up as the
/// journey of `regions/planned.rs` sets it, but that the runtime opens no door; the porter takes
/// `review/door` and opens a door on `127.0.0.1` there, which answers each bell `taken`; then the
/// restart [`applied_across_a_kill`], the program killed as a crash would end it and started again
/// on the same directory (§5; §8.1, step 2; §8.4).
///
/// Expected behavior:
/// - before the kill, the plan passed, its 118 tasks under `review/cases` wait, and its two behind
///   the door are taken;
/// - after it, the two retries under the apply's id are answered the same bytes;
/// - the wait on the message lists 120 tasks, each at its key in the plan's order, and `task-121`
///   is nothing;
/// - the door was rung twice in all, once at each of its two keys.
#[test]
fn an_apply_whose_answer_was_lost_across_a_kill_is_answered_and_opens_nothing_twice() {
    let data = missing("munus-planned");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];

    let came = applied_across_a_kill(|| Running::start(&words), Handed::ByDoor);

    assert_eq!(came, applied_once(Handed::ByDoor));
}
