// SPDX-License-Identifier: Apache-2.0
//! Which addresses a call may reach: every public address; an address of the ranges that are not
//! public (this machine, private networks, link-local, shared, documentation, multicast, reserved,
//! and those that carry an IPv4 address inside IPv6) only where the host's policy names a range
//! that holds it; and never the address of a cloud's metadata service, whatever the policy names.
//!
//! An IPv4 address written inside IPv6 (`::ffff:a.b.c.d`) is read as the IPv4 address it is.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ipnet::IpNet;

/// The ranges no call reaches unless the policy allows them: each address that is not public.
const SPECIAL: [&str; 27] = [
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "127.0.0.0/8",
    "169.254.0.0/16",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.0.2.0/24",
    "192.88.99.0/24",
    "192.168.0.0/16",
    "198.18.0.0/15",
    "198.51.100.0/24",
    "203.0.113.0/24",
    "224.0.0.0/4",
    "240.0.0.0/4",
    "::/128",
    "::1/128",
    "64:ff9b::/96",
    "64:ff9b:1::/48",
    "100::/64",
    "2001::/23",
    "2001:db8::/32",
    "2002::/16",
    "fc00::/7",
    "fe80::/10",
    "fec0::/10",
    "ff00::/8",
];

/// The addresses of clouds' metadata services and credential agents, which no call reaches
/// whatever the policy allows: AWS's instance metadata, its container and pod credentials, and
/// Alibaba's metadata.
const METADATA: [IpAddr; 6] = [
    IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 2)),
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 23)),
    IpAddr::V4(Ipv4Addr::new(100, 100, 100, 200)),
    IpAddr::V6(Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254)),
    IpAddr::V6(Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x23)),
];

/// What a host allows of the addresses that are not public: the ranges it names.
///
/// # Examples
///
/// ```
/// use munus_egress::Policy;
///
/// let policy = Policy::read(&["127.0.0.1/32"]).unwrap();
/// assert!(policy.allows("127.0.0.1".parse().unwrap()));
/// assert!(!policy.allows("10.0.0.1".parse().unwrap()));
/// assert!(policy.allows("93.184.215.14".parse().unwrap()));
/// assert!(!Policy::read(&["169.254.0.0/16"]).unwrap().allows("169.254.169.254".parse().unwrap()));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// The ranges allowed beside the public addresses.
    allowed: Vec<IpNet>,
}

/// A range a policy names that is no range: its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread(pub String);

impl Policy {
    /// Returns the policy that allows `ranges` beside the public addresses, each a range in CIDR
    /// (`10.0.0.0/8`) or one address (`127.0.0.1`).
    ///
    /// # Errors
    ///
    /// The first text that is neither.
    pub fn read(ranges: &[&str]) -> Result<Self, Unread> {
        let range = |text: &&str| {
            (text.parse::<IpNet>())
                .or_else(|_| text.parse::<IpAddr>().map(IpNet::from))
                .map_err(|_| Unread((*text).to_owned()))
        };
        Ok(Self {
            allowed: ranges.iter().map(range).collect::<Result<_, _>>()?,
        })
    }

    /// Whether a call may reach `address`.
    #[must_use]
    pub fn allows(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        if METADATA.contains(&address) {
            return false;
        }
        !special(address) || self.allowed.iter().any(|range| range.contains(&address))
    }
}

/// Whether `address` is of a range that is not public.
fn special(address: IpAddr) -> bool {
    SPECIAL
        .iter()
        .filter_map(|range| range.parse::<IpNet>().ok())
        .any(|range| range.contains(&address))
}

#[cfg(test)]
mod tests {
    use super::SPECIAL;

    /// Every special range parses, so none is passed over unread.
    ///
    /// Scenario: the table of ranges that are not public.
    ///
    /// Expected behavior:
    /// - each is a range in CIDR.
    #[test]
    fn every_special_range_is_a_range() {
        let unread: Vec<&str> = (SPECIAL.iter())
            .filter(|range| range.parse::<ipnet::IpNet>().is_err())
            .copied()
            .collect();

        assert_eq!(unread, Vec::<&str>::new());
    }
}
