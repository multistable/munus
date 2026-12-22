// SPDX-License-Identifier: Apache-2.0
//! Which addresses a policy allows: every public one, those it names, and never a metadata
//! service; and which it names for `http`: the private ones alone.

use std::net::IpAddr;

use munus_egress::{Policy, Unread};

/// A policy refuses each address that is not public unless it names it, and the metadata
/// services whatever it names.
///
/// Scenario: the empty policy, and one that names `127.0.0.1`, `10.0.0.0/8`, `169.254.0.0/16`
/// and `fd20:ce::/32`, each asked of public and special addresses, an IPv4 address written in
/// IPv6, and the metadata services, Google Cloud's over IPv6 beside an address next to it; and a
/// policy naming a text that is no range.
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
        "fd20:ce::254",
        "fd20:ce::253",
    ]
    .map(|text| text.parse::<IpAddr>().unwrap());
    let empty = Policy::default();
    let named =
        Policy::read(&["127.0.0.1", "10.0.0.0/8", "169.254.0.0/16", "fd20:ce::/32"]).unwrap();

    let by_empty = addresses.map(|address| empty.allows(address));
    let by_named = addresses.map(|address| named.allows(address));

    assert_eq!(
        by_empty,
        [
            true, true, false, false, false, false, false, false, false, false, false, false,
            false, false, false, false
        ]
    );
    assert_eq!(
        by_named,
        [
            true, true, true, false, true, false, false, true, false, true, false, false, false,
            false, false, true
        ]
    );
    assert_eq!(
        Policy::read(&["10.0.0.0/8", "ten"]),
        Err(Unread("ten".to_owned()))
    );
}

/// An IPv4 address written inside IPv6, in every form, is read as the address it is, and a
/// metadata service's in NAT64's or 6to4's form is never reached, whatever the policy names.
///
/// Scenario: the metadata service, a private address and a public one, each written compatible
/// (`::a.b.c.d`) and translated (`::ffff:0:a.b.c.d`); the metadata service in NAT64's form
/// (`64:ff9b::169.254.169.254`) and 6to4's (`2002:a9fe:a9fe::`); and a private address in NAT64's
/// form; each asked of the empty policy and of one that names `10.0.0.0/8`, `169.254.0.0/16`,
/// `64:ff9b::/96` and `2002::/16`.
///
/// Expected behavior:
/// - the metadata service is refused in every form, by both;
/// - the private address is refused by the empty policy and allowed by the other, in each form;
/// - the public address is allowed by both.
#[test]
fn an_ipv4_address_inside_ipv6_is_read_as_itself_in_every_form() {
    let addresses = [
        "::169.254.169.254",
        "::ffff:0:169.254.169.254",
        "64:ff9b::169.254.169.254",
        "2002:a9fe:a9fe::",
        "::10.0.0.1",
        "::ffff:0:10.0.0.1",
        "64:ff9b::10.0.0.1",
        "::93.184.215.14",
        "::ffff:0:93.184.215.14",
    ]
    .map(|text| text.parse::<IpAddr>().unwrap());
    let empty = Policy::default();
    let named =
        Policy::read(&["10.0.0.0/8", "169.254.0.0/16", "64:ff9b::/96", "2002::/16"]).unwrap();

    let by_empty = addresses.map(|address| empty.allows(address));
    let by_named = addresses.map(|address| named.allows(address));

    assert_eq!(
        by_empty,
        [false, false, false, false, false, false, false, true, true]
    );
    assert_eq!(
        by_named,
        [false, false, false, false, true, true, true, true, true]
    );
}

/// A policy names an address that is not public in a range it names, and never a public one,
/// whatever range holds it, so that a secured egress calls a public address over `https` alone.
///
/// Scenario: a policy that names `93.184.0.0/16`, `0.0.0.0/0`, `::/0` and `10.0.0.0/8`, asked of a
/// public IPv4 and IPv6 address, the public IPv4 address written inside IPv6, and a private
/// address; and the empty policy, asked of the same.
///
/// Expected behavior:
/// - the policy names the private address alone;
/// - both allow every address but the private one, which only the first allows.
#[test]
fn a_policy_names_no_public_address_whatever_range_holds_it() {
    let addresses = [
        "93.184.215.14",
        "2606:2800:21f:cb07:6820:80da:af6b:8b2c",
        "::ffff:93.184.215.14",
        "10.0.0.1",
    ]
    .map(|text| text.parse::<IpAddr>().unwrap());
    let wide = Policy::read(&["93.184.0.0/16", "0.0.0.0/0", "::/0", "10.0.0.0/8"]).unwrap();
    let empty = Policy::default();

    let names = addresses.map(|address| wide.names(address));
    let allows = addresses.map(|address| (wide.allows(address), empty.allows(address)));

    assert_eq!(names, [false, false, false, true]);
    assert_eq!(
        allows,
        [(true, true), (true, true), (true, true), (true, false)]
    );
}

/// The permission for `http` is a list of what is private, never whatever is not public: a policy
/// naming every address names those of this machine or a private network alone, by the rows
/// `munus-client` judges a server written `http` by; and allows each of them, as before.
///
/// Scenario: a policy that names `0.0.0.0/0` and `::/0`, asked of each row of `private.txt`:
/// loopback, private, shared, link-local, unique-local and mapped addresses; public ones; and the
/// special addresses that are not private, the unspecified, broadcast, multicast, documentation,
/// benchmarking, reserved and deprecated ones, and the forms that carry IPv4 inside IPv6,
/// compatible, translated, NAT64's, 6to4's and Teredo's. The rows hold no metadata address.
///
/// Expected behavior:
/// - it names each row marked `private`, and no other;
/// - it allows every row.
#[test]
fn a_policy_names_for_http_the_private_addresses_alone_and_allows_every_other_as_before() {
    let rows: Vec<(IpAddr, bool)> = (include_str!("private.txt").lines())
        .map(|row| {
            let (address, said) = row.split_once(' ').unwrap();
            let private = match said {
                "private" => true,
                "not" => false,
                other => panic!("a row says neither `private` nor `not`: {other}"),
            };
            (address.parse().unwrap(), private)
        })
        .collect();
    let every = Policy::read(&["0.0.0.0/0", "::/0"]).unwrap();

    let named: Vec<(IpAddr, bool)> = (rows.iter())
        .map(|(address, _)| (*address, every.names(*address)))
        .collect();
    let refused: Vec<IpAddr> = (rows.iter())
        .map(|(address, _)| *address)
        .filter(|address| !every.allows(*address))
        .collect();

    assert_eq!(named, rows);
    assert_eq!(refused, Vec::<IpAddr>::new());
}
