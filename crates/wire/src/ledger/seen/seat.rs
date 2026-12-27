// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a seat: its counts of open tasks, which of them wait or are held, and which it sent.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Natural, Open, Position, Text, expect};

/// What a reader sees of a seat: its open tasks that are unattended, those that wait at a cap, the ids of those that wait for a holder to take them, the ids of those its own registration holds, and those it sent (§3.3, §4.5, §6.7; §13, the read `{seat}`).
///
/// A reader written before `waiting` or `held` reads a seat seen with them,
/// and a reader of this version reads one without them as waiting for
/// nothing, and as naming nothing held: the fields are open, and break no
/// client. `sent` is absent from an answer that does not say what the seat
/// sent, which is not the same as `[]`, nothing sent that is still open.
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
/// assert!(older.waiting.is_empty() && older.held.is_empty() && older.sent.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SeatSeen {
    /// How many of its tasks are unattended.
    pub unattended: Natural,
    /// How many of its tasks wait at a cap.
    pub gated: Natural,
    /// Its open tasks at the position `waiting` (§4.5), for a holder to take, by their ids: in the order of the seat's head where a read of the seat names them, and in the order of their ids where a wait on the seat does, which reads no head; all of them, or the page of them that `first` and `after` ask for. Where `first` cuts the `waiting` of a wait on a seat, it holds the tasks that were opened first, in the order of their ids. What a runtime takes before it pulls new work (§4.5, §4.6).
    #[serde(default)]
    pub waiting: Vec<Text>,
    /// Its open tasks in the custody of the registration the read is made as, by their ids, in the order of the seat's head, or the page of them that the read's `first` and `after` ask for: what a runtime that starts again holds still, whichever of its sessions took each, or its door, and pulls to be shown (§3.3, §4.4). A task taken while the seat is read may be in `waiting` too: whoever takes each task `waiting` passes over one it holds already, which a take answers as not built. None for a reader that does not attend the seat, and none where a wait on the seat names what waits, which reads no task held.
    #[serde(default)]
    pub held: Vec<Text>,
    /// Its open tasks that it sent, by the seat they were sent as, in the order they were opened, or the page of them that the read's `first` and `after` ask for: each with the seat it is addressed to, its position and when it was opened (§4.2, §4.5). Left out where a wait on the seat names what waits, which reads no task sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<SentSeen>")]
    pub sent: Option<Vec<SentSeen>>,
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
    /// Its tasks that it sent, from a list; absent where it is not given.
    #[serde(default, deserialize_with = "sent_list")]
    sent: Option<Vec<SentSeen>>,
    /// Where each list that was cut stopped.
    #[serde(default, deserialize_with = "expect::present")]
    more: Option<Text>,
}

/// Reads what a seat sent: a list where it is present, never `null`.
fn sent_list<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<SentSeen>>, D::Error> {
    expect::list(deserializer).map(Some)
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
            sent: None,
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

    /// Returns what is seen of the seat, with the open tasks it `sent`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Open, Position, SeatSeen, SentSeen, Text};
    ///
    /// let sent = SentSeen::new(
    ///     Text::new("t1")?,
    ///     Text::new("agent/bo")?,
    ///     Open::Known(Position::Waiting),
    ///     Natural::from(0),
    /// );
    /// let seen = SeatSeen::new(Natural::from(0), Natural::from(0)).sent(vec![sent.clone()]);
    /// assert_eq!(seen.sent, Some(vec![sent]));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn sent(mut self, sent: Vec<SentSeen>) -> Self {
        self.sent = Some(sent);
        self
    }
}

/// What a reader sees of an open task that its seat sent, in the seat's list of them: which task, who has it to do, where it stands and since when (§4.2, §4.5).
///
/// Each field is the one of the same name in [`TaskSeen`](crate::TaskSeen),
/// which holds the rest: read the task by its `id` for it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Open, Position, SentSeen};
///
/// let line = r#"{"id":"t1","to":"agent/bo","position":"input_required","opened_at":"12"}"#;
/// let seen: SentSeen = serde_json::from_str(line)?;
/// assert_eq!(seen.position, Open::Known(Position::InputRequired));
/// assert_eq!(serde_json::to_string(&seen)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SentSeen {
    /// The task, by its id (§1.3).
    pub id: Text,
    /// The seat it is addressed to (§4.2).
    pub to: Text,
    /// Its position (§4.5).
    pub position: Open<Position>,
    /// When it was opened, in seconds of the ledger's time (§1.1, §4.2).
    pub opened_at: Natural,
}

/// How a sent task seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "SentSeen")]
struct SentSeenFields {
    /// The task.
    id: Text,
    /// The seat it is addressed to.
    to: Text,
    /// Its position.
    position: Open<Position>,
    /// When it was opened.
    opened_at: Natural,
}

expect::own_object!(SentSeen, fields SentSeenFields, "a sent task seen, which is a JSON object");

impl SentSeen {
    /// Returns what is seen of the task `id`, addressed to `to`, at `position`, opened at `opened_at`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Open, Position, SentSeen, Text};
    ///
    /// let waits = Open::Known(Position::Waiting);
    /// let seen = SentSeen::new(Text::new("t1")?, Text::new("agent/bo")?, waits, Natural::from(12));
    /// assert_eq!(seen.opened_at.get(), 12);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(id: Text, to: Text, position: Open<Position>, opened_at: Natural) -> Self {
        Self {
            id,
            to,
            position,
            opened_at,
        }
    }
}
