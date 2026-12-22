// SPDX-License-Identifier: Apache-2.0
//! Whether an address is of this machine or of a private network: the only addresses a secured
//! egress calls in plain `http`, where its policy names them, so that what a call carries never
//! crosses the internet in clear.
//!
//! The private addresses are loopback, IPv4's private ranges (10/8, 172.16/12, 192.168/16), its
//! shared range (100.64/10), link-local of both kinds, and IPv6's unique-local range (`fc00::/7`).
//! An IPv4 address mapped into IPv6 (`::ffff:a.b.c.d`) is the IPv4 address it is; every other
//! IPv6 address is judged as itself, so one of NAT64's prefix, 6to4's, Teredo's, or written
//! compatible or translated, is not private, whatever IPv4 address it carries. `munus-client`
//! judges a server written `http` by the same list; `tests/egress/private.txt` holds both to it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

// jscpd:ignore-start: `munus-client` holds the same list, and neither crate may take the other
/// The first octet of IPv4's shared range, 100.64.0.0/10.
const SHARED: u8 = 100;

/// The second octets of IPv4's shared range, 100.64.0.0/10: 64 to 127.
const SHARED_SECOND: std::ops::Range<u8> = 64..128;

/// Says whether `address` is of this machine or of a private network.
pub(crate) fn private(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => private_v4(v4),
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map_or_else(|| private_v6(v6), private_v4),
    }
}

/// Says whether the IPv4 address `address` is loopback, private, shared or link-local.
fn private_v4(address: Ipv4Addr) -> bool {
    let [first, second, _, _] = address.octets();
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || (first == SHARED && SHARED_SECOND.contains(&second))
}

/// Says whether the IPv6 address `address` is loopback, unique-local or link-local.
const fn private_v6(address: Ipv6Addr) -> bool {
    address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
}
// jscpd:ignore-end
