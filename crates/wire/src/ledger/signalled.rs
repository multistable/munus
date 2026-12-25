// SPDX-License-Identifier: Apache-2.0
//! What a signal is answered with: what munus kept of it, a pull's turn and the tasks it shows, the position a cursor leaves, or a door or a card as it stands; and what a pull and a read see of a message and of the selection it is to (`signalled/selection.rs`).

mod door;
mod selection;

pub use door::{CardKept, DoorKept};
pub use selection::{Selection, SelectionSeen};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Content, Natural, Text, Unknown, expect};

/// What a signal is answered with, once munus has kept it (§1.3): of a pull, its turn and the tasks it shows; of a cursor, the position munus holds; of a door or a card, what stands.
///
/// On the wire it is an object of one key, `pull`, `cursor`, `door` or `card`, as the signal
/// it answers. There is no answer of nothing: a pull whose turn holds nothing
/// shows an empty list. A later version may answer another signal: this one
/// keeps a key it does not know, as an [`Unknown<Signalled>`], with its value
/// as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{PullKept, Signalled, Text};
///
/// let line = r#"{"pull":{"turn":"u1","shown":[{"task":"t1","message":{"author":"agent/ana","kind":"post"}}]}}"#;
/// let signalled: Signalled = serde_json::from_str(line)?;
/// let Signalled::Pull(kept) = &signalled else {
///     return Err("the answer is a pull's".into());
/// };
/// assert_eq!(kept.shown[0].task.as_str(), "t1");
/// assert_eq!(serde_json::to_string(&signalled)?, line);
/// let nothing_new = Signalled::Pull(PullKept::new(Text::new("u1")?, Vec::new()));
/// assert_eq!(serde_json::to_string(&nothing_new)?, r#"{"pull":{"turn":"u1","shown":[]}}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Signalled {
    /// What a pull kept: its turn, and the tasks it shows (§4.6).
    Pull(PullKept),
    /// What a cursor kept: the position munus holds (§4.6).
    Cursor(CursorKept),
    /// What a door kept: the door as it stands (§8.4).
    Door(DoorKept),
    /// What a card kept: the card as it stands, with its registration (§8.4, §12).
    Card(CardKept),
    /// An answer that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Signalled {
    /// The key of a pull's answer.
    pub const PULL: &'static str = "pull";
    /// The key of a cursor's answer.
    pub const CURSOR: &'static str = "cursor";
    /// The key of a door's answer.
    pub const DOOR: &'static str = "door";
    /// The key of a card's answer.
    pub const CARD: &'static str = "card";
    // jscpd:ignore-start: an answer's keys are a signal's, each list made of its own sum's constants
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[Self::PULL, Self::CURSOR, Self::DOOR, Self::CARD];
    // jscpd:ignore-end
}

crate::open::keyed_sum!(
    Signalled,
    Answers,
    "what a signal is answered with, which is a JSON object of one key",
    "what a signal is answered with holds one key, `pull`, `cursor`, `door` or `card`",
    "What a signal is answered with: an object of one key, `pull`, `cursor`, `door` or `card`, as the signal it answers.",
    [
        Pull(PullKept) = PULL,
        Cursor(CursorKept) = CURSOR,
        Door(DoorKept) = DOOR,
        Card(CardKept) = CARD
    ]
);

/// What a pull kept: the turn it opened or added to, and the tasks this pull shows in it, each once, in the order of the seat's head (§4.6).
///
/// They are every task the turn has fetched, by this pull or one before it,
/// that is still open and held by the runtime that pulled it, whatever its
/// cursor has passed: so the answer to the turn's last pull shows whatever its
/// `attend` may then end, and a pull whose answer was lost shows the same tasks
/// when it is made again, the turn's showing of each counted once. A task that
/// has ended or was given up since is left out, and the list is empty only
/// where the turn holds nothing. What a runtime owes before it attends a turn
/// is said at [`Pull::tasks`](crate::Pull::tasks).
///
/// # Examples
///
/// ```
/// use munus_wire::{MessageSeen, PullKept, Shown, Text};
///
/// let shown = Shown::new(Text::new("t1")?, MessageSeen::new(Text::new("agent/ana")?));
/// let kept = PullKept::new(Text::new("u1")?, vec![shown]);
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"turn":"u1","shown":[{"task":"t1","message":{"author":"agent/ana"}}]}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct PullKept {
    /// The turn, by its name (§4.6).
    pub turn: Text,
    /// The tasks this pull shows, in the order of the seat's head: every one the turn has fetched, by this pull or one before it, that is still open and held by the runtime that pulled it, whatever its cursor has passed. An `attend` of the turn may end any of them: what a runtime owes before it attends is said in a pull's `tasks`.
    pub shown: Vec<Shown>,
}

/// How a pull's answer's fields are read.
#[derive(Deserialize)]
#[serde(remote = "PullKept")]
struct PullKeptFields {
    /// The turn.
    turn: Text,
    /// The tasks shown, from a list.
    #[serde(deserialize_with = "expect::list")]
    shown: Vec<Shown>,
}

expect::own_object!(PullKept, fields PullKeptFields, "what a pull kept, which is a JSON object");

impl PullKept {
    /// Returns what a pull kept in the turn named `turn`, showing `shown`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{PullKept, Text};
    ///
    /// assert!(PullKept::new(Text::new("u1")?, Vec::new()).shown.is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(turn: Text, shown: Vec<Shown>) -> Self {
        Self { turn, shown }
    }
}

/// A task a pull shows, by its id, with its message as the task's receiver may see it (§4.1, §4.6).
///
/// # Examples
///
/// ```
/// use munus_wire::Shown;
///
/// let shown: Shown = serde_json::from_str(r#"{"task":"t1","message":{"author":"agent/ana"}}"#)?;
/// assert_eq!(shown.message.author.as_str(), "agent/ana");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Shown {
    /// The task, by its id.
    pub task: Text,
    /// The message it is the copy of, as its receiver may see it.
    pub message: MessageSeen,
    /// The messages that joined it since, by their ids, in the order they joined, each read by its id; absent where none has. A pull shows a task its runtime holds again, so a runtime that pulls learns here of a reply to its question (§4.3, §4.6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_messages: Vec<Text>,
}

/// How a task shown's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Shown")]
struct ShownFields {
    /// The task.
    task: Text,
    /// Its message.
    message: MessageSeen,
    /// The messages that joined it, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    joined_messages: Vec<Text>,
}

expect::own_object!(Shown, fields ShownFields, "a task shown, which is a JSON object");

impl Shown {
    /// Returns the task `task` shown with `message`, and no message that joined it; a caller adds each that did.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{MessageSeen, Shown, Text};
    ///
    /// let shown = Shown::new(Text::new("t1")?, MessageSeen::new(Text::new("agent/ana")?));
    /// assert_eq!(shown.task.as_str(), "t1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(task: Text, message: MessageSeen) -> Self {
        Self {
            task,
            message,
            joined_messages: Vec::new(),
        }
    }
}

/// What a reader sees of a message: who said it and as which seat, its kind, to whom, about what, its thread and its time, and what it says where its reader reads it at the grade of content (§4.1, §8.3; §13, the read `{message}`).
///
/// Each field but `text` and `context` is one its envelope holds, which every reader that is
/// shown the message reads: its stakeholders always read the envelope, at that
/// grade or at the grade of content. What it says is its `text`: the content
/// its act carried, as the act carried it, which the plane never interprets
/// (§1.2). It is there only for a reader at the grade of content, the
/// message's stakeholders by default, the receiver and the sender (§8.1, step
/// 3). A reader at the grade of existence reads none of these fields: what it
/// reads is [`Seen::Nothing`](crate::Seen::Nothing), as for an id that names
/// nothing.
///
/// Each optional field is absent where the message has none of what it names,
/// or where a munus older than the field wrote it; the latter gives no `id`.
///
/// # Examples
///
/// ```
/// use munus_wire::{Content, MessageSeen, Text};
/// use serde_json::json;
///
/// let mut seen = MessageSeen::new(Text::new("agent/ana")?);
/// seen.kind = Some(Text::new("post")?);
/// seen.text = Some(Content::new(json!("A quote, please.")));
/// seen.id = Some(Text::new("m1")?);
/// assert_eq!(
///     serde_json::to_string(&seen)?,
///     r#"{"author":"agent/ana","kind":"post","text":"A quote, please.","id":"m1"}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct MessageSeen {
    /// The seat it was said as (§4.1).
    pub author: Text,
    /// Its kind: `answer`, `post` or a declared kind's name, where it has one (§4.1, §6.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub kind: Option<Text>,
    /// What it says: the content its act carried, which the plane never interprets, where its reader reads it at the grade of content (§1.2, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Content")]
    pub text: Option<Content>,
    /// The name its author gave the conversation it is of, where it gave one and its reader reads what it says: its author's own word, which munus keeps and never reads, so it is read together with who said it, as two authors may use one name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub context: Option<Text>,
    /// The message, by its id, which a read of it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub id: Option<Text>,
    /// The act that said it, by the id its author's client made before it sent it: its envelope's, read at the grade of the envelope (§1.2, §8.3, §9, clause 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub act: Option<Text>,
    /// The principal that said it, as the seat `author`: its envelope's, read at the grade of the envelope, so a reader shown the message reads it whether or not it reads the `text`, and a reader at the grade of existence does not (§1.1, §1.2, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub principal: Option<Text>,
    /// The seat it is to, where it is to one seat: its envelope's, read at the grade of the envelope (§4.1, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub to: Option<Text>,
    /// The selection it is to, where it is to one: its digest and how many seats it holds, and each seat in its order on a read of the message, never in a turn that shows it; read at the grade of the envelope (§4.7, §8.3; §13, the read `{message}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "SelectionSeen")]
    pub selection: Option<SelectionSeen>,
    /// The fact it is about, by its id, where it is about one, such as the task it answers: its envelope's, read at the grade of the envelope (§4.1, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub about: Option<Text>,
    /// Its thread, by its key: the fact it is about, or itself where it is about none; read at the grade of the envelope (§4.1, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub thread: Option<Text>,
    /// When it was said, in seconds of the ledger's time: its envelope's, read at the grade of the envelope (§1.1, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub at: Option<Natural>,
}

/// How a message seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "MessageSeen")]
struct MessageSeenFields {
    /// The seat it was said as.
    author: Text,
    /// Its kind, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    kind: Option<Text>,
    /// What it says, where its reader reads it at the grade of content.
    #[serde(default, deserialize_with = "expect::present")]
    text: Option<Content>,
    /// The name its author gave its conversation, where its reader reads what it says.
    #[serde(default, deserialize_with = "expect::present")]
    context: Option<Text>,
    /// The message, by its id.
    #[serde(default, deserialize_with = "expect::present")]
    id: Option<Text>,
    /// The act that said it.
    #[serde(default, deserialize_with = "expect::present")]
    act: Option<Text>,
    /// The principal that said it.
    #[serde(default, deserialize_with = "expect::present")]
    principal: Option<Text>,
    /// The seat it is to, where it is to one seat.
    #[serde(default, deserialize_with = "expect::present")]
    to: Option<Text>,
    /// The selection it is to, where it is to one.
    #[serde(default, deserialize_with = "expect::present")]
    selection: Option<SelectionSeen>,
    /// The fact it is about, where it is about one.
    #[serde(default, deserialize_with = "expect::present")]
    about: Option<Text>,
    /// Its thread.
    #[serde(default, deserialize_with = "expect::present")]
    thread: Option<Text>,
    /// When it was said.
    #[serde(default, deserialize_with = "expect::present")]
    at: Option<Natural>,
}

expect::own_object!(MessageSeen, fields MessageSeenFields, "a message seen, which is a JSON object");

impl MessageSeen {
    /// Returns what is seen of a message said as `author`, and nothing more of it; a caller sets each optional field it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{MessageSeen, Text};
    ///
    /// let seen = MessageSeen::new(Text::new("agent/ana")?);
    /// assert!(seen.kind.is_none() && seen.text.is_none() && seen.id.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(author: Text) -> Self {
        Self {
            author,
            kind: None,
            text: None,
            context: None,
            id: None,
            act: None,
            principal: None,
            to: None,
            selection: None,
            about: None,
            thread: None,
            at: None,
        }
    }
}

/// What a cursor kept: the position on the seat's head that munus holds as shown through, for the reporter's registration at that seat, once the cursor is kept (§4.6).
///
/// The furthest position reported is the one held, so a cursor behind it
/// leaves it where it is. Where munus holds none, the answer names none.
///
/// # Examples
///
/// ```
/// use munus_wire::{CursorKept, Natural};
///
/// let kept = CursorKept::new(Some(Natural::from(4)));
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"kept":"4"}"#);
/// assert_eq!(serde_json::to_string(&CursorKept::new(None))?, "{}");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CursorKept {
    /// The position held, on the seat's head, where munus holds one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub kept: Option<Natural>,
}

/// How a cursor's answer's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CursorKept")]
struct CursorKeptFields {
    /// The position held, where munus holds one.
    #[serde(default, deserialize_with = "expect::present")]
    kept: Option<Natural>,
}

expect::own_object!(CursorKept, fields CursorKeptFields, "what a cursor kept, which is a JSON object");

impl CursorKept {
    /// Returns what a cursor kept: the position `kept`, or none.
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
        Self { kept }
    }
}
