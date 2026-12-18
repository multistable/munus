// SPDX-License-Identifier: Apache-2.0
//! Callers that ask for an answer and never read it: each holds its connection for the bound on a
//! stall and no longer, so the server answers everyone else, its health among it.

use std::io::Write as _;
use std::net::TcpStream;
use std::time::Duration;

use api_http::Bounds;

use super::served::{World, act, dev};

/// The bounds of the server: four connections, three of them for waits, and a quarter of a second
/// for an answer to wait to be read.
const BOUNDS: Bounds = Bounds {
    connections: 4,
    waits: 3,
    stall_time: Duration::from_millis(250),
    ..Bounds::STANDARD
};

/// Bo's pull of the six tasks he took, in the turn `work`.
const PULL: &str = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"work","tasks":["task-1","task-2","task-3","task-4","task-5","task-6"]}}"#;

/// As many callers as the server holds connections, each asking for a long answer and reading none
/// of it, do not silence it: their places are freed, and health and a caller that reads are
/// answered.
///
/// Scenario: a space served over HTTP to four connections at once, where an answer waits a quarter
/// of a second to be read. Ana sends bo six messages of some 900,000 bytes, and he takes each: one
/// pull of his shows them together, past what the loopback's buffers hold of an answer nobody
/// reads. Bo pulls them once, reading the answer; then four connections send the same pull and read
/// nothing. Then health is asked for, and bo pulls again.
///
/// Expected behavior:
/// - `/livez` is answered 200 within the three seconds a test waits, the four connections still
///   open at their callers' end;
/// - bo's pull is answered whole, as the first was.
#[test]
fn callers_that_never_read_their_answers_do_not_silence_the_server() {
    let world = World::bounded("routes-unread", &["ana", "bo"], BOUNDS);
    let said = "a".repeat(900_000);
    for n in 1..=6 {
        let send = format!(
            r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n} {said}"}}"#
        );
        world.client("ana").act(&dev(), &act(&send)).unwrap();
        let take = format!(
            r#"{{"id":"b{n}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","task-{n}"]]}}"#
        );
        world.client("bo").act(&dev(), &act(&take)).unwrap();
    }
    let pull = world.post("bo", "signals", PULL);
    let first = world.sent(&pull);
    let stopped: Vec<TcpStream> = (0..BOUNDS.connections)
        .map(|_| {
            let mut stream = TcpStream::connect(world.address).unwrap();
            stream.write_all(&pull).unwrap();
            stream
        })
        .collect();

    let health = format!("GET /livez HTTP/1.1\r\nhost: {}\r\n\r\n", world.address);
    let alive = world.sent(health.as_bytes());
    let again = world.sent(&pull);
    drop(stopped);

    let status =
        |answer: &[u8]| String::from_utf8_lossy(answer.get(..12).unwrap_or_default()).into_owned();
    assert_eq!(status(&alive), "HTTP/1.1 200");
    assert!(first.len() > 6 * said.len(), "{}", first.len());
    assert_eq!((status(&again), again.len()), (status(&first), first.len()));
}
