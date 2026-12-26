// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a seat: its counts of open tasks, and which of them wait or are held.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// What a reader sees of a seat: its open tasks that are unattended, those that wait at a cap, the ids of those that wait for a holder to take them, and the ids of those its own registration holds (§3.3, §4.5, §6.7; §13, the read `{seat}`).
///
/// A reader written before `waiting` or `held` reads a seat seen with them,
/// and a reader of this version reads one without them as waiting for
/// nothing, and as naming nothing held: the fields are open, and break no
/// client.
///
/// # Examples
///
/// ```
/// use munus_wire::{Natural, SeatSeen, Text};
///
/// let seen = SeatSeen::new(Natural::from(2), Natural::from(1));
/// assert_eq!(serde_json::to_string(&seen)?, r#"{"unattended":"2","gated":"1","waiting":[],"held":[]}"#);
/// let open = seen.waiting(vec![Text::new("t2")?]).held(vec![Text::new("t1")?]);
/// assert_eq!(serde_json::to_string(&open)?, r#"{"unattended":"2","gated":"1","waiting":["t2"],"held":["t1"]}"#);
/// let older: SeatSeen = serde_json::from_str(r#"{"unattended":"2","gated":"1"}"#)?;
/// assert!(older.waiting.is_empty() && older.held.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SeatSeen {
    /// How many of its tasks are unattended.
    pub unattended: Natural,
    /// How many of its tasks wait at a cap.
    pub gated: Natural,
    /// Its open tasks that the plane has, waiting for a holder to take them, by their ids: in the order of the seat's head where a read of the seat names them, and in the order of their ids where a wait on the seat does, which reads no head; all of them, or the page of them that `first` and `after` ask for. Where `first` cuts the `waiting` of a wait on a seat, it holds the tasks that were opened first, in the order of their ids. What a runtime takes before it pulls new work (§4.5, §4.6).
    #[serde(default)]
    pub waiting: Vec<Text>,
    /// Its open tasks in the custody of the registration the read is made as, by their ids, in the order of the seat's head, or the page of them that the read's `first` and `after` ask for: what a runtime that starts again holds still, whichever of its sessions took each, or its door, and pulls to be shown (§3.3, §4.4). A task taken while the seat is read may be in `waiting` too: whoever takes each task `waiting` passes over one it holds already, which a take answers as not built. None for a reader that does not attend the seat, and none where a wait on the seat names what waits, which reads no task held.
    #[serde(default)]
    pub held: Vec<Text>,
    /// Where `first` cut a list of this answer, an opaque text that marks where each list it cut stopped: read again with it as `after` for the items after it. Left out where no list was cut, and in a wait on a seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub more: Option<Text>,
}

/// How a seat seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "SeatSeen")]
struct SeatSeenFields {
    /// How many of its tasks are unattended.
    unattended: Natural,
    /// How many of its tasks wait at a cap.
    gated: Natural,
    /// The ids of its tasks that wait for a holder, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    waiting: Vec<Text>,
    /// The ids of its tasks that the reader's registration holds, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    held: Vec<Text>,
    /// Where each list that was cut stopped.
    #[serde(default, deserialize_with = "expect::present")]
    more: Option<Text>,
}

expect::own_object!(SeatSeen, fields SeatSeenFields, "a seat seen, which is a JSON object");

impl SeatSeen {
    /// Returns what is seen of a seat with `unattended` tasks unattended and `gated` gated.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, SeatSeen};
    ///
    /// assert_eq!(SeatSeen::new(Natural::from(3), Natural::from(0)).unattended.get(), 3);
    /// ```
    #[must_use]
    pub const fn new(unattended: Natural, gated: Natural) -> Self {
        Self {
            unattended,
            gated,
            waiting: Vec::new(),
            held: Vec::new(),
            more: None,
        }
    }

    /// Returns what is seen of the seat, its tasks `waiting` for a holder, by their ids.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, SeatSeen, Text};
    ///
    /// let seen = SeatSeen::new(Natural::from(1), Natural::from(0)).waiting(vec![Text::new("t1")?]);
    /// assert_eq!(seen.waiting, [Text::new("t1")?]);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn waiting(mut self, waiting: Vec<Text>) -> Self {
        self.waiting = waiting;
        self
    }

    /// Returns what is seen of the seat, its tasks `held` by the registration its reader reads as, by their ids.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, SeatSeen, Text};
    ///
    /// let seen = SeatSeen::new(Natural::from(1), Natural::from(0)).held(vec![Text::new("t1")?]);
    /// assert_eq!(seen.held, [Text::new("t1")?]);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn held(mut self, held: Vec<Text>) -> Self {
        self.held = held;
        self
    }
}
