// SPDX-License-Identifier: Apache-2.0
//! A call tried again: an act under its id, the same bytes each attempt, until an answer, a
//! refusal or the deadline; an act left unsure, which hands back its id and its literal retry; and
//! a wait, held until what it names ends, dropped, and no longer than the longest; and a call
//! answered `busy`, tried again no sooner than its `Retry-After` asks, or ended at once where that
//! is past its deadline.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use munus_client::{Class, Client, Transport, Withheld};
use wire::Waited;

use crate::given::{
    PAIR, SEEN, WAITED, act, busy, client, once, read, receipt, shape, space, transient, written,
};
use crate::scripted::{Heard, Scripted, Step};

/// The seconds that `heard`, a wait, asked to be held for, from its line.
fn seconds(heard: &Heard) -> u16 {
    heard
        .line
        .strip_prefix("POST /v1/spaces/dev/waits?seconds=")
        .and_then(|rest| rest.strip_suffix(" HTTP/1.1"))
        .unwrap()
        .parse()
        .unwrap()
}

/// An act that gets no answer hands back its id and its literal retry, which sends it again byte for byte.
///
/// Scenario: a scripted server that closes the first connection without answering and answers
/// the second with the act's receipt; a client that makes one attempt sends the act `a1`, then
/// sends again the retry its failure handed back (§9, clause 3).
///
/// Expected behavior:
/// - the act fails dropped, and hands back the space `dev`, the id `a1` and the act as it was
///   sent;
/// - the retry is answered with the receipt;
/// - the server heard the same bytes twice, on the route of acts.
#[test]
fn an_act_that_gets_no_answer_hands_back_its_id_and_its_literal_retry() {
    let server = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let client = once(server.address());

    let failure = client.act(&space(), &act()).unwrap_err();
    let retry = failure.retry().unwrap();
    let again = client.again(retry);

    let (first, second) = (server.heard(), server.heard());
    assert_eq!(failure.class(), &Class::Transport(Transport::Dropped));
    assert_eq!(
        (retry.space().as_str(), retry.id().as_str(), retry.body()),
        ("dev", "a1", written(&act()).as_str())
    );
    assert_eq!(again, Ok(receipt()));
    assert_eq!(
        (first.line.as_str(), first.body.as_str()),
        ("POST /v1/spaces/dev/acts HTTP/1.1", retry.body())
    );
    assert_eq!(second, first);
}

/// An act whose answer is lost is tried again under its id, with the same bytes, and answered.
///
/// Scenario: a scripted server that closes the first connection without answering, then answers
/// 503 with a problem whose code is `transient`, then answers with the act's receipt; the client
/// sends the act `a1` once, tried again as by default.
///
/// Expected behavior:
/// - the act is answered with its receipt;
/// - the server heard three requests, each with the same line, headers and bytes.
#[test]
fn an_act_whose_answer_is_lost_is_tried_again_under_its_id_with_the_same_bytes() {
    let server = Scripted::start(vec![
        Step::Drop,
        Step::Answer(503, transient()),
        Step::Answer(200, written(&receipt())),
    ]);

    let answered = client(server.address()).act(&space(), &act());

    let heard = [server.heard(), server.heard(), server.heard()];
    assert_eq!(answered, Ok(receipt()));
    assert_eq!(heard[1], heard[0]);
    assert_eq!(heard[2], heard[0]);
}

/// A refusal is never tried again.
///
/// Scenario: a scripted server that answers 409 with the problem of the limit for a pair, and
/// would answer a second request with the act's receipt; the client sends the act `a1` once,
/// tried again as by default.
///
/// Expected behavior:
/// - the act is refused with that problem;
/// - the server heard one request.
#[test]
fn a_refusal_is_never_tried_again() {
    let server = Scripted::start(vec![
        Step::Answer(409, PAIR.to_owned()),
        Step::Answer(200, written(&receipt())),
    ]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    assert_eq!(failure.class(), &Class::Refused(Box::new(shape(PAIR))));
    assert_eq!(server.rest().len(), 1);
}

/// The deadline cuts a call that is still being tried, and an act cut so hands back its retry.
///
/// Scenario: a scripted server that closes the first connection without answering, then never
/// answers; a client with 10 s for an answer and a deadline of 100 ms sends the act `a1`.
///
/// Expected behavior:
/// - the act fails late, cut by the deadline during its second attempt, long before that
///   attempt's own 10 s;
/// - it hands back its retry, the id `a1`;
/// - the server heard two requests.
#[test]
fn the_deadline_cuts_a_call_that_is_still_being_tried() {
    let server = Scripted::start(vec![Step::Drop, Step::Silent]);
    let client = client(server.address())
        .answer_within(Duration::from_secs(10))
        .deadline(Duration::from_millis(100));

    let failure = client.act(&space(), &act()).unwrap_err();

    assert_eq!(failure.class(), &Class::Transport(Transport::Late));
    assert_eq!(failure.retry().map(|retry| retry.id().as_str()), Some("a1"));
    assert_eq!(server.rest().len(), 2);
}

/// The failure that stood when the deadline passed between two attempts is the call's.
///
/// Scenario: a scripted server that answers every request 503 with a problem whose code is
/// `transient`; a client that pauses up to an hour between attempts, with a deadline of 100 ms,
/// sends the act `a1`, so that the deadline passes while the client pauses.
///
/// Expected behavior:
/// - the act is refused with that problem, the failure that stood, and not cut late;
/// - it hands back its retry, the id `a1`: a server that cannot finish may have recorded it.
#[test]
fn the_failure_that_stood_when_the_deadline_passed_between_two_attempts_is_the_call_s() {
    let server = Scripted::start(vec![Step::Answer(503, transient())]);
    let hour = Duration::from_secs(3600);
    let client = client(server.address())
        .backoff(hour, hour)
        .deadline(Duration::from_millis(100));

    let failure = client.act(&space(), &act()).unwrap_err();

    assert_eq!(
        failure.class(),
        &Class::Refused(Box::new(shape(&transient())))
    );
    assert_eq!(failure.retry().map(|retry| retry.id().as_str()), Some("a1"));
}

/// A call answered `busy` with `Retry-After: 1` is tried again no sooner than a second later,
/// though the client's own pause is at most four milliseconds.
///
/// Scenario: a scripted server that answers the first request 503 `busy`, asking for a pause of a
/// second, and the second with a task seen; the client, whose pause starts at 1 ms and grows to
/// 4 ms, reads.
///
/// Expected behavior:
/// - the read is answered the task;
/// - it took at least a second;
/// - the server heard two requests, the same.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "that the client waited what the server asked is a matter of time"
)]
fn a_busy_answer_is_tried_again_no_sooner_than_its_retry_after_asks() {
    let server = Scripted::start(vec![
        Step::Paused(503, busy(), 1),
        Step::Answer(200, SEEN.to_owned()),
    ]);

    let began = Instant::now();
    let seen = client(server.address()).read(&space(), &read());
    let took = began.elapsed();

    let heard = [server.heard(), server.heard()];
    assert_eq!(seen, Ok(shape(SEEN)));
    assert!(took >= Duration::from_secs(1), "{took:?}");
    assert_eq!(heard[1], heard[0]);
}

/// A call answered `busy` with a pause past its deadline ends at once, refused `busy`, and is not
/// tried again.
///
/// Scenario: a scripted server that answers every request 503 `busy`, asking for a pause of a
/// minute; a client whose deadline is a second reads.
///
/// Expected behavior:
/// - the read fails with that problem, within half a second;
/// - the server heard one request.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "that the client did not wait past its deadline is a matter of time"
)]
fn a_pause_asked_past_the_deadline_is_not_waited() {
    let server = Scripted::start(vec![Step::Paused(503, busy(), 60)]);
    let client = client(server.address()).deadline(Duration::from_secs(1));

    let began = Instant::now();
    let failure = client.read(&space(), &read()).unwrap_err();
    let took = began.elapsed();

    assert_eq!(failure.class(), &Class::Refused(Box::new(shape(&busy()))));
    assert!(took < Duration::from_millis(500), "{took:?}");
    let _first = server.heard();
    assert_eq!(server.rest(), Vec::new());
}

/// A wait is held past an ordinary call's time, and answered once what it names has ended.
///
/// Scenario: a scripted server that holds its answer to the first request until the test lets it
/// go, and never answers the second; a client with 50 ms for an answer waits one second on the
/// task `t1`. Once the server has heard the wait, the client reads on another connection, which
/// is late after 50 ms; then the test lets the wait's answer go, a task that has ended.
///
/// Expected behavior:
/// - the server heard the wait on `POST /v1/spaces/dev/waits?seconds=1`;
/// - the read, made after the wait, failed late while the wait was still held;
/// - the wait is answered with the task that has ended.
#[test]
fn a_wait_is_held_past_an_ordinary_call_s_time_and_answered_once_what_it_names_has_ended() {
    let server = Scripted::start(vec![Step::Held(200, WAITED.to_owned()), Step::Silent]);
    let client = client(server.address())
        .attempts(NonZeroU32::MIN)
        .answer_within(Duration::from_millis(50));
    let waiting = client.clone();
    let wait = std::thread::spawn(move || waiting.wait(&space(), &read(), 1));

    let held = server.heard();
    let ordinary = client.read(&space(), &read()).unwrap_err();
    server.release();
    let waited = wait.join().unwrap();

    assert_eq!(held.line, "POST /v1/spaces/dev/waits?seconds=1 HTTP/1.1");
    assert_eq!(ordinary.class(), &Class::Transport(Transport::Late));
    assert_eq!(waited, Ok(shape::<Waited>(WAITED)));
}

/// A wait the transport drops fails dropped with no retry, and its next attempt asks only for the seconds that are left.
///
/// Scenario: a scripted server that closes the first two connections without answering, then
/// answers with a task that has ended; a client that makes one attempt waits 60 seconds on the
/// task `t1`, then a client tried again as by default waits as long on it.
///
/// Expected behavior:
/// - the first wait fails dropped, and hands back no retry: a wait writes nothing;
/// - the second is answered with the task that has ended, on its second attempt;
/// - the server heard the same read three times, the first of each wait for 60 seconds, and the
///   second attempt for the whole seconds left, under 60 and over 50.
#[test]
fn a_wait_the_transport_drops_fails_dropped_and_asks_again_only_for_the_seconds_left() {
    let server = Scripted::start(vec![
        Step::Drop,
        Step::Drop,
        Step::Answer(200, WAITED.to_owned()),
    ]);
    let once = once(server.address());

    let dropped = once.wait(&space(), &read(), 60).unwrap_err();
    let waited = client(server.address()).wait(&space(), &read(), 60);

    let heard = [server.heard(), server.heard(), server.heard()];
    assert_eq!(dropped.class(), &Class::Transport(Transport::Dropped));
    assert_eq!(dropped.retry(), None);
    assert_eq!(waited, Ok(shape::<Waited>(WAITED)));
    assert_eq!(heard[1], heard[0]);
    assert_eq!(heard[2].body, heard[0].body);
    assert_eq!(seconds(&heard[0]), 60);
    assert!((51..60).contains(&seconds(&heard[2])), "{}", heard[2].line);
}

/// A wait past the longest is withheld, and the longest is sent.
///
/// Scenario: a scripted server that answers every wait with a task that has ended; the client
/// waits on the task `t1` for 301 seconds, then for the most a number of 16 bits says, then for
/// 300, the longest.
///
/// Expected behavior:
/// - the first two are withheld as too long, and hand back no retry;
/// - the third is answered;
/// - the server heard the third alone, for 300 seconds.
#[test]
fn a_wait_past_the_longest_is_withheld_and_the_longest_is_sent() {
    let server = Scripted::start(vec![Step::Answer(200, WAITED.to_owned())]);
    let client = client(server.address());

    let past = [301, u16::MAX].map(|seconds| {
        let failure = client.wait(&space(), &read(), seconds).unwrap_err();
        (failure.class().clone(), failure.retry().cloned())
    });
    let longest = client.wait(&space(), &read(), Client::LONGEST_WAIT);

    let too_long = (Class::Withheld(Withheld::TooLong), None);
    assert_eq!(past, [too_long.clone(), too_long]);
    assert_eq!(longest, Ok(shape::<Waited>(WAITED)));
    assert_eq!(
        server.rest().iter().map(seconds).collect::<Vec<u16>>(),
        [300]
    );
}

/// Refused connections in a row end a call at the time its caller states, from the first of them,
/// and tell once that it tries again; with no time stated, only the deadline ends it.
///
/// Scenario: an address where nothing listens; a client that ends refusals after 300 ms, within a
/// deadline of 5 s, telling a count, reads the task `t1`; then a client that states no such time,
/// within a deadline of 400 ms, reads it.
///
/// Expected behavior:
/// - the first fails `refused` within 2 s, not at its deadline, and told once, of 300 ms;
/// - the second fails at its deadline, having tried again until then: refused, or not connected
///   where the cut finds it connecting, and never late, as no attempt was answered.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test measures how long a real refused connection is tried again"
)]
fn refused_connections_end_a_call_at_its_stated_time_and_tell_once() {
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let telling = std::sync::Arc::clone(&told);
    let nobody = crate::scripted::nobody();
    let soon = client(nobody.address())
        .deadline(Duration::from_secs(5))
        .refused_within(Duration::from_millis(300))
        .telling(std::sync::Arc::new(move |within| {
            telling.lock().unwrap().push(within);
        }));
    let late = client(nobody.address()).deadline(Duration::from_millis(400));

    let begun = std::time::Instant::now();
    let failure = soon.read(&space(), &read()).unwrap_err();
    let took = begun.elapsed();
    let begun = std::time::Instant::now();
    let failed_late = late.read(&space(), &read()).unwrap_err();
    let took_late = begun.elapsed();

    assert_eq!(failure.class(), &Class::Transport(Transport::Refused));
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert_eq!(*told.lock().unwrap(), [Duration::from_millis(300)]);
    // At its deadline the call is cut, between attempts or as one connects.
    assert!(
        matches!(
            failed_late.class(),
            Class::Transport(Transport::Refused | Transport::Unconnected)
        ),
        "{failed_late:?}"
    );
    assert!(took_late >= Duration::from_millis(400), "{took_late:?}");
}

/// A server that listens again inside the stated time is reached, as one started again is.
///
/// Scenario: an address where nothing listens for 500 ms, its port held, then a scripted server
/// there that answers a read with nothing seen; a client that ends refusals after 5 s reads the
/// task `t1`.
///
/// Expected behavior:
/// - the read is answered, nothing seen, and the server heard it.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the gap before a server listens again is real time, as a restart's is"
)]
fn a_server_listening_again_inside_the_time_is_reached() {
    let nobody = crate::scripted::nobody();
    let address = nobody.address();
    let starting = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        // The port is held until the server binds it, so that no other test's server is given it.
        drop(nobody);
        Scripted::start_at(
            address,
            vec![Step::Answer(200, r#"{"nothing":{}}"#.to_owned())],
        )
    });
    let client = client(address).refused_within(Duration::from_secs(5));

    let seen = client.read(&space(), &read());

    let server = starting.join().unwrap();
    assert_eq!(
        seen.unwrap(),
        wire::Seen::Nothing(wire::NothingSeen::default())
    );
    assert!(server.heard().line.contains("/reads"));
}

/// What a server says to each call before it answers: `busy`, or nothing, the connection closed.
#[derive(Clone, Copy, Debug)]
enum Before {
    /// `busy`, as a problem.
    Busy,
    /// Nothing: the connection is closed.
    Dropped,
}

/// Starts a server on a port the system chooses, which says to each call what `before` says until
/// `after` has passed since it started, then that nothing is seen; returns its address. Each
/// connection is one request.
#[expect(
    clippy::disallowed_methods,
    reason = "the server's answers change after a span of real time, as a drain's do"
)]
fn changing(after: Duration, before: Before) -> std::net::SocketAddr {
    use std::io::{Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let begun = std::time::Instant::now();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut heard = Vec::new();
            let mut chunk = [0_u8; 4096];
            while !heard.windows(4).any(|end| end == b"\r\n\r\n") {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break;
                }
                heard.extend_from_slice(&chunk[..read]);
            }
            let (status, body) = if begun.elapsed() >= after {
                (200, r#"{"nothing":{}}"#.to_owned())
            } else if matches!(before, Before::Busy) {
                let busy = wire::Problem::new(wire::Refusal::busy(), 503, None).unwrap();
                (503, serde_json::to_string(&busy).unwrap())
            } else {
                continue;
            };
            let kind = if status == 200 {
                "application/json"
            } else {
                "application/problem+json"
            };
            let _written = write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

/// A call whose caller states a short time for refused connections keeps its whole deadline for
/// a server that answers `busy`, and for one that drops the connection, as a drain does.
///
/// Scenario: a server that answers every call `busy` for 800 ms, then answers; then one that
/// closes each connection unanswered for 800 ms, then answers; each read by a client that ends
/// refused connections after 300 ms, within a deadline of 5 s.
///
/// Expected behavior:
/// - each read is answered, nothing seen: neither a `busy` nor a dropped connection is ended at
///   the short time.
#[test]
fn a_short_time_for_refusals_leaves_busy_and_dropped_calls_their_deadline() {
    for before in [Before::Busy, Before::Dropped] {
        let address = changing(Duration::from_millis(800), before);
        let client = client(address)
            .backoff(Duration::from_millis(20), Duration::from_millis(40))
            .deadline(Duration::from_secs(5))
            .refused_within(Duration::from_millis(300));

        let seen = client.read(&space(), &read());

        assert_eq!(
            seen.unwrap(),
            wire::Seen::Nothing(wire::NothingSeen::default()),
            "{before:?}"
        );
    }
}

/// A call that meets only refused connections ends at the time its caller states, not a pause
/// later: no pause outlasts that time, and no attempt starts after it.
///
/// Scenario: an address where nothing listens; a client whose pauses are drawn under 60 s, that
/// ends refused connections after 300 ms, within a deadline of 120 s, reads the task `t1`.
///
/// Expected behavior:
/// - it fails `refused` at 300 ms or after, and under 1 s: a pause not clipped is drawn anywhere
///   under 60 s, so it would end past a second all but once in a hundred, while a clipped one ends
///   at the window, and a second leaves a shared machine's slowness room.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test measures when a real refused connection's call ends"
)]
fn refused_connections_end_a_call_at_its_stated_time_not_a_pause_later() {
    let nobody = crate::scripted::nobody();
    let client = client(nobody.address())
        .backoff(Duration::from_secs(60), Duration::from_secs(60))
        .deadline(Duration::from_secs(120))
        .refused_within(Duration::from_millis(300));

    let begun = std::time::Instant::now();
    let failure = client.read(&space(), &read()).unwrap_err();
    let took = begun.elapsed();

    assert_eq!(failure.class(), &Class::Transport(Transport::Refused));
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_secs(1),
        "{took:?}"
    );
}

/// A server's `Retry-After` and a stated time for refused connections hold together: refusals
/// that stop within their time leave the call to the server, whose asked pause is waited whole,
/// never cut short by the time the refusals had.
///
/// Scenario: an address where nothing listens for 200 ms, then a scripted server there that answers
/// the first request 503 `busy`, asking for a pause of a second, and the second with a task seen; a
/// client that ends refusals after 500 ms, within a deadline of 5 s, reads the task `t1`.
///
/// Expected behavior:
/// - the read is answered the task;
/// - it took at least 1.2 s: the refusals, then the whole second the server asked for.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "that the client waited what the server asked after refusals is a matter of time"
)]
fn a_retry_after_is_waited_whole_after_refusals_within_their_time() {
    let nobody = crate::scripted::nobody();
    let address = nobody.address();
    let client = client(address)
        .deadline(Duration::from_secs(5))
        .refused_within(Duration::from_millis(500));

    let began = Instant::now();
    let reading = std::thread::spawn(move || client.read(&space(), &read()));
    let (_pace, paced) = std::sync::mpsc::channel::<()>();
    let _paused = paced.recv_timeout(Duration::from_millis(200));
    // The port is held until the server binds it, so that no other test's server is given it.
    drop(nobody);
    let server = Scripted::start_at(
        address,
        vec![
            Step::Paused(503, busy(), 1),
            Step::Answer(200, SEEN.to_owned()),
        ],
    );
    let seen = reading.join().unwrap();
    let took = began.elapsed();

    let _heard = server.heard();
    assert_eq!(seen, Ok(shape(SEEN)));
    assert!(took >= Duration::from_millis(1_200), "{took:?}");
}
