// SPDX-License-Identifier: Apache-2.0
//! The routes of the API's version 1, by path, each with the one method it takes: the four calls
//! on a space, `POST /v1/spaces/{space}/acts`, `/signals`, `/reads` and `/waits`; the held clock,
//! `POST /v1/clock`, a route only where the server holds one; and health, `GET /livez`, whether
//! the server lives, and `GET /readyz`, whether it is ready. A match on the path's segments; no
//! router.

use hyper::Method;

/// A call on a space, by the route it comes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    /// An act, on `acts`.
    Act,
    /// A signal, a pull or a cursor, on `signals`.
    Signal,
    /// A read, on `reads`.
    Read,
    /// A wait, a held read, on `waits`.
    Wait,
}

/// What a path names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route<'a> {
    /// Whether the server lives: `/livez`, answered without asking the machine.
    Live,
    /// Whether the server is ready: `/readyz`, answered once the machine's anchor and store do.
    Ready,
    /// The held clock, `/v1/clock`: a route only where the server holds one.
    Clock,
    /// A call on the space whose segment of the path is `space`, as it came.
    Call {
        /// The space's segment of the path, as it came, written as a path writes it.
        space: &'a str,
        /// The call.
        call: Call,
    },
}

impl Route<'_> {
    /// Returns the one method the route takes.
    pub(crate) const fn method(self) -> Method {
        match self {
            Self::Live | Self::Ready => Method::GET,
            Self::Clock | Self::Call { .. } => Method::POST,
        }
    }

    /// Returns the one method the route takes, as `Allow` names it.
    pub(crate) const fn allowed(self) -> &'static str {
        match self {
            Self::Live | Self::Ready => "GET",
            Self::Clock | Self::Call { .. } => "POST",
        }
    }
}

/// Returns the route that `path` names; none where no route has it.
pub(crate) fn route(path: &str) -> Option<Route<'_>> {
    let segments: Vec<&str> = path.strip_prefix('/')?.split('/').collect();
    match segments.as_slice() {
        ["livez"] => Some(Route::Live),
        ["readyz"] => Some(Route::Ready),
        ["v1", "clock"] => Some(Route::Clock),
        ["v1", "spaces", space, call] if !space.is_empty() => {
            let call = match *call {
                "acts" => Call::Act,
                "signals" => Call::Signal,
                "reads" => Call::Read,
                "waits" => Call::Wait,
                _ => return None,
            };
            Some(Route::Call { space, call })
        }
        _ => None,
    }
}

/// Returns the text that a segment of a path writes, each `%` and two hexadecimal digits read as
/// the byte they name (RFC 3986, section 2.1); none where an escape is broken or the bytes are no
/// UTF-8.
pub(crate) fn decoded(segment: &str) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::{Call, Route, decoded, route};

    /// Each route of version 1 is named by its path alone, and every other path by none.
    ///
    /// Scenario: the paths of health, of the held clock, of the four calls on the space `dev`, and
    /// paths that no route has: the root, a trailing `/`, a call of no space, another version, a
    /// call this version does not know, the held clock's route under a space, and a path one
    /// segment too long.
    ///
    /// Expected behavior:
    /// - `/livez` names liveness, `/readyz` readiness, and `/v1/clock` the held clock;
    /// - the four calls name their call on `dev`;
    /// - every other names none.
    #[test]
    fn each_route_of_version_one_is_named_by_its_path_alone() {
        let named = [
            "/livez",
            "/readyz",
            "/v1/clock",
            "/v1/spaces/dev/acts",
            "/v1/spaces/dev/signals",
            "/v1/spaces/dev/reads",
            "/v1/spaces/dev/waits",
        ]
        .map(route);
        let unnamed = [
            "/",
            "/livez/",
            "/v1/spaces//acts",
            "/v2/spaces/dev/acts",
            "/v1/spaces/dev/posts",
            "/v1/spaces/dev/clock",
            "/v1/spaces/dev/acts/a1",
            "v1/spaces/dev/acts",
        ]
        .map(route);

        let on_dev = |call| Some(Route::Call { space: "dev", call });
        assert_eq!(
            named,
            [
                Some(Route::Live),
                Some(Route::Ready),
                Some(Route::Clock),
                on_dev(Call::Act),
                on_dev(Call::Signal),
                on_dev(Call::Read),
                on_dev(Call::Wait),
            ]
        );
        assert_eq!(unnamed, [None; 8]);
    }

    /// A segment is read as the text it writes, and a broken one as none.
    ///
    /// Scenario: a plain segment, one with a space and an `é` written as escapes, and segments
    /// with an escape cut short, an escape of no hexadecimal digits, and bytes that are no UTF-8.
    ///
    /// Expected behavior:
    /// - the first two read as `dev` and `my é`;
    /// - the three broken ones read as none.
    #[test]
    fn a_segment_is_read_as_the_text_it_writes() {
        let read = ["dev", "my%20%C3%A9", "dev%2", "dev%zz", "%C3%28"].map(decoded);

        assert_eq!(
            read,
            [
                Some("dev".to_owned()),
                Some("my é".to_owned()),
                None,
                None,
                None
            ]
        );
    }
}
