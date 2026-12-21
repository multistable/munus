// SPDX-License-Identifier: Apache-2.0
//! A secured egress: `https` called once a caller secured it, the server's certificate checked
//! against its trust, and refused unsecured; and `http` called only to a range its policy names,
//! a public address over `https` alone. A `GET` among them.

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_egress::{Answer, Caps, Egress, Policy, Trust, Unanswered, Untrustworthy};

use crate::scripted::{Answering, Counting, Scripted, Server, run};
use crate::tls::{Tls, authority};

/// The time each call is given.
const WITHIN: Duration = Duration::from_secs(3);

/// An egress that the policy lets reach `127.0.0.1`, secured by `trust` where one is given.
fn egress(trust: Option<&Trust>) -> Egress {
    let plain = Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), Caps::STANDARD);
    match trust {
        Some(trust) => plain.secured(trust).unwrap(),
        None => plain,
    }
}

/// An egress secured is answered over `https` by a server its trust holds, and refused by one it
/// does not; an egress not secured refuses `https` before it connects; and a trust that holds no
/// certificate is refused when it is made.
///
/// Scenario: a server over TLS on 127.0.0.1, its certificate signed by an authority of its own; it
/// is got by an egress secured with that authority, by one secured with another authority, and by
/// one not secured, which also posts to it; then an egress is secured with a bundle that holds no
/// certificate.
///
/// Expected behavior:
/// - the first is answered 200, `secured`;
/// - the second fails `Untrusted`;
/// - the third fails `Scheme("https")` for both, before it connects: the server read one call,
///   the first's;
/// - the last is refused, the bundle holding no certificate.
#[test]
fn https_is_called_once_secured_and_its_certificate_checked_against_the_trust() {
    let server = Tls::start();
    let ours = Trust::Bundle(server.authority.clone());
    let theirs = Trust::Bundle(authority().pem().into_bytes());

    let (trusted, untrusted, unsecured, posted) = run(async {
        (
            egress(Some(&ours)).get(&server.url(), &[], WITHIN).await,
            egress(Some(&theirs)).get(&server.url(), &[], WITHIN).await,
            egress(None).get(&server.url(), &[], WITHIN).await,
            egress(None)
                .post(&server.url(), &[], String::new(), WITHIN)
                .await,
        )
    });
    let empty = Egress::new(Policy::default(), Caps::STANDARD).secured(&Trust::Bundle(Vec::new()));

    let answer = Answer {
        status: 200,
        body: b"secured".to_vec(),
    };
    assert_eq!(trusted, Ok(answer));
    assert_eq!(untrusted, Err(Unanswered::Untrusted));
    let scheme = Err(Unanswered::Scheme("https".to_owned()));
    assert_eq!((unsecured, posted), (scheme.clone(), scheme));
    assert_eq!(server.shaken.load(Ordering::SeqCst), 1);
    let Err(Untrustworthy(said)) = empty else {
        panic!("an empty bundle was taken as a trust");
    };
    assert_eq!(said, "the bundle holds no certificate");
}

/// A server that takes the connection and never shakes hands ends the call at the cap on the time
/// to connect, however long the call is given.
///
/// Scenario: a listener on 127.0.0.1 that never reads, got over `https` by a secured egress whose
/// time to connect is a fifth of a second, the call given an hour.
///
/// Expected behavior:
/// - timed out, within the three seconds the test waits.
#[test]
fn a_handshake_never_made_ends_at_the_cap_on_connecting() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/", listener.local_addr().unwrap());
    let caps = Caps {
        connect: Duration::from_millis(200),
        ..Caps::STANDARD
    };
    let egress = (Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), caps))
        .secured(&Trust::Bundle(authority().pem().into_bytes()))
        .unwrap();

    let answered = run(async {
        let call = egress.get(&url, &[], Duration::from_secs(3_600));
        tokio::time::timeout(WITHIN, call).await
    });

    assert_eq!(answered, Ok(Err(Unanswered::TimedOut)));
}

/// A secured egress calls `http` only to an address in a range its policy names, and a public
/// address over `https` alone; a `GET` carries its line and no body.
///
/// Scenario: a server in `http` on 127.0.0.1 that answers 200 `ok`; an egress secured, which the
/// policy lets reach 127.0.0.1, gets it; one secured, whose scripted resolver gives
/// `agent.example` a public address, gets `http://agent.example/`.
///
/// Expected behavior:
/// - the first is answered 200, `ok`, and the server read `GET /card HTTP/1.1` with no body;
/// - the second fails `Unencrypted`, naming the public address, and no connection was asked.
#[test]
fn a_secured_egress_calls_http_only_to_a_range_its_policy_names() {
    let server = Server::answering(Answering::Whole(200, Vec::new(), b"ok".to_vec()));
    let trust = Trust::Bundle(authority().pem().into_bytes());
    let public: SocketAddr = "93.184.215.14:80".parse().unwrap();
    let resolver = Scripted {
        answers: BTreeMap::from([("agent.example".to_owned(), vec![vec![public]])]),
        ..Scripted::default()
    };
    let connector = Arc::new(Counting::default());
    let named = Egress::resolving(
        Policy::read(&["127.0.0.1"]).unwrap(),
        Caps::STANDARD,
        resolver,
    )
    .secured(&trust)
    .unwrap()
    .connecting(connector.clone());

    let (local, outside) = run(async {
        (
            egress(Some(&trust))
                .get(&server.url("/card"), &[], WITHIN)
                .await,
            named.get("http://agent.example/", &[], WITHIN).await,
        )
    });

    let answer = Answer {
        status: 200,
        body: b"ok".to_vec(),
    };
    assert_eq!(local, Ok(answer));
    let asked = server.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].line, "GET /card HTTP/1.1");
    assert_eq!(asked[0].body, Vec::<u8>::new());
    assert_eq!(outside, Err(Unanswered::Unencrypted(public.ip())));
    assert_eq!(connector.asked(), []);
}

/// A range that holds public addresses lets a secured egress call none of them over `http`: a
/// public address is called over `https` alone, whatever its policy names.
///
/// Scenario: an egress secured, whose policy names `93.184.0.0/16`, `0.0.0.0/0` and `::/0`, and
/// whose scripted resolver gives `agent.example` a public address, and `both.example` that public
/// address then 127.0.0.1, gets `http://93.184.215.14/card`, `http://agent.example/card` and
/// `http://both.example/card`.
///
/// Expected behavior:
/// - each fails `Unencrypted`, naming the public address, as for one no range names;
/// - the name whose first address is public is refused whole, its second, which the policy names,
///   never tried: no connection was asked.
#[test]
fn a_range_naming_public_addresses_lets_no_http_reach_them() {
    let public: SocketAddr = "93.184.215.14:80".parse().unwrap();
    let resolver = Scripted {
        answers: BTreeMap::from([
            ("agent.example".to_owned(), vec![vec![public]]),
            (
                "both.example".to_owned(),
                vec![vec![public, "127.0.0.1:80".parse().unwrap()]],
            ),
        ]),
        ..Scripted::default()
    };
    let policy = Policy::read(&["93.184.0.0/16", "0.0.0.0/0", "::/0"]).unwrap();
    let connector = Arc::new(Counting::default());
    let wide = (Egress::resolving(policy, Caps::STANDARD, resolver))
        .secured(&Trust::Bundle(authority().pem().into_bytes()))
        .unwrap()
        .connecting(connector.clone());

    let answered = run(async {
        [
            wide.get("http://93.184.215.14/card", &[], WITHIN).await,
            wide.get("http://agent.example/card", &[], WITHIN).await,
            wide.get("http://both.example/card", &[], WITHIN).await,
        ]
    });

    let unencrypted = Err(Unanswered::Unencrypted(public.ip()));
    assert_eq!(answered, [(); 3].map(|()| unencrypted.clone()));
    assert_eq!(connector.asked(), []);
}

/// A secured egress refuses, before any resolution, an `http` URL whose host is written as a
/// public address, since no call can ever be made there; a name is left to the call.
///
/// Scenario: an egress secured, whose policy names `127.0.0.1` and `0.0.0.0/0`, asked of
/// `http://93.184.215.14/bell`, `http://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]/bell`,
/// `http://[::ffff:93.184.215.14]/bell`, `http://127.0.0.1/bell`, `http://door.example/bell` and
/// `https://93.184.215.14/bell`.
///
/// Expected behavior:
/// - the three public addresses in `http` are refused `Unencrypted`, each naming its address;
/// - the named address, the name and the public address in `https` are refused nothing.
#[test]
fn a_secured_egress_refuses_http_written_at_a_public_address() {
    let egress = (Egress::new(
        Policy::read(&["127.0.0.1", "0.0.0.0/0"]).unwrap(),
        Caps::STANDARD,
    ))
    .secured(&Trust::Bundle(authority().pem().into_bytes()))
    .unwrap();
    let urls = [
        "http://93.184.215.14/bell",
        "http://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]/bell",
        "http://[::ffff:93.184.215.14]/bell",
        "http://127.0.0.1/bell",
        "http://door.example/bell",
        "https://93.184.215.14/bell",
    ];

    let refused = urls.map(|url| egress.refuses(url));

    let unencrypted = |address: &str| Some(Unanswered::Unencrypted(address.parse().unwrap()));
    assert_eq!(
        refused,
        [
            unencrypted("93.184.215.14"),
            unencrypted("2606:2800:21f:cb07:6820:80da:af6b:8b2c"),
            unencrypted("::ffff:93.184.215.14"),
            None,
            None,
            None,
        ]
    );
}
