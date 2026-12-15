// SPDX-License-Identifier: Apache-2.0
//! Who is calling: the host a call names, which a development server holds to its loopback, and
//! what the call presents to the identity seam, its `authorization` and the principal it states in
//! `munus-principal`, each value as it came.
//!
//! In development a call names `127.0.0.1` or `localhost`, with any port, in its `Host` and in its
//! address where it gives one in full, so that a web page whose own name was rebound to this
//! machine is not served; neither is believed over the other. A production server takes any host:
//! it listens beyond this machine, and a call there carries a token that no page holds.

use hyper::header::{AUTHORIZATION, HeaderMap};
use hyper::http::request::Parts;
use machine::Presented;

use crate::listen;

/// The header that states the principal a call is made by.
const PRINCIPAL: &str = "munus-principal";

/// The names of this machine's loopback address that a call in development gives its host.
const LOOPBACK: [&str; 2] = ["127.0.0.1", "localhost"];

/// Returns what the call whose headers are `headers` presents to the identity seam: each value of
/// its `authorization`, and each principal it states, as they came.
pub(crate) fn presented(headers: &HeaderMap) -> Presented {
    let values = |name: &str| {
        (headers.get_all(name).iter())
            .map(|value| value.as_bytes().to_vec())
            .collect()
    };
    Presented::new(values(AUTHORIZATION.as_str()), values(PRINCIPAL))
}

/// Says whether the call whose head is `head` names this machine's loopback address, as
/// `127.0.0.1` or `localhost` with any port or none: in one `Host` header, and in its address
/// where it gives one in full.
pub(crate) fn names_us(head: &Parts) -> bool {
    listen::names(head, ours)
}

/// Says whether `host`, as a `Host` header writes it, is `127.0.0.1` or `localhost`, with a port
/// of digits or none.
fn ours(host: &str) -> bool {
    listen::named(host, &LOOPBACK)
}

#[cfg(test)]
mod tests {
    use super::ours;

    /// A host is ours only as `127.0.0.1` or `localhost`, with a port of digits or none.
    ///
    /// Scenario: hosts as a `Host` header writes them: the two names alone, with a port, in
    /// capitals, with an empty port, a port that is no number, another name, a name that only
    /// begins with ours, and the IPv6 loopback.
    ///
    /// Expected behavior:
    /// - the two names, alone, with a port and `localhost` in capitals, are ours;
    /// - every other is not.
    #[test]
    fn a_host_is_ours_only_as_the_loopback_s_two_names_with_any_port() {
        let ours_all = [
            "127.0.0.1",
            "localhost",
            "127.0.0.1:7117",
            "localhost:0",
            "LOCALHOST:65535",
        ];
        let not_ours = [
            "127.0.0.1:",
            "localhost:http",
            "evil.example",
            "evil.example:7117",
            "127.0.0.1.evil.example",
            "localhost.evil.example:7117",
            "[::1]:7117",
            "",
        ];

        assert!(ours_all.iter().all(|host| ours(host)), "{ours_all:?}");
        assert!(!not_ours.iter().any(|host| ours(host)), "{not_ours:?}");
    }
}
