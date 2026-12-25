// SPDX-License-Identifier: Apache-2.0
//! A store put back under a serving server: the call that finds it is answered `unavailable`, and
//! the server ends itself as `SIGTERM` ends it, its readiness failing through the drain, its last
//! line `server.stopped` with `why` `store_moved`, its process ending `1`; started again, it
//! records the restore and serves. A reaction that falls due finds it with no caller; a server
//! with nothing due and no caller serves on until its first call; and one that answers
//! `not_built` serves on.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use store::{Era, Operator};
use store_embedded::File;

use super::restored::{Kept, Still, landed, ran};
use crate::serve::drain::{eventually, eventually_within, status};
use crate::serve::held::moved;
use crate::serve::missing;
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// The last line of a server that ended itself on a store put back under it.
const STOPPED: &str = r#"{"event":"server.stopped","level":"info","why":"store_moved"}"#;

/// Ana's send to `agent/bo` under the id `a<n>`, with the content `<n>`, as the wire carries it.
fn send(n: u32) -> String {
    format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    )
}

/// Starts the built program on `data`, with `words` beside it and a drain of a second, where the
/// owner declares `agent`, ana and bo register, and ana sends bo `1`.
fn served(data: &Path, words: &[&str]) -> Running {
    let mut all = vec!["--port", "0", "--data", data.to_str().unwrap()];
    all.extend_from_slice(words);
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let running = Running::start_with(&folder, &all, &[("MUNUS_LISTEN_DRAIN", "1")]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &act(&send(1))).unwrap();
    running
}

/// Backs the store in `data` up through its port and puts the copy back at once under the era
/// `era`, beside whatever serves it.
fn put_back(data: &Path, era: u64) {
    let store = File::at(&data.join("ledger"), Still).unwrap();
    let mut kept = Kept::default();
    ran(store.open().unwrap().backup(&mut kept)).unwrap();
    ran(store.open().unwrap().restore(&mut kept, Era(era))).unwrap();
}

/// Returns the whole answer of the server at `running`'s address to ana's act `body`, one call,
/// never made again.
fn posted(running: &Running, body: &str) -> String {
    let address = running.address();
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let Ok(mut stream) = TcpStream::connect(address) else {
        return "refused".to_owned();
    };
    let call = format!(
        "POST /v1/spaces/dev/acts HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\nmunus-principal: ana\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    let mut answer = String::new();
    if stream.write_all(call.as_bytes()).is_err() || stream.read_to_string(&mut answer).is_err() {
        return "refused".to_owned();
    }
    answer
}

/// Says whether `answer` is the registered `unavailable`, at 503.
fn unavailable(answer: &str) -> bool {
    answer.starts_with("HTTP/1.1 503 ") && answer.contains(r#""reason":"unavailable""#)
}

/// A server whose store is put back under it answers the call that finds it `unavailable`, ends
/// itself through a drain, `/readyz` failing, its last line `server.stopped` with `why`
/// `store_moved` and its process ending `1`; started again on the same directory, it records the
/// restore before it says it is ready, and serves.
///
/// Scenario: the built program on a directory of the test's own, its drain a second, where the
/// owner declared `agent`, ana and bo registered and ana sent bo `1`. The store is backed up
/// through its port and put back under the era 1 while the server serves; ana sends `2`, then `3`;
/// `/readyz` is asked until the server ends. Then the program is started again on the directory,
/// and ana takes her seat again, under an id of its own, and sends `4`.
///
/// Expected behavior:
/// - `/readyz` is answered 200 before the put back;
/// - ana's sends `2` and `3` are each answered 503 `unavailable`, as registered, and the server,
///   told twice, ends once;
/// - `/readyz` then comes to be answered 503, in the drain;
/// - the server's last line is `server.stopped`, why `store_moved`, the only such line, and its
///   process ends `1`;
/// - started again, it says it is ready, and ana's take and her send `4` land, each at a revision
///   past every one landed before the put back.
#[test]
fn a_store_put_back_under_a_serving_server_ends_it_and_a_start_serves_it_again() {
    let data = missing("munus-moved");
    let mut running = served(&data, &[]);
    let before = status(&running, "/readyz");
    let revisions = landed(&running, 3);

    put_back(&data, 1);
    let sent = [2, 3].map(|n| posted(&running, &send(n)));
    let unready = eventually(|| status(&running, "/readyz").contains(" 503 "));
    let ended = running.ended();
    let out = running.out_once(|_| false);
    let again = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let ready = again.ready();
    let take =
        r#"{"id":"r-ana-again","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#;
    let taken = again.client("ana").act(&dev(), &act(take));
    let sent_again = again.client("ana").act(&dev(), &act(&send(4)));
    let after = if taken.is_ok() && sent_again.is_ok() {
        landed(&again, 2)
    } else {
        Vec::new()
    };

    assert_eq!(before, "HTTP/1.1 200 OK");
    assert!(sent.iter().all(|answer| unavailable(answer)), "{sent:?}");
    assert!(unready, "`/readyz` was never answered 503 in the drain");
    assert_eq!(out.lines().last(), Some(STOPPED), "{out}");
    assert_eq!(
        out.matches(r#""event":"server.stopped""#).count(),
        1,
        "{out}"
    );
    assert_eq!(ended.and_then(|status| status.code()), Some(1));
    assert!(ready.is_some(), "{}", again.err());
    assert!(taken.is_ok(), "{taken:?}");
    assert!(sent_again.is_ok(), "{sent_again:?}");
    let highest = revisions.iter().max().copied().unwrap();
    assert!(
        after.len() == 2 && after.iter().all(|at| *at > highest),
        "{after:?}, {revisions:?}"
    );
}

/// A server nobody calls ends itself by its loops alone where a reaction falls due on the store put
/// back under it: the courier's pass finds it.
///
/// Scenario: the built program on a directory of the test's own, on the held clock, its drain a
/// second, where the owner declared `agent`, ana and bo registered and ana sent bo `1`, and then
/// `deadline`, with a deadline ten seconds on. The store is put back under the era 1, and the
/// clock moved twenty seconds on, past the deadline; nothing else is asked.
///
/// Expected behavior:
/// - the move is answered 200;
/// - from the put back to its end the server writes one line, `server.stopped`, why
///   `store_moved`, and its process ends `1`, taking no connection within four seconds of the move.
#[test]
fn a_server_nobody_calls_ends_itself_where_a_reaction_falls_due() {
    let data = missing("munus-moved-due");
    let mut running = served(&data, &["--clock", "held"]);
    let now = moved(&running, 0).1.unwrap();
    let due = format!(
        r#"{{"id":"d1","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo",["deadline","{}"]],"content":"deadline"}}"#,
        now + 10
    );
    running.client("ana").act(&dev(), &act(&due)).unwrap();
    let before = landed(&running, 4);
    let told = running.out_when(|_| true).lines().count();

    put_back(&data, 1);
    let clock = moved(&running, now + 20).0;
    let gone = eventually_within(Duration::from_secs(4), || {
        status(&running, "/livez") == "refused"
    });
    let ended = running.ended();
    let out = running.out_once(|_| false);

    assert_eq!(clock, 200);
    assert_eq!(before.len(), 4);
    assert_eq!(
        out.lines().skip(told).collect::<Vec<_>>(),
        [STOPPED],
        "{out}"
    );
    assert_eq!(ended.and_then(|status| status.code()), Some(1));
    assert!(
        gone,
        "the server still took a connection four seconds after the move"
    );
}

/// A server with nothing due and no caller has not found its store put back: it serves on, ready,
/// until its first call, which finds it, and then ends itself. One that answers `not_built` serves
/// on.
///
/// Scenario: the built program on a directory of the test's own, its drain a second, where the
/// owner declared `agent`, ana and bo registered and ana sent bo `1`. Ana makes an act of no word
/// the plane reads; the store is put back under the era 1; a second and a half passes with no
/// call; then ana sends `2`.
///
/// Expected behavior:
/// - the act of no word is answered 501 `not_built`, and the server serves on;
/// - after the pause, `/readyz` and `/livez` are still answered 200;
/// - ana's send `2` is answered 503 `unavailable`, and the server then ends, its last line
///   `server.stopped`, why `store_moved`, its process ending `1`.
#[test]
fn an_idle_server_serves_on_until_its_first_call_finds_the_store_put_back() {
    let data = missing("munus-moved-idle");
    let mut running = served(&data, &[]);
    let later = r#"{"id":"l1","act":"a_later_act","as":{"seat":"agent/ana"},"declared":[]}"#;

    let unbuilt = posted(&running, later);
    put_back(&data, 1);
    let (_kept, pause) = std::sync::mpsc::channel::<()>();
    let _paused = pause.recv_timeout(Duration::from_millis(1500));
    let ready = status(&running, "/readyz");
    let lived = status(&running, "/livez");
    let sent = posted(&running, &send(2));
    let ended = running.ended();
    let out = running.out_once(|_| false);

    assert!(unbuilt.starts_with("HTTP/1.1 501 "), "{unbuilt}");
    assert!(unbuilt.contains(r#""reason":"not_built""#), "{unbuilt}");
    assert_eq!(ready, "HTTP/1.1 200 OK");
    assert_eq!(lived, "HTTP/1.1 200 OK");
    assert!(unavailable(&sent), "{sent}");
    assert_eq!(out.lines().last(), Some(STOPPED), "{out}");
    assert_eq!(ended.and_then(|status| status.code()), Some(1));
}
