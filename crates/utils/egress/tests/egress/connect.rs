// SPDX-License-Identifier: Apache-2.0
//! The connection a call asks for: to the very address the policy judged, once, its host resolved
//! once; the handshake of `https` made over it; and none asked for a call refused before it.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_egress::{Answer, Caps, Egress, Policy, Trust, Unanswered};

use crate::scripted::{Counting, Scripted, run};
use crate::tls::{Tls, authority};

/// The time each call is given.
const WITHIN: Duration = Duration::from_secs(3);

/// A call over `https` asks the connector for the one address its host resolved to, once, and
/// shakes hands over the connection the connector opened: no path opens one of its own.
///
/// Scenario: a server over TLS on 127.0.0.1 whose certificate is for `agent.example`; a resolver
/// that gives `agent.example` a public address, 93.184.215.14; a connector that opens, in place of
/// each address it is asked, a connection to that server; an egress secured with the server's
/// authority, under the empty policy, gets `https://agent.example/card`.
///
/// Expected behavior:
/// - it is answered 200, `secured`;
/// - the connector was asked 93.184.215.14:443 alone, once; the resolver was asked once; the
///   server finished one handshake.
#[test]
fn a_call_connects_to_the_address_judged_and_shakes_hands_over_that_connection() {
    let server = Tls::named("agent.example");
    let public: SocketAddr = "93.184.215.14:443".parse().unwrap();
    let resolver = Scripted {
        answers: BTreeMap::from([("agent.example".to_owned(), vec![vec![public]])]),
        ..Scripted::default()
    };
    let connector = Counting::to(server.at);
    let egress = (Egress::resolving(Policy::default(), Caps::STANDARD, resolver))
        .secured(&Trust::Bundle(server.authority.clone()))
        .unwrap()
        .connecting(connector.clone());

    let answered = run(egress.get("https://agent.example/card", &[], WITHIN));

    let answer = Answer {
        status: 200,
        body: b"secured".to_vec(),
    };
    assert_eq!(answered, Ok(answer));
    assert_eq!(connector.asked(), [public]);
    assert_eq!(egress.resolver().calls.load(Ordering::SeqCst), 1);
    assert_eq!(server.shaken.load(Ordering::SeqCst), 1);
}

/// A call refused for its address asks for no connection, whatever it is refused for.
///
/// Scenario: an egress secured, whose policy names `127.0.0.1`, `0.0.0.0/0` and `::/0`, and whose
/// resolver gives `agent.example` a public address, with a connector that opens nothing; it gets
/// `http://93.184.215.14/card`, `http://agent.example/card`, `http://169.254.169.254/` and
/// `http://[64:ff9b::a00:1]/card`, NAT64's form of 10.0.0.1.
///
/// Expected behavior:
/// - the first two fail `Unencrypted`, naming the public address; the metadata address fails
///   `Forbidden`; NAT64's form fails `Unencrypted`, being no private address;
/// - the connector was asked nothing.
#[test]
fn a_call_refused_for_its_address_asks_for_no_connection() {
    let resolver = Scripted {
        answers: BTreeMap::from([(
            "agent.example".to_owned(),
            vec![vec!["93.184.215.14:80".parse().unwrap()]],
        )]),
        ..Scripted::default()
    };
    let policy = Policy::read(&["127.0.0.1", "0.0.0.0/0", "::/0"]).unwrap();
    let connector = Arc::new(Counting::default());
    let egress = (Egress::resolving(policy, Caps::STANDARD, resolver))
        .secured(&Trust::Bundle(authority().pem().into_bytes()))
        .unwrap()
        .connecting(connector.clone());
    let urls = [
        "http://93.184.215.14/card",
        "http://agent.example/card",
        "http://169.254.169.254/",
        "http://[64:ff9b::a00:1]/card",
    ];

    let answered = run(async {
        let mut answered = Vec::new();
        for url in urls {
            answered.push(egress.get(url, &[], WITHIN).await);
        }
        answered
    });

    let address = |text: &str| text.parse().unwrap();
    assert_eq!(
        answered,
        [
            Err(Unanswered::Unencrypted(address("93.184.215.14"))),
            Err(Unanswered::Unencrypted(address("93.184.215.14"))),
            Err(Unanswered::Forbidden(address("169.254.169.254"))),
            Err(Unanswered::Unencrypted(address("64:ff9b::a00:1"))),
        ]
    );
    assert_eq!(connector.asked(), []);
}
