// SPDX-License-Identifier: Apache-2.0
//! A host written as an address in a spelling the system's resolver reads as one: refused before
//! any call as the call refuses it, in the same words, the host read alike for both, and never
//! handed to the resolver; but IPv6 with a zone, judged as written before a call, and at it handed
//! to the resolver, which alone reads the zone into a scope.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr, SocketAddrV6};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_egress::{Caps, Egress, Policy, Trust, Unanswered};

use crate::scripted::{Counting, Scripted, run};
use crate::tls::authority;

/// Each spelling of an address is refused before a call as the call refuses it, in the same words.
///
/// Scenario: an egress secured, whose policy names `0.0.0.0/0` and `::/0`, with a resolver that
/// knows no host and a connector that opens nothing; asked before a call, then called, at
/// `http://1572395790/bell`, `http://0x5db8d70e/bell`, `http://93.184.215.014/bell` and
/// `http://93.11589390/bell`.
///
/// Expected behavior:
/// - each is refused `Unencrypted` before the call and at it, naming the address it writes:
///   93.184.219.14, 93.184.215.14, 93.184.215.12 (the octal `014`) and 93.176.215.14;
/// - neither the resolver nor the connector was asked anything.
#[test]
fn each_spelling_of_an_address_is_refused_before_a_call_as_at_it() {
    let policy = Policy::read(&["0.0.0.0/0", "::/0"]).unwrap();
    let connector = Arc::new(Counting::default());
    let egress = (Egress::resolving(policy, Caps::STANDARD, Scripted::default()))
        .secured(&Trust::Bundle(authority().pem().into_bytes()))
        .unwrap()
        .connecting(connector.clone());
    let urls = [
        "http://1572395790/bell",
        "http://0x5db8d70e/bell",
        "http://93.184.215.014/bell",
        "http://93.11589390/bell",
    ];

    let before = urls.map(|url| egress.refuses(url));
    let at = run(async {
        let mut at = Vec::new();
        for url in urls {
            at.push(egress.get(url, &[], Duration::from_secs(3)).await.err());
        }
        at
    });

    let unencrypted = |text: &str| Some(Unanswered::Unencrypted(text.parse::<IpAddr>().unwrap()));
    let refused = [
        unencrypted("93.184.219.14"),
        unencrypted("93.184.215.14"),
        unencrypted("93.184.215.12"),
        unencrypted("93.176.215.14"),
    ];
    assert_eq!(before, refused);
    assert_eq!(at, refused);
    assert_eq!(connector.asked(), []);
    assert_eq!(egress.resolver().calls.load(Ordering::SeqCst), 0);
}

/// IPv6 with a zone is judged before a call as the address written, and at the call is handed to
/// the resolver, whose answer, scope and all, is judged and is the address the connection is asked
/// for: the two moments agree, and a door on a link-local address keeps its interface.
///
/// Scenario: a resolver that answers `fe80::1%25en0` with `fe80::1` on port 80 in scope 7, and a
/// connector that opens nothing; an egress secured whose policy names `fe80::/10`, and one whose
/// policy names `0.0.0.0/0` alone; each asked before a call, then called, at
/// `http://[fe80::1%25en0]/bell`.
///
/// Expected behavior:
/// - the first refuses nothing before the call, and at it the connector is asked `fe80::1` on
///   port 80 in scope 7 alone, which it does not reach;
/// - the second refuses `fe80::1` before the call and at it, `Forbidden`, and asks no connection;
/// - each resolver was asked once.
#[test]
fn a_zoned_address_is_judged_as_written_and_connected_in_the_scope_the_resolver_reads() {
    let url = "http://[fe80::1%25en0]/bell";
    let scoped = SocketAddr::V6(SocketAddrV6::new("fe80::1".parse().unwrap(), 80, 0, 7));
    let egress = |ranges: &[&str]| {
        let resolver = Scripted {
            answers: BTreeMap::from([("fe80::1%25en0".to_owned(), vec![vec![scoped]])]),
            ..Scripted::default()
        };
        let connector = Arc::new(Counting::default());
        let egress = (Egress::resolving(Policy::read(ranges).unwrap(), Caps::STANDARD, resolver))
            .secured(&Trust::Bundle(authority().pem().into_bytes()))
            .unwrap()
            .connecting(connector.clone());
        (egress, connector)
    };
    let (named, named_asked) = egress(&["fe80::/10"]);
    let (unnamed, unnamed_asked) = egress(&["0.0.0.0/0"]);

    let before = [named.refuses(url), unnamed.refuses(url)];
    let at = run(async {
        let within = Duration::from_secs(3);
        [
            named.get(url, &[], within).await.err(),
            unnamed.get(url, &[], within).await.err(),
        ]
    });

    let forbidden = Some(Unanswered::Forbidden("fe80::1".parse().unwrap()));
    assert_eq!(before, [None, forbidden.clone()]);
    assert_eq!(at, [Some(Unanswered::Unreached), forbidden]);
    assert_eq!(
        (named_asked.asked(), unnamed_asked.asked()),
        (vec![scoped], vec![])
    );
    let resolved = [&named, &unnamed].map(|egress| egress.resolver().calls.load(Ordering::SeqCst));
    assert_eq!(resolved, [1, 1]);
}
