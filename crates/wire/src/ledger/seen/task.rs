// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a task: where it stands, how it ended, and whether it is unattended.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Detail, Ending, Open, Position, expect};

/// What a reader sees of a task: its position, how it ended, and whether it is unattended (§4.5; §13, the read `{task}`).
///
/// # Examples
///
/// ```
/// use munus_wire::{Detail, Ending, Open, Position, TaskSeen};
///
/// let line = r#"{"position":"closed","ending":"completed","detail":"answer","unattended":false}"#;
/// let seen: TaskSeen = serde_json::from_str(line)?;
/// assert_eq!(seen.ending, Some(Open::Known(Ending::Completed)));
/// assert_eq!(seen.detail, Some(Open::Known(Detail::Answer)));
/// assert_eq!(serde_json::to_string(&seen)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct TaskSeen {
    /// Its position (§4.5).
    pub position: Open<Position>,
    /// How it ended, where it has ended (§4.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Ending>")]
    pub ending: Option<Open<Ending>>,
    /// The detail of how it ended, where it has one (§4.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Detail>")]
    pub detail: Option<Open<Detail>>,
    /// Whether it is unattended: open, not gated, and not taken on by its seat (§6.7).
    pub unattended: bool,
}

/// How a task seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "TaskSeen")]
struct TaskSeenFields {
    /// Its position.
    position: Open<Position>,
    /// How it ended, where it has ended.
    #[serde(default, deserialize_with = "expect::present")]
    ending: Option<Open<Ending>>,
    /// The detail of how it ended, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    detail: Option<Open<Detail>>,
    /// Whether it is unattended.
    #[serde(deserialize_with = "expect::truth")]
    unattended: bool,
}

expect::own_object!(TaskSeen, fields TaskSeenFields, "a task seen, which is a JSON object");

impl TaskSeen {
    /// Returns what is seen of an open task at `position` that is not unattended; a caller sets [`TaskSeen::unattended`] where it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Position, TaskSeen};
    ///
    /// let mut seen = TaskSeen::new(Position::Waiting);
    /// seen.unattended = true;
    /// assert!(seen.ending.is_none() && seen.detail.is_none());
    /// assert_eq!(serde_json::to_string(&seen)?, r#"{"position":"waiting","unattended":true}"#);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn new(position: Position) -> Self {
        Self {
            position: Open::Known(position),
            ending: None,
            detail: None,
            unattended: false,
        }
    }
}
