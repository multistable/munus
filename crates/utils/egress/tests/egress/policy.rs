// SPDX-License-Identifier: Apache-2.0
//! Which addresses a policy allows: every public one, those it names, and never a metadata
//! service.

use std::net::IpAddr;

use munus_egress::{Policy, Unread};

/// A policy refuses each address that is not public unless it names it, and the metadata
/// services whatever it names.
///
/// Scenario: the empty policy, and one that names `127.0.0.1`, `10.0.0.0/8` and
/// `169.254.0.0/16`, each asked of public and special addresses, an IPv4 address written in
/// IPv6, and the metadata services; and a policy naming a text that is no range.
///
/// Expected behavior:
/// - the empty policy allows the public addresses alone;
/// - the other allows what it names too, the IPv4 address written in IPv6 as the address it is,
///   and never a metadata service;
/// - the text that is no range is named.
#[test]
fn a_policy_allows_the_public_addresses_and_what_it_names_never_a_metadata_service() {
    let addresses = [
        "93.184.215.14",
        "2606:2800:21f:cb07:6820:80da:af6b:8b2c",
        "127.0.0.1",
        "::1",
        "10.1.2.3",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.1.1",
        "100.64.0.1",
        "::ffff:127.0.0.1",
        "fd12::1",
        "169.254.169.254",
        "fd00:ec2::254",
        "169.254.170.23",
    ]
    .map(|text| text.parse::<IpAddr>().unwrap());
    let empty = Policy::default();
    let named = Policy::read(&["127.0.0.1", "10.0.0.0/8", "169.254.0.0/16"]).unwrap();

    let by_empty = addresses.map(|address| empty.allows(address));
    let by_named = addresses.map(|address| named.allows(address));

    assert_eq!(
        by_empty,
        [
            true, true, false, false, false, false, false, false, false, false, false, false,
            false, false
        ]
    );
    assert_eq!(
        by_named,
        [
            true, true, true, false, true, false, false, true, false, true, false, false, false,
            false
        ]
    );
    assert_eq!(
        Policy::read(&["10.0.0.0/8", "ten"]),
        Err(Unread("ten".to_owned()))
    );
}
