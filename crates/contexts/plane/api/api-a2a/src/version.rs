// SPDX-License-Identifier: Apache-2.0
//! The version of A2A a call speaks, which it states in `A2A-Version`, a header or a parameter of
//! its URL (A2A 1.0, §3.6): 1.0, whatever its patch. A call that states none speaks 0.3 by that
//! text, which the edge does not.

use hyper::http::request::Parts;
use listen::decoded;

use crate::refused::Refused;

/// The one version the edge speaks, its major and its minor.
const SPOKEN: [&str; 2] = ["1", "0"];

/// Says that the call whose head is `head` speaks the version of A2A the edge does.
///
/// # Errors
///
/// [`Refused::Version`] where it states another, two, or none.
pub(crate) fn spoken(head: &Parts) -> Result<(), Refused> {
    let headers = (head.headers.get_all(a2a::SVC_PARAM_VERSION).iter())
        .map(|value| value.to_str().unwrap_or_default().to_owned());
    let query = head.uri.query().unwrap_or_default();
    let parameters = (query.split('&'))
        .filter_map(|pair| pair.split_once('='))
        .filter(|(name, _)| name.eq_ignore_ascii_case(a2a::SVC_PARAM_VERSION))
        .map(|(_, value)| decoded(value).unwrap_or_default());
    let stated: Vec<String> = headers.chain(parameters).collect();
    if !stated.is_empty() && stated.iter().all(|version| speaks(version.trim())) {
        return Ok(());
    }
    Err(Refused::Version)
}

/// Says whether `version` is the one spoken, with a patch of digits or none.
fn speaks(version: &str) -> bool {
    let mut parts = version.split('.');
    let spoken = parts.next() == Some(SPOKEN[0]) && parts.next() == Some(SPOKEN[1]);
    let patch = parts
        .next()
        .is_none_or(|patch| !patch.is_empty() && patch.bytes().all(|byte| byte.is_ascii_digit()));
    spoken && patch && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use hyper::Request;

    use super::spoken;
    use crate::refused::Refused;

    /// Says whether a call to `address` with the headers `stated` is one of the version spoken.
    fn takes(address: &str, stated: &[&str]) -> bool {
        let call = (stated.iter())
            .fold(Request::builder().uri(address), |call, version| {
                call.header("a2a-version", *version)
            })
            .body(());
        let came = call.map(|call| spoken(&call.into_parts().0));
        assert!(matches!(came, Ok(Ok(()) | Err(Refused::Version))));
        matches!(came, Ok(Ok(())))
    }

    /// Only 1.0 is spoken, whatever its patch, stated in a header or a parameter.
    ///
    /// Scenario: calls that state `1.0`, `1.0.7`, `1.0` with spaces about it, `1.0` as the parameter
    /// `A2A-Version` beside another, and `1.0` both ways; then calls that state 0.3, 1.1, 2.0, `1`,
    /// `1.0.`, `1.0.x`, an empty version, none at all, 1.0 and 0.3 both, and 0.3 as a parameter.
    ///
    /// Expected behavior:
    /// - each of the first five is taken;
    /// - each of the others is refused for its version.
    #[test]
    fn only_1_0_is_spoken_whatever_its_patch() {
        let taken = [
            takes("/", &["1.0"]),
            takes("/", &["1.0.7"]),
            takes("/", &[" 1.0 "]),
            takes("/?historyLength=1&A2A-Version=1.0", &[]),
            takes("/?a2a-version=1.0", &["1.0"]),
        ];
        let refused = [
            takes("/", &["0.3"]),
            takes("/", &["1.1"]),
            takes("/", &["2.0"]),
            takes("/", &["1"]),
            takes("/", &["1.0."]),
            takes("/", &["1.0.x"]),
            takes("/", &[""]),
            takes("/", &[]),
            takes("/", &["1.0", "0.3"]),
            takes("/?A2A-Version=0.3", &["1.0"]),
        ];

        assert_eq!(taken, [true; 5]);
        assert_eq!(refused, [false; 10]);
    }
}
