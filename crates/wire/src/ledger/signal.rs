// SPDX-License-Identifier: Apache-2.0
//! A signal, as a runtime sends it: a pull, a cursor for a task or a cursor for what came back
//! (`signal/news.rs`), each made as an agent's seat; or its registration's door or card; the bell
//! munus rings a door with, and its reply; and the call munus makes at a door to wake what runs
//! there, and its answer.

mod bell;
mod call;
mod card;
mod door;
mod news;

pub use bell::{Bell, Reply, Rung};
pub use call::{Answer, Call, Called};
pub use card::{Purpose, Skill};
pub use door::{Card, Door, Waking};
pub use news::News;

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::expect::{Kind, Plain};
use crate::{Text, Unknown, expect};

/// What a runtime tells the plane that moves a time, a count or a cursor, or says that a task was
/// shown, and changes no fact (§1.3): a pull, a cursor for a task, one for what came back, a door
/// or a card.
///
/// On the wire it is an object of one key, `pull`, `cursor`, `news`, `door` or `card`, whose value
/// is the signal. A signal carries no id: it takes no revision, and one made
/// again finds what the first kept (§1.3, §9, clause 7). A later version may
/// add a key, such as a heartbeat's: this one keeps a key it does not know, as
/// an [`Unknown<Signal>`], with its value as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{AgentSeat, Cursor, Signal, Text};
///
/// let signal: Signal = serde_json::from_str(r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["t1"]}}"#)?;
/// let Signal::Pull(pull) = &signal else {
///     return Err("the signal is a pull".into());
/// };
/// assert_eq!(pull.tasks, [Text::new("t1")?]);
/// let cursor = Signal::Cursor(Cursor::new(AgentSeat::new(Text::new("agent/bo")?), Text::new("t1")?));
/// assert_eq!(serde_json::to_string(&cursor)?, r#"{"cursor":{"as":{"seat":"agent/bo"},"task":"t1"}}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Signal {
    /// A pull: the tasks a turn fetches as it opens, or while it is open (§4.6).
    Pull(Pull),
    /// A cursor: a runtime has shown a task to its agent (§4.6).
    Cursor(Cursor),
    /// A cursor for what came back: a runtime has shown its agent the seat's news through an item
    /// (§4.6).
    News(News),
    /// A door: how the plane reaches a registration's runtime (§3.4, §8.4).
    Door(Door),
    /// A card: what a registration's runtime says of itself (§8.4, §12).
    Card(Card),
    /// A signal that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Signal {
    /// The key of a pull.
    pub const PULL: &'static str = "pull";
    /// The key of a cursor.
    pub const CURSOR: &'static str = "cursor";
    /// The key of a cursor for what came back.
    pub const NEWS: &'static str = "news";
    /// The key of a door.
    pub const DOOR: &'static str = "door";
    /// The key of a card.
    pub const CARD: &'static str = "card";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] =
        &[Self::PULL, Self::CURSOR, Self::NEWS, Self::DOOR, Self::CARD];
}

crate::open::keyed_sum!(
    Signal,
    Signals,
    "a signal, which is a JSON object of one key",
    "a signal holds one key, `pull`, `cursor`, `news`, `door` or `card`",
    "What a runtime tells the plane that moves a time, a count or a cursor, or says that a task was shown, and changes no fact: an object of one key, `pull`, `cursor`, `news`, `door` or `card`.",
    [
        Pull(Pull) = PULL,
        Cursor(Cursor) = CURSOR,
        News(News) = NEWS,
        Door(Door) = DOOR,
        Card(Card) = CARD
    ]
);

/// A pull, made as an agent's seat its author attends: the seat its tasks are at, the turn it names, and the tasks it fetches among those its runtime holds at that seat (§4.6).
///
/// Its tasks are at the seat it is made as, unless it names another in
/// `at`, a seat that parties hold, which the registration of the seat it is
/// made as covers. The plane fetches them in the order of the seat's head,
/// each once, whatever the order they are named in; a pull that names no
/// task is refused by the plane, not by the reader.
///
/// What a runtime owes before it attends a turn, where an answer may not have
/// reached it, is said at [`Pull::tasks`], once.
///
/// # Examples
///
/// ```
/// use munus_wire::{AgentSeat, Pull, Text};
///
/// let bo = AgentSeat::new(Text::new("agent/bo")?);
/// let pull = Pull::new(bo, Text::new("u1")?, vec![Text::new("t1")?, Text::new("t2")?]);
/// assert_eq!(serde_json::to_string(&pull)?, r#"{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["t1","t2"]}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Pull {
    /// The agent's seat it is made as, whose registration's the turn is (§2, §4.6).
    #[serde(rename = "as")]
    pub made_as: AgentSeat,
    /// The seat its tasks are at, where it is not the seat it is made as (§4.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub at: Option<Text>,
    /// The turn it names, by its name (§4.6).
    pub turn: Text,
    /// The tasks it fetches, by their ids, in the order named (§4.6). An `attend` may end any task its turn fetched, and the plane cannot know which answers reached the runtime. So before a runtime attends a turn in which a pull went unanswered, or in which it took again a task the turn had fetched, it pulls again in that turn, at the seat each such task is at, naming each task such a pull named, or it took again, that it still holds there, a take whose answer was lost counting as held. It names no other task: one kept for later would be fetched into the turn, for the `attend` to end. A task that pull is refused for, `not_held`, is dropped as that reason's fix says. The duty is met once such a pull is answered, or where nothing named is still held; then the runtime may attend. It is met too once the turn has ended, as a pull refused `turn_ended` tells, since no `attend` can then end anything in it.
    pub tasks: Vec<Text>,
}

/// How a pull's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Pull")]
struct PullFields {
    /// The seat it is made as.
    #[serde(rename = "as")]
    made_as: AgentSeat,
    /// The seat its tasks are at, where it names one.
    #[serde(default, deserialize_with = "expect::present")]
    at: Option<Text>,
    /// The turn it names.
    turn: Text,
    /// The tasks it fetches, from a list.
    #[serde(deserialize_with = "expect::list")]
    tasks: Vec<Text>,
}

expect::own_object!(Pull, fields PullFields, "a pull, which is a JSON object");

impl Pull {
    /// Returns the pull made as `made_as` into the turn named `turn`, fetching `tasks` at the seat it is made as; a caller sets [`Pull::at`] where they are at another.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{AgentSeat, Pull, Text};
    ///
    /// let mut pull = Pull::new(AgentSeat::new(Text::new("agent/bo")?), Text::new("u1")?, Vec::new());
    /// assert!(pull.tasks.is_empty() && pull.at.is_none());
    /// pull.at = Some(Text::new("desk/r")?);
    /// assert_eq!(serde_json::to_string(&pull)?, r#"{"as":{"seat":"agent/bo"},"at":"desk/r","turn":"u1","tasks":[]}"#);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn new(made_as: AgentSeat, turn: Text, tasks: Vec<Text>) -> Self {
        Self {
            made_as,
            at: None,
            turn,
            tasks,
        }
    }
}

/// A cursor for a task, made as an agent's seat: its runtime reports that it has shown the task it
/// names to its agent, after the showing (§4.6).
///
/// It counts for that task alone, and for as long as the custody it was shown under lasts; it moves
/// no position on a head.
///
/// # Examples
///
/// ```
/// use munus_wire::{AgentSeat, Cursor, Text};
///
/// let cursor: Cursor = serde_json::from_str(r#"{"as":{"seat":"agent/bo"},"task":"t1"}"#)?;
/// assert_eq!(cursor, Cursor::new(AgentSeat::new(Text::new("agent/bo")?), Text::new("t1")?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Cursor {
    /// The agent's seat it is made as, whose registration reports it (§2, §4.6).
    #[serde(rename = "as")]
    pub made_as: AgentSeat,
    /// The task shown, by its id.
    pub task: Text,
}

/// How a cursor's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Cursor")]
struct CursorFields {
    /// The seat it is made as.
    #[serde(rename = "as")]
    made_as: AgentSeat,
    /// The task shown.
    task: Text,
}

expect::own_object!(Cursor, fields CursorFields, "a cursor, which is a JSON object");

impl Cursor {
    /// Returns the cursor made as `made_as` that says `task` was shown.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{AgentSeat, Cursor, Text};
    ///
    /// let cursor = Cursor::new(AgentSeat::new(Text::new("agent/bo")?), Text::new("t1")?);
    /// assert_eq!(cursor.task.as_str(), "t1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(made_as: AgentSeat, task: Text) -> Self {
        Self { made_as, task }
    }
}

/// What a signal is made as: an agent's seat, the one form of `as` that a signal takes, since only a runtime at an agent's seat signals (§2, §4.6).
///
/// On the wire it is an object of one key, `seat`, as an act's or a read's
/// `as` is when made as a seat. A reader refuses any other form, and refuses
/// `"owner"` saying why: the scope's owner makes no signal.
///
/// # Examples
///
/// ```
/// use munus_wire::{AgentSeat, Text};
///
/// let seat: AgentSeat = serde_json::from_str(r#"{"seat":"agent/bo"}"#)?;
/// assert_eq!(seat, AgentSeat::new(Text::new("agent/bo")?));
/// assert!(serde_json::from_str::<AgentSeat>(r#""owner""#).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentSeat {
    /// The seat.
    pub seat: Text,
}

impl AgentSeat {
    /// The key of the seat.
    pub const SEAT: &'static str = "seat";

    /// Returns the agent's seat `seat`, as a signal is made as it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{AgentSeat, Text};
    ///
    /// assert_eq!(AgentSeat::new(Text::new("agent/bo")?).seat.as_str(), "agent/bo");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(seat: Text) -> Self {
        Self { seat }
    }
}

/// What a reader expects where a signal's `as` is due: the one form.
const EXPECTED: &str = r#"what a signal is made as, `{"seat":"<role>/<key>"}`"#;

/// What a reader says of `"owner"` where a signal's `as` is due: the form, and why.
const NOT_THE_OWNER: &str = r#"a signal is made as an agent's seat, `{"seat":"<role>/<key>"}`, and never as `"owner"`: only a runtime at an agent's seat signals, and the scope's owner holds none"#;

/// What a reader says of an object that is not the one key `seat`.
const ONE_SEAT: &str =
    r#"a signal is made as `{"seat":"<role>/<key>"}`, an object of the one key `seat`"#;

impl Serialize for AgentSeat {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry(Self::SEAT, &self.seat)?;
        map.end()
    }
}

impl<'de> Deserialize<'de> for AgentSeat {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(AgentSeats, &[Kind::Text, Kind::Object]))
    }
}

/// Reads what a signal is made as: an object of the one key `seat`; and refuses any other form, `"owner"` with its reason.
struct AgentSeats;

impl<'de> Visitor<'de> for AgentSeats {
    type Value = AgentSeat;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(EXPECTED)
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<AgentSeat, A::Error> {
        crate::open::one_key(access, ONE_SEAT, |key, access| match key.as_str() {
            AgentSeat::SEAT => access.next_value().map(AgentSeat::new),
            _ => Err(expect::refuse(
                &EXPECTED,
                &format_args!("an object of the key `{key}`"),
            )),
        })
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<AgentSeat, E> {
        match text {
            crate::MadeAs::OWNER => Err(E::custom(NOT_THE_OWNER)),
            _ => Err(expect::refuse(&EXPECTED, &expect::quoted(text))),
        }
    }
}

impl JsonSchema for AgentSeat {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("AgentSeat")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let seat = crate::open::described(
            generator.subschema_for::<Text>(),
            Some("The agent's seat that the signal's principal attends (§2)."),
        );
        json_schema!({
            "description": "What a signal is made as: an object of one key, `seat`, whose value is an agent's seat that its principal attends; never `owner`, and no other form.",
            "type": "object",
            "properties": { Self::SEAT: seat },
            "required": [Self::SEAT],
            "additionalProperties": false
        })
    }
}
