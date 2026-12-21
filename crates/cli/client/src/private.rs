// SPDX-License-Identifier: Apache-2.0
//! Whether an address is of this machine or of a private network, where a call in plain `http`
//! may carry its token: no other address is called but over `https`, so that a token never crosses
//! the internet in clear.
//!
//! The private addresses are loopback, IPv4's private ranges (10/8, 172.16/12, 192.168/16), its
//! shared range (100.64/10), link-local of both kinds, and IPv6's unique-local range (`fc00::/7`).
//! An IPv4 address written inside IPv6 (`::ffff:a.b.c.d`) is the IPv4 address it is; any other
//! IPv6 address is judged as itself, so one of NAT64's prefix, which leads to a public IPv4
//! address, is public.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::failure::Withheld;
use crate::server::Server;

/// The first octet of IPv4's shared range, 100.64.0.0/10.
const SHARED: u8 = 100;

/// The second octets of IPv4's shared range, 100.64.0.0/10: 64 to 127.
const SHARED_SECOND: std::ops::Range<u8> = 64..128;

/// Returns the addresses of `resolved` that a call to `server` may connect to, chosen from the
/// list alone: each, for a server written `https`; for one written `http`, those of this machine or
/// a private network, in their order.
///
/// # Errors
///
/// [`Withheld::InClear`] where the server is written `http` and none of `resolved` is private.
pub(crate) fn reachable(
    resolved: impl IntoIterator<Item = SocketAddr>,
    server: &Server,
) -> Result<Vec<SocketAddr>, Withheld> {
    let secured = server.secured();
    let kept: Vec<SocketAddr> = (resolved.into_iter())
        .filter(|address| secured || private(address.ip()))
        .collect();
    if kept.is_empty() && !secured {
        return Err(Withheld::InClear);
    }
    Ok(kept)
}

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

#[cfg(test)]
mod tests {
    use super::{private, reachable};
    use crate::failure::Withheld;
    use crate::server::Server;

    /// An address of this machine or of a private network is private, and one of the internet is
    /// not, an IPv4 address written inside IPv6 judged as the IPv4 address it is.
    ///
    /// Scenario: loopback of both kinds, an address of each IPv4 private range and of its ends, of
    /// the shared range, link-local of both kinds, unique-local, and a private IPv4 address written
    /// inside IPv6; then a public IPv4 address, the addresses just past the private and the shared
    /// ranges, IPv6's documentation range, a public IPv4 address written inside IPv6, and one of
    /// NAT64's prefix; and the IPv6 forms that carry a private IPv4 address, of 6to4, Teredo and
    /// IPv4-compatible, the unspecified address, and multicast of both kinds.
    ///
    /// Expected behavior:
    /// - each of the first eleven is private;
    /// - each of the last twelve is not.
    #[test]
    fn an_address_of_this_machine_or_a_private_network_is_private_and_one_of_the_internet_is_not() {
        let private_ones = [
            "127.0.0.1",
            "::1",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "169.254.1.1",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
        ];
        let public_ones = [
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
            "2002:a00:1::1",
            "2001:0:4136:e378:8000:63bf:f5ff:fffe",
            "::10.0.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "ff02::1",
        ];

        let judged = |addresses: &[&str]| -> Vec<(String, bool)> {
            (addresses.iter())
                .map(|address| ((*address).to_owned(), private(address.parse().unwrap())))
                .collect()
        };

        let expected = |addresses: &[&str], is: bool| -> Vec<(String, bool)> {
            (addresses.iter())
                .map(|address| ((*address).to_owned(), is))
                .collect()
        };
        assert_eq!(judged(&private_ones), expected(&private_ones, true));
        assert_eq!(judged(&public_ones), expected(&public_ones, false));
    }

    /// The addresses a call may connect to are chosen from the resolved list alone: for a server
    /// written `http`, the private ones in their order, none being withheld in clear; for one
    /// written `https`, every one.
    ///
    /// Scenario: a list of a public address, a private one and another public one; a list of one
    /// public address; each judged for `http`, then for `https`.
    ///
    /// Expected behavior:
    /// - for `http`, the mixed list keeps its private address alone, and the public one is
    ///   withheld `InClear`;
    /// - for `https`, each list is kept whole.
    #[test]
    fn the_addresses_called_are_chosen_from_the_resolved_list_alone() {
        let mixed = ["93.184.215.14:80", "10.0.0.1:80", "8.8.8.8:80"].map(|at| at.parse().unwrap());
        let public = ["93.184.215.14:80"].map(|at| at.parse().unwrap());

        let (http, https): (Server, Server) = (
            "http://munus.example".parse().unwrap(),
            "https://munus.example".parse().unwrap(),
        );

        let plain = (reachable(mixed, &http), reachable(public, &http));
        let secured = (reachable(mixed, &https), reachable(public, &https));

        assert_eq!(plain, (Ok(vec![mixed[1]]), Err(Withheld::InClear)));
        assert_eq!(secured, (Ok(mixed.to_vec()), Ok(public.to_vec())));
    }
}
