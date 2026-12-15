// SPDX-License-Identifier: Apache-2.0
//! Each call on its route of the API's version 1, answered with its typed answer, and what every
//! call states in its headers, the server named by an address or by a name.

use munus_client::{Client, Server};
use wire::{Advance, Advanced, Natural, NothingSeen, Seen, Signalled, Text, Until, Waited};

use crate::given::{
    SEEN, SIGNALLED, TOKEN, WAITED, act, client, principal, pull, read, receipt, shape, space,
    written,
};
use crate::scripted::{Scripted, Step};

/// An act is sent to its space's route of acts and answered with its receipt.
///
/// Scenario: a scripted server that answers 200 with the receipt of the act `a1`; the client
/// sends that act to the space `dev`.
///
/// Expected behavior:
/// - the call answers the receipt;
/// - the server heard `POST /v1/spaces/dev/acts`;
/// - it heard the act as the wire writes it.
#[test]
fn an_act_is_sent_to_its_space_s_route_of_acts_and_answered_with_its_receipt() {
    let server = Scripted::start(vec![Step::Answer(200, written(&receipt()))]);

    let answered = client(server.address()).act(&space(), &act());

    let heard = server.heard();
    assert_eq!(answered, Ok(receipt()));
    assert_eq!(heard.line, "POST /v1/spaces/dev/acts HTTP/1.1");
    assert_eq!(heard.body, written(&act()));
}

/// A signal is sent to its space's route of signals and answered with what munus kept.
///
/// Scenario: a scripted server that answers 200 with a pull's answer, the turn `u1` showing the
/// task `t1`; the client sends a pull into `u1` to the space `dev`.
///
/// Expected behavior:
/// - the call answers what was kept;
/// - the server heard `POST /v1/spaces/dev/signals`;
/// - it heard the pull as the wire writes it.
#[test]
fn a_signal_is_sent_to_its_space_s_route_of_signals_and_answered_with_what_munus_kept() {
    let server = Scripted::start(vec![Step::Answer(200, SIGNALLED.to_owned())]);

    let answered = client(server.address()).signal(&space(), &pull());

    let heard = server.heard();
    assert_eq!(answered, Ok(shape::<Signalled>(SIGNALLED)));
    assert_eq!(heard.line, "POST /v1/spaces/dev/signals HTTP/1.1");
    assert_eq!(heard.body, written(&pull()));
}

/// A read is sent to its space's route of reads and answered with what is seen.
///
/// Scenario: a scripted server that answers 200 with a task seen waiting; the client reads the
/// task `t1` in the space `dev`.
///
/// Expected behavior:
/// - the call answers what is seen;
/// - the server heard `POST /v1/spaces/dev/reads`;
/// - it heard the read as the wire writes it.
#[test]
fn a_read_is_sent_to_its_space_s_route_of_reads_and_answered_with_what_is_seen() {
    let server = Scripted::start(vec![Step::Answer(200, SEEN.to_owned())]);

    let answered = client(server.address()).read(&space(), &read());

    let heard = server.heard();
    assert_eq!(answered, Ok(shape::<Seen>(SEEN)));
    assert_eq!(heard.line, "POST /v1/spaces/dev/reads HTTP/1.1");
    assert_eq!(heard.body, written(&read()));
}

/// Nothing there reaches the caller as an answer: a read that sees nothing is answered nothing
/// seen, never a failure.
///
/// Scenario: a scripted server that answers 200 with `{"nothing":{}}`, as a server answers a read
/// of what does not exist and of what its reader may not see alike; the client reads the task
/// `t1` in the space `dev`.
///
/// Expected behavior:
/// - the call answers nothing seen;
/// - the server heard one request.
#[test]
fn nothing_there_reaches_the_caller_as_an_answer_never_a_failure() {
    let server = Scripted::start(vec![Step::Answer(200, r#"{"nothing":{}}"#.to_owned())]);

    let answered = client(server.address()).read(&space(), &read());

    assert_eq!(answered, Ok(Seen::Nothing(NothingSeen::new())));
    let heard = [vec![server.heard()], server.rest()].concat();
    assert_eq!(heard.len(), 1);
}

/// A wait is sent to its space's route of waits with its seconds, and answered with what it waited for.
///
/// Scenario: a scripted server that answers 200 with a wait on a task that has ended; the client
/// waits 60 seconds on the task `t1` in the space `dev`.
///
/// Expected behavior:
/// - the call answers what the wait answered;
/// - the server heard `POST /v1/spaces/dev/waits?seconds=60`;
/// - it heard the read as the wire writes it.
#[test]
fn a_wait_is_sent_to_its_space_s_route_of_waits_with_its_seconds_and_answered_with_what_it_waited_for()
 {
    let server = Scripted::start(vec![Step::Answer(200, WAITED.to_owned())]);

    let answered = client(server.address()).wait(&space(), &read(), 60);

    let heard = server.heard();
    assert_eq!(answered, Ok(shape::<Waited>(WAITED)));
    assert_eq!(heard.line, "POST /v1/spaces/dev/waits?seconds=60 HTTP/1.1");
    assert_eq!(heard.body, written(&read()));
}

/// A wait until asked is sent to the route of waits with its seconds and `until=asked`.
///
/// Scenario: a scripted server that answers 200 with a task that asks; the client waits 30
/// seconds on the task `t1` in the space `dev`, until asked.
///
/// Expected behavior:
/// - the call answers `asked`;
/// - the server heard `POST /v1/spaces/dev/waits?seconds=30&until=asked`.
#[test]
fn a_wait_until_asked_is_sent_with_its_seconds_and_until_asked() {
    const ASKED: &str =
        r#"{"waited":"asked","seen":[{"task":{"position":"input_required","unattended":false}}]}"#;
    let server = Scripted::start(vec![Step::Answer(200, ASKED.to_owned())]);

    let answered = client(server.address()).wait_until(&space(), &read(), 30, Until::Asked);

    let heard = server.heard();
    assert_eq!(answered, Ok(shape::<Waited>(ASKED)));
    assert_eq!(
        heard.line,
        "POST /v1/spaces/dev/waits?seconds=30&until=asked HTTP/1.1"
    );
}

/// A move of the held clock is sent to the clock's route and answered with the time it holds.
///
/// Scenario: a scripted server that answers 200 with the time `160`; the client moves the held
/// clock to `160`.
///
/// Expected behavior:
/// - the call answers the time `160`;
/// - the server heard `POST /v1/clock`;
/// - it heard the move as the wire writes it, `{"to":"160"}`.
#[test]
fn a_move_of_the_held_clock_is_sent_to_the_clock_s_route_and_answered_with_the_time_it_holds() {
    let server = Scripted::start(vec![Step::Answer(200, r#"{"now":"160"}"#.to_owned())]);

    let answered = client(server.address()).clock(&Advance::new(Natural::from(160)));

    let heard = server.heard();
    assert_eq!(answered, Ok(Advanced::new(Natural::from(160))));
    assert_eq!(heard.line, "POST /v1/clock HTTP/1.1");
    assert_eq!(heard.body, r#"{"to":"160"}"#);
}

/// Every call states the server it is for, the token and the principal, and what it sends and takes, and the API's version only in its path.
///
/// Scenario: a scripted server that answers 401 to every request; the client makes each of its
/// four calls once.
///
/// Expected behavior:
/// - the server heard four requests, each with the same headers, and no other: `host`, the
///   server's address; `authorization`, `Bearer` and the token; `munus-principal`, `ana`;
///   `content-type`, JSON; `accept`, JSON or a problem; and the body's length. No header states
///   the API's version, which is the path's, `/v1/`.
#[test]
fn every_call_states_the_server_the_token_and_the_principal() {
    let server = Scripted::start(vec![Step::Answer(401, String::new())]);
    let client = client(server.address());

    let _act = client.act(&space(), &act());
    let _signal = client.signal(&space(), &pull());
    let _read = client.read(&space(), &read());
    let _wait = client.wait(&space(), &read(), 1);

    let stated: Vec<Vec<(String, String)>> = (0..4)
        .map(|_| {
            let mut headers = server.heard().headers;
            headers.retain(|(name, _)| name != "content-length");
            headers.sort();
            headers
        })
        .collect();
    let expected = vec![
        (
            "accept".to_owned(),
            "application/json, application/problem+json".to_owned(),
        ),
        ("authorization".to_owned(), format!("Bearer {TOKEN}")),
        ("content-type".to_owned(), "application/json".to_owned()),
        ("host".to_owned(), server.address().to_string()),
        (
            "munus-principal".to_owned(),
            principal().as_str().to_owned(),
        ),
    ];
    assert_eq!(stated, vec![expected; 4]);
}

/// A client made with an issuer's token states no principal, which the token names, and its
/// retry names none.
///
/// Scenario: a scripted server that drops the first connection and answers 401 to the next; a
/// client made by `Client::issued` sends the act `a1`, then reads a task.
///
/// Expected behavior:
/// - neither request states `munus-principal`, and each carries the token as `Bearer`;
/// - the act is left unsure, and its retry is written with no `principal`.
#[test]
fn a_client_with_an_issuer_s_token_states_no_principal_and_its_retry_names_none() {
    let server = Scripted::start(vec![Step::Drop, Step::Answer(401, String::new())]);
    let client = Client::issued(server.address(), TOKEN)
        .unwrap()
        .attempts(std::num::NonZeroU32::MIN);

    let failure = client.act(&space(), &act()).unwrap_err();
    let _read = client.read(&space(), &read());

    for heard in [server.heard(), server.heard()] {
        let names: Vec<&str> = heard
            .headers
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert!(!names.contains(&"munus-principal"), "{names:?}");
        assert!(
            heard
                .headers
                .contains(&("authorization".to_owned(), format!("Bearer {TOKEN}"))),
            "{:?}",
            heard.headers
        );
    }
    let retry = failure.retry().unwrap();
    assert_eq!(retry.principal(), None);
    assert!(!written(retry).contains("principal"), "{}", written(retry));
}

/// A space whose name is no segment of a path is written as one.
///
/// Scenario: a scripted server that answers 200 with a task seen; the client reads in the space
/// `ops team/é`, which holds a space, a slash and a letter outside ASCII.
///
/// Expected behavior:
/// - the server heard the space written as one segment, each of those bytes as `%` and two
///   hexadecimal digits: `POST /v1/spaces/ops%20team%2F%C3%A9/reads`.
#[test]
fn a_space_whose_name_is_no_segment_of_a_path_is_written_as_one() {
    let server = Scripted::start(vec![Step::Answer(200, SEEN.to_owned())]);
    let named = Text::new("ops team/é").unwrap();

    let _read = client(server.address()).read(&named, &read());

    assert_eq!(
        server.heard().line,
        "POST /v1/spaces/ops%20team%2F%C3%A9/reads HTTP/1.1"
    );
}

/// A server named by a name is called at an address the name resolves to, and the call states the
/// name as its host.
///
/// Scenario: a scripted server on `127.0.0.1` that answers 200 with a task seen; a client of
/// `http://localhost:<port>` reads the task `t1` in the space `dev`.
///
/// Expected behavior:
/// - the call answers what is seen;
/// - the server heard the read with the `host` header `localhost:<port>`.
#[test]
fn a_server_named_by_a_name_is_called_at_its_address_and_the_call_states_the_name() {
    let server = Scripted::start(vec![Step::Answer(200, SEEN.to_owned())]);
    let named: Server = format!("http://localhost:{}", server.address().port())
        .parse()
        .unwrap();
    let client = Client::new(named, TOKEN, &principal()).unwrap();

    let answered = client.read(&space(), &read());

    let heard = server.heard();
    let host = heard.headers.iter().find(|(name, _)| name == "host");
    assert_eq!(answered, Ok(shape::<Seen>(SEEN)));
    assert_eq!(
        host.map(|(_, value)| value.as_str()),
        Some(format!("localhost:{}", server.address().port()).as_str())
    );
}
