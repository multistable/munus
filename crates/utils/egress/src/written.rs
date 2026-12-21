// SPDX-License-Identifier: Apache-2.0
//! The address a URL's host writes, read once for both moments a host is judged: when a URL is
//! refused before any call ([`crate::Egress::refuses`]), and when a call resolves it. A host the
//! system's resolver would read as an address is read so here, never handed to the resolver, so
//! that what a call would refuse is refused before it, in the same words.
//!
//! Beside IPv4 and IPv6 as the standard library reads them, the system reads IPv4 written in one
//! to four parts, each in decimal, in hexadecimal after `0x`, or in octal after a leading `0`, the
//! last part filling the bytes left (`1572394766`, `0x5db8d70e`, `93.184.215.014`,
//! `93.12113678`); and IPv6 with a zone after `%` (`fe80::1%en0`). A zone is read at each moment
//! for what that moment needs: before a call, the address is judged as written, without its zone;
//! at the call, the host is handed to the resolver, as a name is, since the resolver alone reads
//! the zone into the address's scope, and what it answers is judged and connected to, scope and
//! all.
//!
//! A spelling the system reads as a number and this does not, as leading zeros past a part's form,
//! a number past 32 bits or an octal part in IPv6's last four bytes, is a name here: admitted
//! before a call, as a name is, and judged at the call by the address the resolver answers, which
//! is the one connected to.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The most parts an IPv4 address is written in.
const PARTS: usize = 4;

/// Returns the address `host` writes, where it writes one.
pub(crate) fn written(host: &str) -> Option<IpAddr> {
    if let Ok(address) = host.parse::<IpAddr>() {
        return Some(address);
    }
    if let Some((address, zone)) = host.split_once('%') {
        let address = address.parse::<Ipv6Addr>().ok()?;
        return (!zone.is_empty()).then_some(IpAddr::V6(address));
    }
    parts(host).map(IpAddr::V4)
}

/// Returns the address a call connects to that `host` writes, where it writes one whole: none for
/// IPv6 with a zone, whose scope the resolver alone reads, so that the call asks it, as for a name.
pub(crate) fn whole(host: &str) -> Option<IpAddr> {
    if host.contains('%') {
        return None;
    }
    written(host)
}

/// Returns the IPv4 address `host` writes in parts, where it writes one.
fn parts(host: &str) -> Option<Ipv4Addr> {
    let parts: Vec<u32> = host.split('.').map(part).collect::<Option<_>>()?;
    let (last, leading) = parts.split_last()?;
    if leading.len() >= PARTS {
        return None;
    }
    let bits = 32 - 8 * u32::try_from(leading.len()).ok()?;
    if u64::from(*last) >= 1_u64 << bits {
        return None;
    }
    let high = (leading.iter()).try_fold(0_u64, |high, part| {
        (*part <= 0xff).then(|| (high << 8) | u64::from(*part))
    })?;
    u32::try_from((high << bits) | u64::from(*last))
        .ok()
        .map(Ipv4Addr::from)
}

/// Returns the number one part writes: hexadecimal after `0x`, octal after a leading `0`, else
/// decimal; none where it holds a sign, no digit, or a digit outside its base.
fn part(text: &str) -> Option<u32> {
    let (digits, radix) = match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => (text.get(2..)?, 16),
        [b'0', _, ..] => (text.get(1..)?, 8),
        _ => (text, 10),
    };
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

#[cfg(test)]
mod tests {
    use super::written;

    /// Each spelling the system reads as an address is read as the address it writes, and a name,
    /// or a spelling past an address's bounds, is none.
    ///
    /// Scenario: one public address written dotted, as one decimal number, in hexadecimal, with an
    /// octal part, in two parts and in three; IPv6 with a zone; and `door.example`, a part past
    /// 255, a last part past its bytes, five parts, an empty part, a signed part, `0x` alone, an
    /// octal part with an 8, and a zone with no address.
    ///
    /// Expected behavior:
    /// - the first six are 93.184.215.14, and 93.184.215.12 for the octal `014`;
    /// - the zoned IPv6 address is `fe80::1`;
    /// - each of the others is none.
    #[test]
    fn each_spelling_the_system_reads_as_an_address_is_read_as_it() {
        let read = [
            "93.184.215.14",
            "1572394766",
            "0x5db8d70e",
            "93.12113678",
            "93.184.55054",
            "93.184.215.014",
            "fe80::1%en0",
        ]
        .map(|host| written(host).map(|address| address.to_string()));
        let none = [
            "door.example",
            "93.256.215.14",
            "93.184.65536",
            "1.2.3.4.5",
            "93..215.14",
            "+93.184.215.14",
            "0x",
            "08.1.1.1",
            "%en0",
        ]
        .map(written);

        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            read,
            [
                some("93.184.215.14"),
                some("93.184.215.14"),
                some("93.184.215.14"),
                some("93.184.215.14"),
                some("93.184.215.14"),
                some("93.184.215.12"),
                some("fe80::1"),
            ]
        );
        assert_eq!(none, [None; 9]);
    }
}
