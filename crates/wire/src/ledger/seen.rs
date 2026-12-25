// SPDX-License-Identifier: Apache-2.0
//! What a reader sees: of a task (`seen/task.rs`), a message (`signalled.rs`) and the selection it is to (`signalled/selection.rs`), a seat, a seat's head, a hold it holds, an address's card (`seen/card.rs`), a gated act of its own, with the plan it may be (`seen/gated.rs`), or its registration's door (`seen/door.rs`); or nothing there.

mod card;
mod door;
mod gated;
mod task;

pub use card::CardSeen;
pub use door::{DoorSeen, DoorState};
pub use gated::{GatedSeen, GatedState, Plan, PlanSeen};
pub use task::TaskSeen;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Item, MessageSeen, Natural, Open, Text, Unknown, expect};

/// What a reader sees of what it read (§8.3): a task, a message, a seat, a seat's head, a hold it holds, a gated act of its own or its registration's door, each with the fields of §13's read of it that this version carries; an address's card; or nothing there.
///
/// On the wire it is an object of one key, which names what was read. A
/// later version may answer another thing, such as a set: this one keeps a
/// key it does not know, as an [`Unknown<Seen>`], with its value as it came.
/// What does not exist and what its reader may not see are seen alike, as
/// [`Seen::Nothing`], `{"nothing":{}}`: an answer, never a failure, and one
/// that does not say whether the thing exists.
///
/// # Examples
///
/// ```
/// use munus_wire::{Natural, SeatSeen, Seen};
///
/// let seen: Seen = serde_json::from_str(r#"{"seat":{"unattended":"2","gated":"0"}}"#)?;
/// assert_eq!(seen, Seen::Seat(SeatSeen::new(Natural::from(2), Natural::from(0))));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Seen {
    /// A task (§13, the read `{task}`).
    Task(TaskSeen),
    /// A message its reader is a party to (§13, the read `{message}`).
    Message(MessageSeen),
    /// A seat (§13, the read `{seat}`).
    Seat(SeatSeen),
    /// A seat's head (§13, the read `{head}`).
    Head(HeadSeen),
    /// A hold its reader holds (§13, the read `{hold}`).
    Hold(HoldSeen),
    /// An address's card (§12).
    Card(CardSeen),
    /// A gated act, which its author alone sees until it passes (§5; §13, the read `{gated}`).
    Gated(GatedSeen),
    /// Its registration's door, which its registrant alone sees (§8.4; §13, the read `{door}`).
    Door(DoorSeen),
    /// Nothing there: no fact has the id, or its reader may not see it; one answer for both.
    Nothing(NothingSeen),
    /// What this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Seen {
    /// The key of a task seen.
    pub const TASK: &'static str = "task";
    /// The key of a message seen.
    pub const MESSAGE: &'static str = "message";
    /// The key of a seat seen.
    pub const SEAT: &'static str = "seat";
    /// The key of a seat's head seen.
    pub const HEAD: &'static str = "head";
    /// The key of a hold seen.
    pub const HOLD: &'static str = "hold";
    /// The key of a card seen.
    pub const CARD: &'static str = "card";
    /// The key of a gated act seen.
    pub const GATED: &'static str = "gated";
    /// The key of a door seen.
    pub const DOOR: &'static str = "door";
    /// The key of nothing there.
    pub const NOTHING: &'static str = "nothing";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[
        Self::TASK,
        Self::MESSAGE,
        Self::SEAT,
        Self::HEAD,
        Self::HOLD,
        Self::CARD,
        Self::GATED,
        Self::DOOR,
        Self::NOTHING,
    ];
}

crate::open::keyed_sum!(
    Seen,
    Sights,
    "what is seen, which is a JSON object of one key",
    "what is seen holds one key, `task`, `message`, `seat`, `head`, `hold`, `card`, `gated`, `door` or `nothing`",
    "What a reader sees of what it read: an object of one key, `task`, `message`, `seat`, `head`, `hold`, `card`, `gated`, `door` or `nothing`.",
    [
        Task(TaskSeen) = TASK,
        Message(MessageSeen) = MESSAGE,
        Seat(SeatSeen) = SEAT,
        Head(HeadSeen) = HEAD,
        Hold(HoldSeen) = HOLD,
        Card(CardSeen) = CARD,
        Gated(GatedSeen) = GATED,
        Door(DoorSeen) = DOOR,
        Nothing(NothingSeen) = NOTHING,
    ]
);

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
    /// Its open tasks that the plane has, waiting for a holder to take them, by their ids: in the order of the seat's head where a read of the seat names them, and in the order of their ids where a wait on the seat does, which reads no head. What a runtime takes before it pulls new work (§4.5, §4.6).
    #[serde(default)]
    pub waiting: Vec<Text>,
    /// Its open tasks in the custody of the registration the read is made as, by their ids, in the order of the seat's head: what a runtime that starts again holds still, whichever of its sessions took each, or its door, and pulls to be shown (§3.3, §4.4). A task taken while the seat is read may be in `waiting` too: whoever takes each task `waiting` passes over one it holds already, which a take answers as not built. None for a reader that does not attend the seat, and none where a wait on the seat names what waits, which reads no task held.
    #[serde(default)]
    pub held: Vec<Text>,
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

/// What a reader sees of a seat's head: each thing served to the seat, in the order served (§4.6; §13, the read `{head}`).
///
/// # Examples
///
/// ```
/// use munus_wire::{HeadSeen, Item, Served, Text};
///
/// let seen = HeadSeen::new(vec![Served::new(Item::Task, Text::new("t1")?), Served::new(Item::Ending, Text::new("t1")?)]);
/// let line = serde_json::to_string(&seen)?;
/// assert_eq!(line, r#"{"items":[{"word":"task","fact":"t1"},{"word":"ending","fact":"t1"}]}"#);
/// assert_eq!(serde_json::from_str::<HeadSeen>(&line)?, seen);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct HeadSeen {
    /// Each thing served, in the order served.
    pub items: Vec<Served>,
}

/// How a head seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "HeadSeen")]
struct HeadSeenFields {
    /// Each thing served, from a list.
    #[serde(deserialize_with = "expect::list")]
    items: Vec<Served>,
}

expect::own_object!(HeadSeen, fields HeadSeenFields, "a head seen, which is a JSON object");

impl HeadSeen {
    /// Returns what is seen of a head that has been served `items`, in their order.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::HeadSeen::new(Vec::new()).items.is_empty());
    /// ```
    #[must_use]
    pub const fn new(items: Vec<Served>) -> Self {
        Self { items }
    }
}

/// What a reader sees of a hold it holds: the seat its take named, whether it covers every seat under that seat's point too, whether it is live, and its incarnation, which a replica presents to join it (§3.1; §3.3, the same principal supersedes itself; §13, the read `{hold}`).
///
/// # Examples
///
/// ```
/// use munus_wire::{HoldSeen, Natural, Text};
///
/// let line = r#"{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}"#;
/// let seen: HoldSeen = serde_json::from_str(line)?;
/// assert_eq!(seen, HoldSeen::new(Text::new("review/cases")?, Natural::from(1)).under());
/// assert_eq!(serde_json::to_string(&seen)?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct HoldSeen {
    /// The seat its take named, written `<role>/<key>`.
    pub seat: Text,
    /// Whether it covers every seat under that seat's point too, its role's seats matched by `prefix` (§3.1).
    pub prefix: bool,
    /// Whether it is live.
    pub live: bool,
    /// Its incarnation: its generation, the first 1 and one more at each new start (§3.3, rule 3).
    pub incarnation: Natural,
}

/// How a hold seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "HoldSeen")]
struct HoldSeenFields {
    /// The seat its take named.
    seat: Text,
    /// Whether it covers every seat under the seat's point too.
    #[serde(deserialize_with = "expect::truth")]
    prefix: bool,
    /// Whether it is live.
    #[serde(deserialize_with = "expect::truth")]
    live: bool,
    /// Its incarnation.
    incarnation: Natural,
}

expect::own_object!(HoldSeen, fields HoldSeenFields, "a hold seen, which is a JSON object");

impl HoldSeen {
    /// Returns what is seen of a live hold that its take of `seat` began, of that seat alone, at `incarnation`; [`HoldSeen::under`] and [`HoldSeen::ended`] say otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{HoldSeen, Natural, Text};
    ///
    /// let seen = HoldSeen::new(Text::new("agent/bo")?, Natural::from(2));
    /// assert!(seen.live && !seen.prefix);
    /// assert_eq!(seen.incarnation.get(), 2);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(seat: Text, incarnation: Natural) -> Self {
        Self {
            seat,
            prefix: false,
            live: true,
            incarnation,
        }
    }

    /// Returns what is seen of the hold, covering every seat under its seat's point too.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{HoldSeen, Natural, Text};
    ///
    /// assert!(HoldSeen::new(Text::new("review/cases")?, Natural::from(1)).under().prefix);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn under(mut self) -> Self {
        self.prefix = true;
        self
    }

    /// Returns what is seen of the hold, ended.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{HoldSeen, Natural, Text};
    ///
    /// assert!(!HoldSeen::new(Text::new("agent/bo")?, Natural::from(1)).ended().live);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn ended(mut self) -> Self {
        self.live = false;
        self
    }
}

/// One thing served to a seat's head: the word it was served under, and the fact served, by its id (§4.6).
///
/// # Examples
///
/// ```
/// use munus_wire::{Item, Open, Served, Text};
///
/// let served: Served = serde_json::from_str(r#"{"word":"aside","fact":"t1"}"#)?;
/// assert_eq!(served.word, Open::Known(Item::Aside));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Served {
    /// The word it was served under.
    pub word: Open<Item>,
    /// The fact served, by its id.
    pub fact: Text,
}

/// How a thing served's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Served")]
struct ServedFields {
    /// The word it was served under.
    word: Open<Item>,
    /// The fact served.
    fact: Text,
}

expect::own_object!(Served, fields ServedFields, "a thing served, which is a JSON object");

impl Served {
    /// Returns the fact `fact` served under `word`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Item, Served, Text};
    ///
    /// assert_eq!(Served::new(Item::Joined, Text::new("m1")?).fact.as_str(), "m1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(word: Item, fact: Text) -> Self {
        Self {
            word: Open::Known(word),
            fact,
        }
    }
}

/// What a reader sees where there is nothing to see: no fact has the id it read, or it may not see the fact; one answer for both, so that it never says whether the thing exists (§8.3).
///
/// It carries no field in this version, and is written `{}`; a later version
/// may add one, which this one ignores.
///
/// # Examples
///
/// ```
/// use munus_wire::{NothingSeen, Seen};
///
/// let seen = Seen::Nothing(NothingSeen::new());
/// assert_eq!(serde_json::to_string(&seen)?, r#"{"nothing":{}}"#);
/// assert_eq!(serde_json::from_str::<Seen>(r#"{"nothing":{}}"#)?, seen);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct NothingSeen {}

/// How nothing seen is read: an object, whose fields this version does not know.
#[derive(Deserialize)]
#[serde(remote = "NothingSeen")]
struct NothingSeenFields {}

expect::own_object!(NothingSeen, fields NothingSeenFields, "nothing seen, which is a JSON object");

impl NothingSeen {
    /// Returns nothing seen.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::NothingSeen::new(), munus_wire::NothingSeen::default());
    /// ```
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}
