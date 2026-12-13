// SPDX-License-Identifier: Apache-2.0
//! What a call carries and is answered: its status and body, a redirect among them, and the
//! connection made to the address the resolver gave once.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_egress::{Answer, Caps, Egress, Policy};

use crate::scripted::{Answering, Scripted, Server, run};

/// A second, enough for a call to a server on this machine.
const SECOND: Duration = Duration::from_secs(1);

/// Returns the policy that allows this machine's loopback address.
fn loopback() -> Policy {
    Policy::read(&["127.0.0.1"]).unwrap()
}

/// A call is answered with its status and its body, and carries its headers, its body and the
/// URL's host and path.
///
/// Scenario: a server that answers `200` with `{"reply":"taken"}`; a call to its `/door?x=1`
/// with the header `x-hand: h1` and a body.
///
/// Expected behavior:
/// - the answer is `200` with that body;
/// - the server read a `POST` of `/door?x=1`, `Host` its own address, the header and the body.
#[test]
fn a_call_is_answered_with_its_status_and_body_and_carries_what_it_was_given() {
    let server = Server::answering(Answering::Whole(
        200,
        Vec::new(),
        br#"{"reply":"taken"}"#.to_vec(),
    ));
    let egress = Egress::new(loopback(), Caps::STANDARD);

    let answer = run(egress.post(
        &server.url("/door?x=1"),
        &[("x-hand", "h1")],
        "{}".to_owned(),
        SECOND,
    ));
    let asked = server.asked();

    assert_eq!(
        answer,
        Ok(Answer {
            status: 200,
            body: br#"{"reply":"taken"}"#.to_vec()
        })
    );
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].line, "POST /door?x=1 HTTP/1.1");
    assert_eq!(asked[0].headers["host"], server.at.to_string());
    assert_eq!(asked[0].headers["x-hand"], "h1");
    assert_eq!(asked[0].body, b"{}");
}

/// A redirect is the call's answer, and its `Location` is never followed.
///
/// Scenario: a server that answers each of `301`, `302`, `307` and `308` with a `Location` at a
/// second server, which answers `200`.
///
/// Expected behavior:
/// - each call is answered with its redirect's status;
/// - the second server is never called.
#[test]
fn a_redirect_is_the_call_s_answer_and_is_never_followed() {
    let target = Server::answering(Answering::Whole(200, Vec::new(), b"followed".to_vec()));
    let egress = Egress::new(loopback(), Caps::STANDARD);

    let statuses = [301, 302, 307, 308].map(|status| {
        let redirect = Server::answering(Answering::Whole(
            status,
            vec![("location".to_owned(), target.url("/door"))],
            Vec::new(),
        ));
        run(egress.post(&redirect.url("/door"), &[], "{}".to_owned(), SECOND))
            .map(|answer| answer.status)
    });

    assert_eq!(statuses, [Ok(301), Ok(302), Ok(307), Ok(308)]);
    assert_eq!(target.connections(), 0);
}

/// The connection is made to the address the resolver gave, once: never to the host resolved
/// again.
///
/// Scenario: a resolver that answers `door.invalid`, a name no resolver of the system answers,
/// with a server's address on this machine at its first call, and with `10.0.0.1` at every call
/// after, as a rebinding name would; two calls to `http://door.invalid:<port>/door` under the
/// policy that allows the loopback address.
///
/// Expected behavior:
/// - each call is answered by the server;
/// - the resolver is called once for each call, and the second call, which it answered with
///   `10.0.0.1`, is refused.
#[test]
fn the_connection_is_made_to_the_address_checked_and_the_host_is_resolved_once() {
    let server = Server::answering(Answering::Whole(200, Vec::new(), b"ok".to_vec()));
    let elsewhere = std::net::SocketAddr::from(([10, 0, 0, 1], server.at.port()));
    let resolver = Scripted {
        answers: BTreeMap::from([(
            "door.invalid".to_owned(),
            vec![vec![server.at], vec![elsewhere]],
        )]),
        ..Scripted::default()
    };
    let egress = Egress::resolving(loopback(), Caps::STANDARD, resolver);
    let url = format!("http://door.invalid:{}/door", server.at.port());

    let first = run(egress.post(&url, &[], "{}".to_owned(), SECOND)).map(|answer| answer.status);
    let second = run(egress.post(&url, &[], "{}".to_owned(), SECOND)).map(|answer| answer.status);

    assert_eq!(first, Ok(200));
    assert_eq!(
        second,
        Err(munus_egress::Unanswered::Forbidden([10, 0, 0, 1].into()))
    );
    assert_eq!(
        server.asked()[0].headers["host"],
        format!("door.invalid:{}", server.at.port())
    );
    assert_eq!(egress_calls(&egress), 2);
}

/// Returns how many times the scripted resolver of `egress` was called.
fn egress_calls(egress: &Egress<Scripted>) -> usize {
    egress.resolver().calls.load(Ordering::SeqCst)
}
