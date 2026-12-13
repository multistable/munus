// SPDX-License-Identifier: Apache-2.0
//! Who calls: a call that lacks the token is answered one 401, whatever it asks; the token is in
//! no answer and no `Debug`; a call naming another host than the loopback's is refused before
//! anything else, and one naming it by either name, with or without a port, is served; and a call
//! states its principal once, as text.

use std::fmt::Write as _;

use machine::Development;
use wire::{Open, Reason};

use crate::routes::{ACT, READ, a_seat, answering};
use crate::served::{Call, QUICK, Served, TOKEN, sent};

/// The ways a call may lack the token, each a change of a call that carries it.
fn lacking(call: &Call) -> Vec<Call> {
    let token = format!("Bearer {TOKEN}");
    vec![
        call.clone().without("authorization"),
        call.clone().with(
            "authorization",
            "Bearer dev_ffeeddccbbaa99887766554433221100",
        ),
        call.clone()
            .with("authorization", &format!("Bearer\t{TOKEN}")),
        call.clone().with("authorization", TOKEN),
        call.clone()
            .with("authorization", &format!("Basic {TOKEN}")),
        call.clone().with("authorization", &format!("{token}0")),
        call.clone().with("authorization", "Bearer"),
        call.clone().also("authorization", &token),
    ]
}

/// A call that lacks the token is answered one 401, byte for byte, whatever its path, its method
/// and its body.
///
/// Scenario: a server over a machine that answers every call. Eight calls, each lacking the
/// token one way: no `authorization`; another token; a tab after `Bearer`; the token alone;
/// `Basic`; the token with a character more; `Bearer` alone; and the token right but sent twice.
/// Each is made of nine calls: a post to `acts`, `signals`, `reads` and `waits` of `dev`, to
/// `acts` of a space not served, to `/v1/clock`, to a path no route has, `POST /livez`, and a
/// `GET` of `acts`.
///
/// Expected behavior:
/// - each of the 72 is answered 401, byte for byte the same answer;
/// - its problem is `unauthenticated`, of the code `unauthenticated`, with no detail, and it
///   carries `www-authenticate: Bearer`;
/// - the machine is asked nothing.
#[test]
fn a_call_that_lacks_the_token_is_answered_one_401_whatever_it_asks() {
    let served = Served::start(answering(a_seat()), QUICK);
    let calls = [
        served.post("acts", ACT),
        served.post("signals", READ),
        served.post("reads", READ),
        served.post("waits", READ),
        served.call("POST", "/v1/spaces/elsewhere/acts", ACT),
        served.call("POST", "/v1/clock", r#"{"to":"60"}"#),
        served.call("POST", "/nowhere", ""),
        served.call("POST", "/livez", ""),
        served.call("GET", "/v1/spaces/dev/acts", ""),
    ];

    let answers: Vec<_> = (calls.iter())
        .flat_map(|call| lacking(call).into_iter().map(|lacking| lacking.send()))
        .collect();

    assert_eq!(answers.len(), 72);
    let first = &answers[0];
    assert!(
        answers.iter().all(|answer| answer.raw == first.raw),
        "{answers:?}"
    );
    let problem = first.problem();
    assert_eq!(
        (first.status, problem.refusal().reason()),
        (401, &Open::Known(Reason::Unauthenticated))
    );
    assert!(problem.refusal().details().is_empty());
    assert_eq!(first.header("www-authenticate"), Some("Bearer"));
    assert_eq!(served.machine.asked(), []);
}

/// The token is in no answer, refused or not, and in no `Debug` of it.
///
/// Scenario: a server over a machine that answers every call. Calls that are answered 200, and
/// refused for each check of who calls, its route and its form, each carrying the token; and the
/// token's `Debug`.
///
/// Expected behavior:
/// - no answer holds the token's text;
/// - its `Debug` does not hold it either.
#[test]
fn the_token_is_in_no_answer_and_no_debug() {
    let served = Served::start(answering(a_seat()), QUICK);
    let calls = [
        served.post("acts", ACT),
        served.post("reads", READ),
        served.call("GET", "/livez", ""),
        served.post("reads", READ).with("host", "evil.example"),
        served.post("reads", "{"),
        served.call("POST", "/nowhere", ""),
        served.call("GET", "/v1/spaces/dev/reads", ""),
        served.call("POST", "/v1/spaces/elsewhere/reads", READ),
        served.post("reads", READ).without("munus-principal"),
    ];

    let answers: Vec<_> = calls.iter().map(Call::send).collect();
    let debug = format!("{:?}", Development::new(TOKEN));

    let mut seen = String::new();
    for answer in &answers {
        let _written = write!(seen, "{}", String::from_utf8_lossy(&answer.raw));
    }
    assert!(!seen.contains(TOKEN), "{seen}");
    assert!(!seen.contains(TOKEN.trim_start_matches("dev_")), "{seen}");
    assert_eq!(debug, "Development(…)");
}

/// A call that names another host than the loopback's is refused `foreign_host`, 421, before its
/// token or its route is looked at.
///
/// Scenario: a server over a machine that answers every call. Reads of `dev` carrying the token,
/// naming as their host: another name, with and without the server's port; names that only begin
/// with the loopback's; the IPv6 loopback; none; and the server's own twice beside another. Then a
/// read whose line gives another host in full beside a `Host` that names the server; one whose line
/// gives the server in full beside a `Host` that names another, so that neither is believed over
/// the other; and health naming another host.
///
/// Expected behavior:
/// - each is answered 421, its problem `foreign_host`, with no detail;
/// - the machine is asked nothing.
#[test]
fn a_call_naming_another_host_is_refused_before_anything_else() {
    let served = Served::start(answering(a_seat()), QUICK);
    let port = served.address.port();
    let read = served.post("reads", READ);
    let mut calls: Vec<Call> = [
        "evil.example".to_owned(),
        format!("evil.example:{port}"),
        format!("127.0.0.1.evil.example:{port}"),
        format!("localhost.evil.example:{port}"),
        format!("[::1]:{port}"),
        format!("127.0.0.1:{port}x"),
    ]
    .iter()
    .map(|host| read.clone().with("host", host))
    .collect();
    calls.push(read.clone().without("host"));
    calls.push(read.clone().also("host", "evil.example"));
    let mut in_full = read.clone();
    in_full.line = "POST http://evil.example/v1/spaces/dev/reads HTTP/1.1".to_owned();
    calls.push(in_full);
    let mut ours_in_full = read.clone().with("host", "evil.example");
    ours_in_full.line = format!("POST http://127.0.0.1:{port}/v1/spaces/dev/reads HTTP/1.1");
    calls.push(ours_in_full);
    calls.push(
        served
            .call("GET", "/livez", "")
            .with("host", "evil.example"),
    );

    let answers: Vec<_> = calls.iter().map(Call::send).collect();

    for answer in &answers {
        let problem = answer.problem();
        assert_eq!(answer.status, 421, "{answer:?}");
        assert_eq!(
            problem.refusal().reason(),
            &Open::Known(Reason::ForeignHost)
        );
        assert!(problem.refusal().details().is_empty());
    }
    assert_eq!(served.machine.asked(), []);
}

/// A call that names the loopback by either name, with or without a port, is served.
///
/// Scenario: a server over a machine that answers every read. Reads of `dev` naming as their host
/// `127.0.0.1` and `localhost`, each with the server's port and without, `localhost` in capitals,
/// and a read whose line gives `127.0.0.1` and the port in full.
///
/// Expected behavior:
/// - each is answered 200.
#[test]
fn a_call_naming_the_loopback_by_either_name_with_or_without_its_port_is_served() {
    let served = Served::start(answering(a_seat()), QUICK);
    let port = served.address.port();
    let read = served.post("reads", READ);
    let mut calls: Vec<Call> = [
        "127.0.0.1".to_owned(),
        format!("127.0.0.1:{port}"),
        "localhost".to_owned(),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ]
    .iter()
    .map(|host| read.clone().with("host", host))
    .collect();
    let mut in_full = read.clone();
    in_full.line = format!("POST http://127.0.0.1:{port}/v1/spaces/dev/reads HTTP/1.1");
    calls.push(in_full);

    let statuses: Vec<u16> = calls.iter().map(|call| call.send().status).collect();

    assert_eq!(statuses, [200; 6]);
}

/// A call states its principal once, as text that is not empty, or is refused `malformed`, 400.
///
/// Scenario: a server over a machine that answers every read. Reads of `dev` carrying the token:
/// with no `munus-principal`; with it twice; empty; and holding bytes that are not UTF-8.
///
/// Expected behavior:
/// - each is answered 400, its problem `malformed`, whose `said` names `munus-principal`;
/// - the machine is asked nothing.
#[test]
fn a_call_states_its_principal_once_as_text() {
    let served = Served::start(answering(a_seat()), QUICK);
    let read = served.post("reads", READ);
    let not_utf8 = {
        let bytes = read.clone().without("munus-principal").bytes();
        let line_end = bytes.windows(2).position(|two| two == b"\r\n").unwrap() + 2;
        let mut with = bytes[..line_end].to_vec();
        with.extend_from_slice(b"munus-principal: an\xffa\r\n");
        with.extend_from_slice(&bytes[line_end..]);
        with
    };

    let mut answers: Vec<_> = [
        read.clone().without("munus-principal"),
        read.clone().also("munus-principal", "bo"),
        read.clone().with("munus-principal", ""),
    ]
    .iter()
    .map(Call::send)
    .collect();
    answers.push(sent(served.address, &not_utf8));

    for answer in &answers {
        let problem = answer.problem();
        assert_eq!(answer.status, 400, "{answer:?}");
        assert_eq!(problem.refusal().reason(), &Open::Known(Reason::Malformed));
        let said = problem.refusal().details()["said"].as_str().unwrap();
        assert!(said.contains("munus-principal"), "{said}");
    }
    assert_eq!(served.machine.asked(), []);
}
