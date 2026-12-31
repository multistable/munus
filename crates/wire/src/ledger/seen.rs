// SPDX-License-Identifier: Apache-2.0
//! What a reader sees: of a task (`seen/task.rs`) and each custody it has had (`seen/custody.rs`),
//! a message (`signalled.rs`) and the selection it is to (`signalled/selection.rs`), a seat
//! (`seen/seat.rs`), a seat's head, its news (`seen/news.rs`), a hold it holds, an address's card
//! (`seen/card.rs`), a gated act of its own, with the plan it may be (`seen/gated.rs`), or its
//! registration's door (`seen/door.rs`); or nothing there.

mod card;
mod custody;
mod door;
mod gated;
mod news;
mod seat;
mod task;

pub use card::CardSeen;
pub use custody::{CustodyEnd, CustodySeen};
pub use door::{DoorSeen, DoorState};
pub use gated::{GatedSeen, GatedState, Plan, PlanSeen};
pub use news::{NewsItem, NewsSeen};
pub use seat::{SeatSeen, SentSeen};
pub use task::TaskSeen;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Item, MessageSeen, Natural, Open, Text, Unknown, expect};

/// What a reader sees of what it read (§8.3): a task, a message, a seat, a seat's head or its news,
/// a hold it holds, a gated act of its own or its registration's door, each with the fields of
/// §13's read of it that this version carries; an address's card; or nothing there.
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
    /// A seat's news (§13, the read `{news}`).
    News(NewsSeen),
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
    /// The key of a seat's news seen.
    pub const NEWS: &'static str = "news";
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
        Self::NEWS,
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
    "what is seen holds one key, `task`, `message`, `seat`, `head`, `news`, `hold`, `card`, `gated`, `door` or `nothing`",
    "What a reader sees of what it read: an object of one key, `task`, `message`, `seat`, `head`, `news`, `hold`, `card`, `gated`, `door` or `nothing`.",
    [
        Task(TaskSeen) = TASK,
        Message(MessageSeen) = MESSAGE,
        Seat(SeatSeen) = SEAT,
        Head(HeadSeen) = HEAD,
        News(NewsSeen) = NEWS,
        Hold(HoldSeen) = HOLD,
        Card(CardSeen) = CARD,
        Gated(GatedSeen) = GATED,
        Door(DoorSeen) = DOOR,
        Nothing(NothingSeen) = NOTHING,
    ]
);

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
    /// Each thing served, in the order served, or the page of them that the read's `first` and `after` ask for.
    pub items: Vec<Served>,
    /// Where `first` cut a list of this answer, an opaque text that marks where each list it cut stopped: read again with it as `after` for the items after it. Left out where no list was cut, and in a wait on a seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub more: Option<Text>,
}

/// How a head seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "HeadSeen")]
struct HeadSeenFields {
    /// Each thing served, from a list.
    #[serde(deserialize_with = "expect::list")]
    items: Vec<Served>,
    /// Where each list that was cut stopped.
    #[serde(default, deserialize_with = "expect::present")]
    more: Option<Text>,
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
        Self { items, more: None }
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
