// SPDX-License-Identifier: Apache-2.0
//! What a wait answers: whether what it names has ended, with what its waiter sees of it; and, in
//! `waited/clock.rs`, the held clock's move and its answer, which a wait on its time is held by.

pub(crate) mod clock;

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

use crate::{Open, Seen, Text, Unknown, expect};

/// What a wait answers, once what it names has ended, asked where it waits for that too, a task waits at the seat it names, the task it names changed where it waits for that, or its deadline has passed (§1.3): `ended`, `asked`, `waiting`, `changed`, `not_ended` or `nothing`, with what the waiter sees.
///
/// A wait names a task, a message or a set, and is held until it has
/// ended, or, waiting [`Until::Asked`], until it has ended or has a
/// question open, whoever asked it; or, waiting until it changes, a task
/// its waiter sees, as its holder does for a reply, and is held until a
/// message joins it past those its waiter has, it moves from the position
/// its waiter saw, or it ends, answered `changed`, or `ended` where it
/// ended; or the seat its waiter is, and is held until a task waits there
/// for a holder. What is seen is the task
/// itself, or the seat; for a message, each task it
/// opened that the waiter sees, in the order its send opened them, since a
/// message has no ending of its own (§4.1, §4.7), or the page of them that
/// its `first` and `after` ask for, with the `more` it is read on from where
/// `first` cut it ([`Waited::Paged`]). What is seen of a set is
/// a later version's: [`Seen`] has no word for it here. On the wire it is
/// an object of two keys, `waited`, the answer's name, and `seen`, and of a
/// third, `more`, for a page that was cut. A waiter
/// that sees nothing of what it names, as for an id that names nothing, sees
/// an empty list. A later version may add an answer: this one keeps one it
/// does not know, as an [`Unknown<Waited>`], with what it saw.
///
/// # Examples
///
/// ```
/// use munus_wire::{Position, Seen, TaskSeen, Waited};
///
/// let mut task = TaskSeen::new(Position::Waiting);
/// task.unattended = true;
/// let waited = Waited::NotEnded(vec![Seen::Task(task)]);
/// let line = serde_json::to_string(&waited)?;
/// assert_eq!(line, r#"{"waited":"not_ended","seen":[{"task":{"position":"waiting","unattended":true}}]}"#);
/// assert_eq!(serde_json::from_str::<Waited>(&line)?, waited);
/// assert_eq!(serde_json::to_string(&Waited::Nothing)?, r#"{"waited":"nothing","seen":[]}"#);
/// let waiting = r#"{"waited":"waiting","seen":[{"seat":{"unattended":"1","gated":"0","waiting":["task-1"],"held":[]}}]}"#;
/// assert_eq!(serde_json::from_str::<Waited>(waiting)?.name(), "waiting");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Waited {
    /// What it names has ended: what the waiter sees of it, read at one head.
    Ended(Vec<Seen>),
    /// What it names asks a question and has not ended, where the wait was until it ends or asks:
    /// what the waiter sees of it, read at one head.
    Asked(Vec<Seen>),
    /// A task waits for a holder at the seat it names, the waiter's own: the seat as the waiter
    /// sees it, its `waiting` those tasks, read at one head.
    Waiting(Vec<Seen>),
    /// The task it names changed past what its waiter saw of it, where it waits for that: a message
    /// joined it past those its waiter has, or it reads in another position than the one its
    /// waiter saw, and it has not ended: the task as its waiter, who need not hold it, sees it.
    Changed(Vec<Seen>),
    /// Its deadline passed first: what the waiter sees of it as it stands. Its caller waits again.
    NotEnded(Vec<Seen>),
    /// The waiter sees nothing of it: no fact has the id, or the waiter may see none; one answer for both.
    Nothing,
    /// An answer to a wait on a message whose `seen` its `first` cut, and its `more`, which marks where: [`Waited::name`] and [`Waited::seen`] are that answer's. Only a wait that gives `first` is answered so.
    Paged(Box<Self>, Text),
    /// An answer that this version does not know, by its name, with what it saw.
    Unknown(Unknown<Self>, Vec<Seen>),
}

impl Waited {
    /// Returns the answer's name, as `waited` spells it: `ended`, `asked`, `waiting`, `changed`, `not_ended`, `nothing`, or the name of one this version does not know, as it came.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Waited::Ended(Vec::new()).name(), "ended");
    /// ```
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Ended(_) => "ended",
            Self::Asked(_) => "asked",
            Self::Waiting(_) => "waiting",
            Self::Changed(_) => "changed",
            Self::NotEnded(_) => "not_ended",
            Self::Nothing => "nothing",
            Self::Paged(answer, _) => answer.name(),
            Self::Unknown(name, _) => name.as_str(),
        }
    }

    /// Returns what the waiter sees, which is nothing where it sees nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Waited::Nothing.seen().is_empty());
    /// ```
    #[must_use]
    pub fn seen(&self) -> &[Seen] {
        match self {
            Self::Ended(seen)
            | Self::Asked(seen)
            | Self::Waiting(seen)
            | Self::Changed(seen)
            | Self::NotEnded(seen)
            | Self::Unknown(_, seen) => seen,
            Self::Paged(answer, _) => answer.seen(),
            Self::Nothing => &[],
        }
    }

    /// Returns the `more` of a page that was cut; none of any other answer.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Text, Waited};
    ///
    /// let page = r#"{"waited":"ended","seen":[],"more":"m1"}"#;
    /// let waited: Waited = serde_json::from_str(page)?;
    /// assert_eq!((waited.name(), waited.more().map(Text::as_str)), ("ended", Some("m1")));
    /// assert_eq!(serde_json::to_string(&waited)?, page);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn more(&self) -> Option<&Text> {
        if let Self::Paged(_, more) = self {
            Some(more)
        } else {
            None
        }
    }
}

/// What a wait waits for: what it names to end, or to end or have a question open (§1.3).
/// A wait that names none waits for the end.
///
/// # Examples
///
/// ```
/// use munus_wire::Until;
///
/// assert_eq!(Until::named("asked"), Some(Until::Asked));
/// assert_eq!(Until::Ended.as_str(), "ended");
/// assert_eq!(Until::named("soon"), None);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Until {
    /// Until it has ended.
    #[default]
    Ended,
    /// Until it has ended, or a task of it has a question open, whoever asked it: a message on the
    /// task with a time to reply by, which leaves it `input_required`.
    Asked,
}

impl Until {
    /// Every value, in the order of the sum.
    pub const ALL: &'static [Self] = &[Self::Ended, Self::Asked];

    /// Returns its name, as a wait's `until` spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ended => "ended",
            Self::Asked => "asked",
        }
    }

    /// Returns the value `name` spells; none for a name it has no value of.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        (Self::ALL.iter().copied()).find(|until| until.as_str() == name)
    }
}

/// The name of a wait's answer, as `waited` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum WaitedName {
    /// What it names has ended.
    Ended,
    /// What it names asks a question.
    Asked,
    /// A task waits at the seat it names.
    Waiting,
    /// The task it names changed past what the wait names.
    Changed,
    /// Its deadline passed first.
    NotEnded,
    /// The waiter sees nothing of it.
    Nothing,
}

crate::open::read_open!(WaitedName);

/// What a wait answers, as it travels: read here, then checked. Its schema is the published one, so it carries [`Waited`]'s description.
#[derive(Deserialize, JsonSchema)]
#[schemars(
    rename = "Waited",
    description = "What a wait answers, once what it names has ended, asked where it waits for that too, a task waits at the seat it names, the task it names changed where it waits for that, or its deadline has passed (§1.3): `ended`, `asked`, `waiting`, `changed`, `not_ended` or `nothing`, with what the waiter sees.",
    extend(
        "if" = { "properties": { "waited": { "const": "nothing" } }, "required": ["waited"] },
        "then" = { "properties": { "seen": { "maxItems": 0 } } }
    )
)]
struct WaitedLine {
    /// The answer: `ended`, `asked`, `waiting`, `changed`, `not_ended`, or `nothing`, where the waiter sees nothing of what it names.
    waited: Open<WaitedName>,
    /// What the waiter sees, in order: the task; for a message, each task it opened that the waiter sees, in the order its send opened them, or the page of them that the wait's `first` and `after` ask for; the seat; nothing, for `nothing`.
    #[serde(deserialize_with = "expect::list")]
    seen: Vec<Seen>,
    /// Where `first` cut a list of this answer, an opaque text that marks where each list it cut stopped: read again with it as `after` for the items after it. Left out where no list was cut, and in a wait on a seat.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    more: Option<Text>,
}

expect::own_object!(Waited, checked WaitedLine, "a wait's answer, which is a JSON object");

impl TryFrom<WaitedLine> for Waited {
    type Error = String;

    fn try_from(line: WaitedLine) -> Result<Self, String> {
        let answer = match line.waited {
            Open::Known(WaitedName::Ended) => Ok(Self::Ended(line.seen)),
            Open::Known(WaitedName::Asked) => Ok(Self::Asked(line.seen)),
            Open::Known(WaitedName::Waiting) => Ok(Self::Waiting(line.seen)),
            Open::Known(WaitedName::Changed) => Ok(Self::Changed(line.seen)),
            Open::Known(WaitedName::NotEnded) => Ok(Self::NotEnded(line.seen)),
            Open::Known(WaitedName::Nothing) if line.seen.is_empty() => Ok(Self::Nothing),
            Open::Known(WaitedName::Nothing) => {
                Err("a wait answered `nothing` sees nothing, so its `seen` is empty".to_owned())
            }
            Open::Unknown(name) => {
                Unknown::read(name.as_str().to_owned()).map(|name| Self::Unknown(name, line.seen))
            }
        };
        match line.more {
            Some(more) => answer.map(|answer| Self::Paged(Box::new(answer), more)),
            None => answer,
        }
    }
}

impl JsonSchema for Waited {
    fn schema_name() -> Cow<'static, str> {
        WaitedLine::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        WaitedLine::json_schema(generator)
    }
}

impl Serialize for Waited {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("waited", self.name())?;
        map.serialize_entry("seen", self.seen())?;
        if let Some(more) = self.more() {
            map.serialize_entry("more", more)?;
        }
        map.end()
    }
}
