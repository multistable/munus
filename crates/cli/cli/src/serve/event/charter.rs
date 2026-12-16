// SPDX-License-Identifier: Apache-2.0
//! What the log says of a start's charter: a role or a line of §6.7 that a `rule` of the start
//! made stand, `charter.applied`, and what that `rule` did.

/// A role of the start's charter that its `rule` made stand, as `charter.applied` says it: the
/// role, whether it was declared or amended, and the id of its `rule`, which carries the charter's
/// digest and the revision the start read.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Applied, Change, Event};
///
/// let id = format!("charter:{}:agent:4", "0".repeat(64));
/// let applied = Applied { role: "agent".to_owned(), change: Change::Amended, id };
/// assert_eq!(Event::CharterApplied(applied).value()["change"], "amended");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The role.
    pub role: String,
    /// Whether the store lacked it or held it otherwise.
    pub change: Change,
    /// The id of its `rule`.
    pub id: String,
}

/// A line of §6.7 and its value, as `charter.limits` writes them.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Limit};
///
/// let limit = Limit { line: "limit for a pair".to_owned(), value: "200/24h".to_owned() };
/// let extra = Event::LimitExtra(limit).value();
/// assert_eq!((extra["event"].as_str(), extra["limit"].as_str()), (Some("charter.extra"), Some("limit for a pair")));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    /// The line's name in §6.7.
    pub line: String,
    /// Its value, in its form.
    pub value: String,
}

/// A line of the start's charter that its `rule` made stand, as `charter.applied` says it: the
/// line and its value, whether the store held no owner's value of it, `declared`, or another,
/// `amended`, and the id of its `rule`, which carries the charter's digest and the revision the
/// start read.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Change, Event, Limit, LimitApplied};
///
/// let limit = Limit { line: "rate".to_owned(), value: "120/1h".to_owned() };
/// let id = format!("charter:{}:limit:rate:4", "0".repeat(64));
/// let applied = Event::LimitApplied(LimitApplied { limit, change: Change::Declared, id }).value();
/// assert_eq!((applied["limit"].as_str(), applied["value"].as_str()), (Some("rate"), Some("120/1h")));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitApplied {
    /// The line, at the charter's value.
    pub limit: Limit,
    /// Whether the store held no owner's value of it, or another.
    pub change: Change,
    /// The id of its `rule`.
    pub id: String,
}

/// What a start's `rule` did to a role of its charter.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Change::Declared.name(), "declared");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The store held no role of its name, and the `rule` declared it.
    Declared,
    /// The store held it otherwise than the charter says, and the `rule` amended it.
    Amended,
}

impl Change {
    /// Returns the change's name, as `charter.applied` says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Declared => "declared",
            Self::Amended => "amended",
        }
    }
}
