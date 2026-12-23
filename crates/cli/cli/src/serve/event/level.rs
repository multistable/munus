// SPDX-License-Identifier: Apache-2.0
//! The level of each event, one for each name: `error` where a person must act before it works,
//! `info` for everything the server goes on from by itself. Every line says it, second, after its
//! name, so that a reader finds what asks for someone by one key.

use super::Event;

/// The level of an event's line: whether a person must act before what it tells works.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Level, Why};
///
/// assert_eq!(Event::Stopped(Why::Terminated).level(), Level::Info);
/// assert_eq!(Level::Error.name(), "error");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The server goes on from it by itself, or it says what went well.
    Info,
    /// A person must act before it works.
    Error,
}

impl Level {
    /// Returns the level's name, as a line says it under `level`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Error => "error",
        }
    }
}

impl Event {
    /// Returns the event's level, one for each of its names: `error` for a bell or a wake's call
    /// that never left, a call over A2A with no address to act as, a call answered with no word of
    /// what failed, and a reaction held as not built, which stays due until a release builds it;
    /// `info` for every other.
    #[must_use]
    pub const fn level(&self) -> Level {
        match self {
            Self::BellRefused(_)
            | Self::WakeRefused(_)
            | Self::CallerUnseated(_)
            | Self::CallFailed(_)
            | Self::CourierHeld(_) => Level::Error,
            Self::Ready(_)
            | Self::CharterApplied(_)
            | Self::CharterExtra(_)
            | Self::LimitApplied(_)
            | Self::LimitExtra(_)
            | Self::LimitsUnread(_)
            | Self::IssuerUnchecked(_)
            | Self::CourierFailed(_)
            | Self::FollowerFailed(_)
            | Self::TellerFailed(_)
            | Self::BellUnanswered(_)
            | Self::ActLanded(_)
            | Self::TaskEnded(_)
            | Self::Dropped(_)
            | Self::Stopped(_)
            | Self::FrontReady(_)
            | Self::FrontFailed(_)
            | Self::FrontThrough(_)
            | Self::FrontStopped(_) => Level::Info,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::super::{
        Applied, Change, Event, Failed, Failure, FrontThrough, Limit, LimitApplied, Ready, Why,
        bell::tests::unanswered,
        front::tests::fronted,
        landed::tests::{ended, landed},
    };
    use crate::serve::{Serve, Token};

    /// Returns a failure of `kind` in `dev`, said for the first time.
    fn failed(kind: Failure) -> Failed {
        Failed {
            space: "dev".to_owned(),
            kind,
            note: "a note".to_owned(),
            repeated: 0,
        }
    }

    /// Returns one event of each member of the sum, in its order.
    fn each() -> Vec<Event> {
        let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
        let serve = Serve::read(&Map::new(), |_| Ok(token)).unwrap();
        let limit = Limit {
            line: "rate".to_owned(),
            value: "120/1h".to_owned(),
        };
        vec![
            Event::Ready(Ready::new(&serve, 7117, Some(7118))),
            Event::CharterApplied(Applied {
                role: "agent".to_owned(),
                change: Change::Declared,
                id: "charter:1".to_owned(),
            }),
            Event::CharterExtra("runner".to_owned()),
            Event::LimitApplied(LimitApplied {
                limit: limit.clone(),
                change: Change::Declared,
                id: "charter:2".to_owned(),
            }),
            Event::LimitExtra(limit),
            Event::LimitsUnread("the store failed".to_owned()),
            Event::IssuerUnchecked("eks".to_owned()),
            Event::CourierFailed(failed(Failure::Store)),
            Event::CourierHeld(failed(Failure::NotBuilt)),
            Event::FollowerFailed(failed(Failure::Fault)),
            Event::TellerFailed(failed(Failure::Store)),
            Event::BellRefused(failed(Failure::Refused)),
            Event::BellUnanswered(unanswered()),
            Event::WakeRefused(failed(Failure::Refused)),
            Event::CallFailed(failed(Failure::Unsure)),
            Event::CallerUnseated(failed(Failure::Refused)),
            Event::ActLanded(landed()),
            Event::TaskEnded(ended()),
            Event::Dropped(3),
            Event::Stopped(Why::Interrupted),
            Event::FrontReady(fronted()),
            Event::FrontFailed(failed(Failure::Refused)),
            Event::FrontThrough(FrontThrough {
                seat: "agent/translator".to_owned(),
                note: "a note".to_owned(),
            }),
            Event::FrontStopped(Why::Terminated),
        ]
    }

    /// Each name of the log has one level: `error` for the five where a person must act before it
    /// works, `info` for every other.
    ///
    /// Scenario: one event of each member of the sum, and a call's failure of each of its kinds.
    ///
    /// Expected behavior:
    /// - each name with its level, at its first place, is, asserted whole: `bell.refused`,
    ///   `wake.refused`, `call.failed`, `caller.unseated` and `courier.held` `error`, every other
    ///   name of `Event::NAMES` `info`, in the order of `Event::NAMES`;
    /// - two members of one name have its one level, and a call's failure is `error` whatever its
    ///   kind.
    #[test]
    fn each_name_of_the_log_has_one_level() {
        let mut named: Vec<(&str, &str)> = Vec::new();
        for event in each() {
            let pair = (event.name(), event.level().name());
            match named.iter().find(|(name, _)| *name == pair.0) {
                Some(held) => assert_eq!(*held, pair),
                None => named.push(pair),
            }
        }
        let kinds = [
            Failure::Store,
            Failure::Fault,
            Failure::NotBuilt,
            Failure::Refused,
            Failure::Unsure,
        ];
        let calls = kinds.map(|kind| Event::CallFailed(failed(kind)).level().name());

        assert_eq!(
            named,
            [
                ("server.ready", "info"),
                ("charter.applied", "info"),
                ("charter.extra", "info"),
                ("charter.unread", "info"),
                ("issuer.unchecked", "info"),
                ("courier.failed", "info"),
                ("courier.held", "error"),
                ("follower.failed", "info"),
                ("teller.failed", "info"),
                ("bell.refused", "error"),
                ("bell.unanswered", "info"),
                ("wake.refused", "error"),
                ("call.failed", "error"),
                ("caller.unseated", "error"),
                ("act.landed", "info"),
                ("task.ended", "info"),
                ("log.dropped", "info"),
                ("server.stopped", "info"),
                ("front.ready", "info"),
                ("front.failed", "info"),
                ("front.through", "info"),
                ("front.stopped", "info"),
            ]
        );
        let names: Vec<&str> = named.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, Event::NAMES);
        assert_eq!(calls, ["error"; 5]);
    }

    /// Every line says its level, second, after its name.
    ///
    /// Scenario: the line of one event of each member of the sum.
    ///
    /// Expected behavior:
    /// - each line's keys begin `event`, `level`, and its `level` is its event's level's name.
    #[test]
    fn every_line_says_its_level_after_its_name() {
        for event in each() {
            let line: Map<String, Value> = serde_json::from_str(&event.line().unwrap()).unwrap();
            let keys: Vec<&str> = line.keys().take(2).map(String::as_str).collect();

            assert_eq!(keys, ["event", "level"], "{line:?}");
            assert_eq!(line["level"], event.level().name(), "{line:?}");
        }
    }
}
