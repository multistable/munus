// SPDX-License-Identifier: Apache-2.0
//! A door over `https`, rung against the adapter's trust, its certificate checked for the door's
//! host; one whose server is not trusted never rung, under a test's authority or the platform's
//! roots; and a door in `http` at a public address neither admitted nor rung, a wake's call as a
//! bell.

use std::io::Write as _;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use door::{Door as _, Rang, Unrung};
use munus_door_http::{Caps, DoorHttp, Policy, Trust, digest};

use crate::door::{Authority, Counting, Scripted};

/// A bell's bytes, as the wire spells one.
const BELL: &str =
    r#"{"hand":"h1","task":"t1","address":"review/c7","attempt":"1","counts_until":"1800000030"}"#;

/// A wake's call's bytes, as the wire spells one.
const CALL: &str =
    r#"{"wake":"t1","address":"review/c7","attempt":"1","counts_until":"1800000030"}"#;

/// What the adapter says of a door whose server it does not trust.
const UNTRUSTED: &str = "the door's server is not trusted: its certificate is not one this \
                         server's platform trusts for its host, or it speaks no TLS";

/// Returns what `door` says to `body` rung at `url`, given a second.
fn rung(door: &DoorHttp, url: &str, body: &str) -> Rang {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(door.ring(url, body, Duration::from_secs(1)))
}

/// Returns the adapter that trusts `authority` alone, under a policy naming `ranges`.
fn adapter(authority: &Authority, ranges: &[&str]) -> DoorHttp {
    let policy = Policy::read(ranges).unwrap();
    DoorHttp::new(policy, Caps::STANDARD, None, &authority.trust()).unwrap()
}

/// Returns the URL in `https` of a server on this machine that answers each connection in plain
/// `http`, before it reads anything.
fn plain() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/bell", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            let _sent = stream.write_all(answer);
        }
    });
    url
}

/// A door over `https` whose certificate the adapter's trust holds for its host answers a bell and
/// a wake's call alike.
///
/// Scenario: a door over TLS on 127.0.0.1, its certificate for `127.0.0.1` signed by an authority
/// the adapter trusts, which a policy naming `127.0.0.1` allows, answering `taken`; rung with a
/// bell, then with a wake's call.
///
/// Expected behavior:
/// - each is answered `taken`;
/// - the door read a `POST` of each body, with its `content-digest`.
#[test]
fn a_door_over_https_that_the_trust_holds_answers_a_bell_and_a_call() {
    let authority = Authority::new();
    let door = Scripted::secured(authority.served("127.0.0.1"), r#"{"reply":"taken"}"#);
    let adapter = adapter(&authority, &["127.0.0.1"]);

    let rangs = [BELL, CALL].map(|body| rung(&adapter, &door.url, body));

    let taken = Rang::Answered(br#"{"reply":"taken"}"#.to_vec());
    assert_eq!(rangs, [taken.clone(), taken]);
    let read: Vec<(String, String, bool)> = (door.bells().into_iter())
        .map(|bell| {
            let digested = bell.headers["content-digest"] == digest(&bell.body);
            (bell.line, bell.body, digested)
        })
        .collect();
    let posted = |body: &str| ("POST /bell HTTP/1.1".to_owned(), body.to_owned(), true);
    assert_eq!(read, [posted(BELL), posted(CALL)]);
}

/// A door whose server the adapter does not trust is never rung: a certificate another authority
/// signed, one the trusted authority signed for another host, and a server that speaks no TLS.
///
/// Scenario: doors over TLS on 127.0.0.1 answering `taken`: one whose certificate another
/// authority signed, and one whose certificate the trusted authority signed for `door.example`;
/// and a server at `https` that answers in plain `http`; each rung with a bell, the first two with
/// a wake's call too.
///
/// Expected behavior:
/// - each is refused, in words that say the door's server is not trusted;
/// - neither door read a bell or a call.
#[test]
fn a_door_whose_server_is_not_trusted_is_never_rung() {
    let (authority, other) = (Authority::new(), Authority::new());
    let foreign = Scripted::secured(other.served("127.0.0.1"), r#"{"reply":"taken"}"#);
    let elsewhere = Scripted::secured(authority.served("door.example"), r#"{"reply":"taken"}"#);
    let adapter = adapter(&authority, &["127.0.0.1"]);

    let rangs = [
        rung(&adapter, &foreign.url, BELL),
        rung(&adapter, &foreign.url, CALL),
        rung(&adapter, &elsewhere.url, BELL),
        rung(&adapter, &elsewhere.url, CALL),
        rung(&adapter, &plain(), BELL),
    ];

    let refused = Rang::Unanswered(Unrung::Refused(UNTRUSTED.to_owned()));
    assert_eq!(rangs, [(); 5].map(|()| refused.clone()));
    assert_eq!((foreign.bells().len(), elsewhere.bells().len()), (0, 0));
}

/// An adapter that trusts the platform's roots never rings a door whose certificate an authority
/// of a test's own signed, though it holds the door's host.
///
/// Scenario: a door over TLS on 127.0.0.1 answering `taken`, its certificate for `127.0.0.1`
/// signed by an authority no platform trusts; an adapter trusting the platform's roots, under a
/// policy naming `127.0.0.1`; rung with a bell.
///
/// Expected behavior:
/// - the bell is refused, in words that say the door's server is not trusted;
/// - the door read no bell.
#[test]
fn an_adapter_trusting_the_platform_never_rings_a_door_a_test_authority_signed() {
    let door = Scripted::secured(Authority::new().served("127.0.0.1"), r#"{"reply":"taken"}"#);
    let policy = Policy::read(&["127.0.0.1"]).unwrap();
    let adapter = DoorHttp::new(policy, Caps::STANDARD, None, &Trust::Platform).unwrap();

    let rang = rung(&adapter, &door.url, BELL);

    assert_eq!(
        rang,
        Rang::Unanswered(Unrung::Refused(UNTRUSTED.to_owned()))
    );
    assert_eq!(door.bells().len(), 0);
}

/// A door in `http` at an address of no private network is never admitted nor rung, whatever
/// range the policy names, since a bell is rung there in `https` alone; at a private address the
/// policy names it is.
///
/// Scenario: an adapter whose policy names `127.0.0.1`, `0.0.0.0/0` and `::/0`, with a connector
/// that opens nothing, asked to admit `http` at a public IPv4 and IPv6 address, the IPv4 one mapped
/// into IPv6 and written `0x5db8d70e`, and NAT64's, 6to4's and Teredo's forms of a public IPv4
/// address; then `https://93.184.215.14/bell`, `http://door.example/bell` and
/// `http://127.0.0.1:9/bell`; then each refused rung with a bell, and the first with a wake's call.
///
/// Expected behavior:
/// - the seven in `http` are refused, in words naming each address and `https`;
/// - the public address in `https`, the name and the named address are admitted;
/// - each bell and the call are refused in the same words, and no connection was asked.
#[test]
fn a_door_in_http_at_a_public_address_is_neither_admitted_nor_rung() {
    let connector = Arc::new(Counting::default());
    let adapter = adapter(&Authority::new(), &["127.0.0.1", "0.0.0.0/0", "::/0"])
        .connecting(connector.clone());
    let refused = [
        ("http://93.184.215.14/bell", "93.184.215.14"),
        (
            "http://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]/bell",
            "2606:2800:21f:cb07:6820:80da:af6b:8b2c",
        ),
        ("http://[::ffff:93.184.215.14]/bell", "::ffff:93.184.215.14"),
        ("http://0x5db8d70e/bell", "93.184.215.14"),
        ("http://[64:ff9b::5db8:d70e]/bell", "64:ff9b::5db8:d70e"),
        ("http://[2002:5db8:d70e::1]/bell", "2002:5db8:d70e::1"),
        (
            "http://[2001:0:4136:e378:8000:63bf:3fff:fdd2]/bell",
            "2001:0:4136:e378:8000:63bf:3fff:fdd2",
        ),
    ];
    let admitted = [
        "https://93.184.215.14/bell",
        "http://door.example/bell",
        "http://127.0.0.1:9/bell",
    ];

    let refusals = refused.map(|(url, _)| adapter.admits(url));
    let admissions = admitted.map(|url| adapter.admits(url));

    let unencrypted = |address: &str| {
        format!(
            "the door's address {address} is not of this machine or a private network, and a \
             bell is rung there in `https` alone"
        )
    };
    // Held before the bell, so that a door admitted in error is never rung off this machine.
    assert_eq!(
        refusals,
        refused.map(|(_, address)| Err(unencrypted(address)))
    );
    assert_eq!(admissions, [Ok(()), Ok(()), Ok(())]);

    let bells = refused.map(|(url, _)| rung(&adapter, url, BELL));
    let called = rung(&adapter, refused[0].0, CALL);

    let said = |address: &str| Rang::Unanswered(Unrung::Refused(unencrypted(address)));
    assert_eq!(bells, refused.map(|(_, address)| said(address)));
    assert_eq!(called, said("93.184.215.14"));
    assert_eq!(connector.asked(), []);
}
