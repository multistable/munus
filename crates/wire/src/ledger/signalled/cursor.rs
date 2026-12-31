// SPDX-License-Identifier: Apache-2.0
//! What each cursor is answered with: one for a task, the task it named and the position shown at
//! its seat; one for what came back, the position shown there after it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// What a cursor kept: the task it named, which counts as shown, and the position shown at its
/// seat, which a cursor of a task does not move; neither, where its reporter does not hold the task
/// (§4.6).
///
/// # Examples
///
/// ```
/// use munus_wire::{CursorKept, Natural, Text};
///
/// let kept = CursorKept::new(Some(Natural::from(4))).of(Text::new("t1")?);
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"kept":"4","task":"t1"}"#);
/// assert_eq!(serde_json::to_string(&CursorKept::new(None))?, "{}");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CursorKept {
    /// The position held, on the seat's head, where munus holds one: `0` until news is reported
    /// there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub kept: Option<Natural>,
    /// The task named, where its reporter holds it: it counts as shown, by this report or by one
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub task: Option<Text>,
}

/// How the fields of the answer to a cursor for a task are read.
#[derive(Deserialize)]
#[serde(remote = "CursorKept")]
struct CursorKeptFields {
    /// The position held, where munus holds one.
    #[serde(default, deserialize_with = "expect::present")]
    kept: Option<Natural>,
    /// The task named, where its reporter holds it.
    #[serde(default, deserialize_with = "expect::present")]
    task: Option<Text>,
}

expect::own_object!(CursorKept, fields CursorKeptFields, "what a cursor kept, which is a JSON object");

impl CursorKept {
    /// Returns what a cursor kept: the position `kept`, or none, and no task; [`CursorKept::of`]
    /// names the task.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{CursorKept, Natural};
    ///
    /// assert_eq!(CursorKept::new(Some(Natural::from(7))).kept.map(|kept| kept.get()), Some(7));
    /// ```
    #[must_use]
    pub const fn new(kept: Option<Natural>) -> Self {
        Self { kept, task: None }
    }

    /// Returns what the cursor kept, of the task `task`, which its reporter holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{CursorKept, Natural, Text};
    ///
    /// let kept = CursorKept::new(Some(Natural::from(0))).of(Text::new("t1")?);
    /// assert_eq!(kept.task, Some(Text::new("t1")?));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn of(mut self, task: Text) -> Self {
        self.task = Some(task);
        self
    }
}

/// What a cursor for what came back kept: the position shown at the seat; nothing, where its
/// reporter does not attend the seat (§4.6).
///
/// The furthest position reported is the one held, so a cursor behind it
/// leaves it where it is, and is answered it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Natural, NewsKept};
///
/// assert_eq!(serde_json::to_string(&NewsKept::new(Some(Natural::from(7))))?, r#"{"kept":"7"}"#);
/// assert_eq!(serde_json::to_string(&NewsKept::new(None))?, "{}");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct NewsKept {
    /// The position held, on the seat's head, where munus holds one: `0` until news is reported
    /// there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub kept: Option<Natural>,
}

/// How the fields of the answer to a cursor for what came back are read.
#[derive(Deserialize)]
#[serde(remote = "NewsKept")]
struct NewsKeptFields {
    /// The position held, where munus holds one.
    #[serde(default, deserialize_with = "expect::present")]
    kept: Option<Natural>,
}

expect::own_object!(NewsKept, fields NewsKeptFields, "what a cursor for what came back kept, which is a JSON object");

impl NewsKept {
    /// Returns what a cursor for what came back kept: the position `kept`, or none.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, NewsKept};
    ///
    /// assert_eq!(NewsKept::new(Some(Natural::from(7))).kept.map(|kept| kept.get()), Some(7));
    /// ```
    #[must_use]
    pub const fn new(kept: Option<Natural>) -> Self {
        Self { kept }
    }
}
