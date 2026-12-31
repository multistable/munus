// SPDX-License-Identifier: Apache-2.0
//! The routes of the API's version 1, by path, each with the one method it takes: the four calls
//! on a space, `POST /v1/spaces/{space}/acts`, `/signals`, `/reads` and `/waits`, and its
//! operator's read of its health, `GET /v1/spaces/{space}/health`; the held clock,
//! `POST /v1/clock`, a route only where the server holds one; health, `GET /livez`, whether
//! the server lives, and `GET /readyz`, whether it is ready; and the operator's metrics,
//! `GET /metrics`, of the one space the server serves. A match on the path's segments; no router.

use hyper::Method;

pub(crate) use listen::decoded;

/// A call on a space, by the route it comes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    /// An act, on `acts`.
    Act,
    /// A signal, a pull or a cursor of either kind, on `signals`.
    Signal,
    /// A read, on `reads`.
    Read,
    /// A wait, a held read, on `waits`.
    Wait,
    /// The operator's read of the space's health, on `health`.
    Health,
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
    /// The operator's metrics, `/metrics`, of the space the server serves, which its path does not
    /// name.
    Metrics,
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
        if self.read() {
            Method::GET
        } else {
            Method::POST
        }
    }

    /// Returns the one method the route takes, as `Allow` names it.
    pub(crate) const fn allowed(self) -> &'static str {
        if self.read() { "GET" } else { "POST" }
    }

    /// Returns whether the route is read with `GET`, which sends nothing: health, readiness, the
    /// metrics and a space's health; every other route takes a body with `POST`.
    const fn read(self) -> bool {
        match self {
            Self::Live
            | Self::Ready
            | Self::Metrics
            | Self::Call {
                call: Call::Health, ..
            } => true,
            Self::Clock
            | Self::Call {
                call: Call::Act | Call::Signal | Call::Read | Call::Wait,
                ..
            } => false,
        }
    }
}

/// Returns the route that `path` names; none where no route has it.
pub(crate) fn route(path: &str) -> Option<Route<'_>> {
    let segments: Vec<&str> = path.strip_prefix('/')?.split('/').collect();
    match segments.as_slice() {
        ["livez"] => Some(Route::Live),
        ["readyz"] => Some(Route::Ready),
        ["metrics"] => Some(Route::Metrics),
        ["v1", "clock"] => Some(Route::Clock),
        ["v1", "spaces", space, call] if !space.is_empty() => {
            let call = match *call {
                "acts" => Call::Act,
                "signals" => Call::Signal,
                "reads" => Call::Read,
                "waits" => Call::Wait,
                "health" => Call::Health,
                _ => return None,
            };
            Some(Route::Call { space, call })
        }
        _ => None,
    }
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

    /// A space's health is named by its path, and is read with `GET`, as health is, where every
    /// call on a space is sent with `POST`.
    ///
    /// Scenario: the path of the health of the space `dev`, the same with a trailing segment, and
    /// the path of `dev`'s reads beside it.
    ///
    /// Expected behavior:
    /// - the first names the health of `dev`, taken with `GET`, as `Allow` names it;
    /// - the second names none;
    /// - `dev`'s reads are taken with `POST`.
    #[test]
    fn a_space_s_health_is_named_by_its_path_and_read_with_get() {
        let health = route("/v1/spaces/dev/health");
        let longer = route("/v1/spaces/dev/health/now");
        let reads = route("/v1/spaces/dev/reads").unwrap();

        let on_dev = Route::Call {
            space: "dev",
            call: Call::Health,
        };
        assert_eq!(health, Some(on_dev));
        assert_eq!(
            (on_dev.method(), on_dev.allowed()),
            (hyper::Method::GET, "GET")
        );
        assert_eq!(longer, None);
        assert_eq!(
            (reads.method(), reads.allowed()),
            (hyper::Method::POST, "POST")
        );
    }

    /// The operator's metrics are named by their path alone, and read with `GET`.
    ///
    /// Scenario: the path `/metrics`, the same with a trailing `/`, and the same under a space.
    ///
    /// Expected behavior:
    /// - the first names the metrics, taken with `GET`, as `Allow` names it;
    /// - the other two name none.
    #[test]
    fn the_metrics_are_named_by_their_path_alone_and_read_with_get() {
        let named = route("/metrics");
        let unnamed = ["/metrics/", "/v1/spaces/dev/metrics"].map(route);

        assert_eq!(named, Some(Route::Metrics));
        assert_eq!(
            (Route::Metrics.method(), Route::Metrics.allowed()),
            (hyper::Method::GET, "GET")
        );
        assert_eq!(unnamed, [None, None]);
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
