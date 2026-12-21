// SPDX-License-Identifier: Apache-2.0
//! A host written as an address in a spelling the system's resolver reads as one: refused before
//! any call as the call refuses it, in the same words, the host read alike for both, and never
//! handed to the resolver.

use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_egress::{Caps, Egress, Policy, Trust, Unanswered};

use crate::scripted::{Counting, Scripted, run};
use crate::tls::authority;

/// Each spelling of an address is refused before a call as the call refuses it, and a zoned IPv6
/// address is judged as its address.
///
/// Scenario: an egress secured, whose policy names `0.0.0.0/0` and `::/0`, with a resolver that
/// knows no host and a connector that opens nothing; asked before a call, then called, at
/// `http://1572395790/bell`, `http://0x5db8d70e/bell`, `http://93.184.215.014/bell`,
/// `http://93.11589390/bell` and `http://[fe80::1%25en0]/bell`.
///
/// Expected behavior:
/// - the four IPv4 spellings are refused `Unencrypted` before the call and at it, each naming
///   the address it writes: 93.184.219.14, 93.184.215.14, 93.184.215.12 (the octal `014`) and
///   93.176.215.14;
/// - the zoned address is refused nothing before the call, as `fe80::1` is not; at the call it is
///   not reached, the connector having been asked `[fe80::1]:80` alone;
/// - the resolver was asked nothing.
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
        "http://[fe80::1%25en0]/bell",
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
    let public = [
        unencrypted("93.184.219.14"),
        unencrypted("93.184.215.14"),
        unencrypted("93.184.215.12"),
        unencrypted("93.176.215.14"),
    ];
    assert_eq!(before[..4], public);
    assert_eq!(at[..4], public);
    assert_eq!((&before[4], &at[4]), (&None, &Some(Unanswered::Unreached)));
    assert_eq!(connector.asked(), ["[fe80::1]:80".parse().unwrap()]);
    assert_eq!(egress.resolver().calls.load(Ordering::SeqCst), 0);
}
