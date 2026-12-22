// SPDX-License-Identifier: Apache-2.0
//! Which addresses a call may reach: every public address; an address of the ranges that are not
//! public (this machine, private networks, link-local, shared, documentation, multicast, reserved,
//! and those that carry an IPv4 address inside IPv6) only where the host's policy names a range
//! that holds it; and never the address of a cloud's metadata service, whatever the policy names.
//!
//! An IPv4 address written inside IPv6 is read as the IPv4 address it is: mapped (`::ffff:a.b.c.d`),
//! translated (`::ffff:0:a.b.c.d`) and compatible (`::a.b.c.d`). One carried by NAT64
//! (`64:ff9b::a.b.c.d`) or 6to4 (`2002:aabb:ccdd::`) stays in its range, which no call reaches unless
//! the policy names it, and is never a metadata service's, whatever the policy names.
//!
//! Which of them a secured egress may call in plain `http` is a narrower list: an address of this
//! machine or of a private network, as `private.rs` lists them, in a range the policy names. The
//! two readings differ, each the careful side of its own question. Whether a call may reach an
//! address at all takes the wider reading, so that no form of an address escapes the ranges;
//! whether it may carry what it carries in clear takes the narrower, so that no form leaves the
//! private networks: a compatible or translated form, or one of NAT64's or 6to4's prefix, is judged
//! as itself, and is never private. Naming NAT64's prefix lets its addresses be called over
//! `https`, never `http`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ipnet::IpNet;

use crate::private::private;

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
/// whatever the policy allows: AWS's instance metadata, its container and pod credentials,
/// Alibaba's metadata, and Google Cloud's metadata over IPv6.
const METADATA: [IpAddr; 7] = [
    IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 2)),
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 23)),
    IpAddr::V4(Ipv4Addr::new(100, 100, 100, 200)),
    IpAddr::V6(Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254)),
    IpAddr::V6(Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x23)),
    IpAddr::V6(Ipv6Addr::new(0xfd20, 0xce, 0, 0, 0, 0, 0, 0x254)),
];

/// What a host allows of the addresses that are not public: the ranges it names. A range names
/// the addresses it holds that are not public; a public address needs no naming, and a range that
/// holds one lets a secured egress call it over `https` alone.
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
/// assert!(!Policy::read(&["0.0.0.0/0"]).unwrap().names("93.184.215.14".parse().unwrap()));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// The ranges allowed beside the public addresses.
    allowed: Vec<IpNet>,
    /// The addresses allowed beside them over `https` alone: what a host named over `https`
    /// resolved to, which earns no call over `http`.
    secured: Vec<IpAddr>,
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
            secured: Vec::new(),
        })
    }

    /// Returns the same policy, allowing `addresses` beside its ranges over `https` alone: a call
    /// may reach them, and a secured egress never calls them over `http` for it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_egress::Policy;
    ///
    /// let inside = "10.0.0.5".parse().unwrap();
    /// let policy = Policy::default().securing(&[inside]);
    /// assert!(policy.allows(inside));
    /// assert!(!policy.names(inside));
    /// ```
    #[must_use]
    pub fn securing(mut self, addresses: &[IpAddr]) -> Self {
        self.secured
            .extend(addresses.iter().copied().map(unwrapped));
        self
    }

    /// Whether `address` is of this machine or of a private network, in a range the policy names,
    /// and one a call may reach: one a secured egress may call over `http`. Any other address is
    /// called over `https` alone, whatever range holds it, an IPv4 address mapped into IPv6
    /// (`::ffff:a.b.c.d`) read as itself and every other form judged as it is written.
    #[must_use]
    pub fn names(&self, address: IpAddr) -> bool {
        let address = unmapped(address);
        private(address)
            && self.allows(address)
            && self.allowed.iter().any(|range| range.contains(&address))
    }

    /// Whether a call may reach `address`.
    #[must_use]
    pub fn allows(&self, address: IpAddr) -> bool {
        let address = unwrapped(address);
        let carried = carried(address).map(IpAddr::V4);
        if METADATA.contains(&address) || carried.is_some_and(|inner| METADATA.contains(&inner)) {
            return false;
        }
        !special(address)
            || self.allowed.iter().any(|range| range.contains(&address))
            || self.secured.contains(&address)
    }
}

/// Returns `address`, an IPv4 address written inside IPv6 read as the IPv4 address it is: mapped,
/// translated, or compatible (but `::` and `::1`, which are IPv6's own).
fn unwrapped(address: IpAddr) -> IpAddr {
    let IpAddr::V6(v6) = address else {
        return address;
    };
    let inner = IpAddr::V4(last_four(v6));
    match v6.segments() {
        [0, 0, 0, 0, 0, 0, 0, 0 | 1] => address,
        [0, 0, 0, 0, 0, 0 | 0xffff, _, _] | [0, 0, 0, 0, 0xffff, 0, _, _] => inner,
        _ => address,
    }
}

/// Returns `address`, an IPv4 address mapped into IPv6 (`::ffff:a.b.c.d`) read as the IPv4 address
/// it is, and no other form.
fn unmapped(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    }
}

/// Returns the IPv4 address that NAT64's form (`64:ff9b::/96`) or 6to4's (`2002::/16`) of
/// `address` carries, where it is in one.
fn carried(address: IpAddr) -> Option<Ipv4Addr> {
    let IpAddr::V6(v6) = address else {
        return None;
    };
    match v6.segments() {
        [0x64, 0xff9b, 0, 0, 0, 0, _, _] => Some(last_four(v6)),
        [0x2002, high, low, ..] => Some(Ipv4Addr::from(u32::from(high) << 16 | u32::from(low))),
        _ => None,
    }
}

/// Returns the IPv4 address that the last four bytes of `address` write.
fn last_four(address: Ipv6Addr) -> Ipv4Addr {
    let [.., a, b, c, d] = address.octets();
    Ipv4Addr::new(a, b, c, d)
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
