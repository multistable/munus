// SPDX-License-Identifier: Apache-2.0
//! What a call's head says: the host it names, each value of a header, and the text a segment of
//! its path writes.

use hyper::header::{HOST, HeaderMap};
use hyper::http::request::Parts;

/// Says whether the call whose head is `head` names a host that `ours` says is its listener's: in
/// one `Host` header, and in its address where it gives one in full, so that neither is believed
/// over the other.
pub fn names(head: &Parts, ours: impl Fn(&str) -> bool) -> bool {
    let mut hosts = head.headers.get_all(HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return false;
    };
    let in_the_address = head
        .uri
        .authority()
        .is_none_or(|authority| ours(authority.as_str()));
    in_the_address && host.to_str().is_ok_and(ours)
}

/// Says whether `host`, as a `Host` header writes it, is one of `hosts`, each a name or an IPv4
/// address, in any case, with a port of digits or none.
#[must_use]
pub fn named(host: &str, hosts: &[&str]) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            name
        }
        Some(_) => return false,
        None => host,
    };
    hosts.iter().any(|ours| name.eq_ignore_ascii_case(ours))
}

/// Returns each value of the header `name` of `headers`, its bytes as they came, in their order.
#[must_use]
pub fn values(headers: &HeaderMap, name: &str) -> Vec<Vec<u8>> {
    (headers.get_all(name).iter())
        .map(|value| value.as_bytes().to_vec())
        .collect()
}

/// Returns the text that a segment of a path writes, each `%` and two hexadecimal digits read as
/// the byte they name (RFC 3986, section 2.1); none where an escape is broken or the bytes are no
/// UTF-8.
#[must_use]
pub fn decoded(segment: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let high = char::from(rest.next()?).to_digit(16)?;
            let low = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}
