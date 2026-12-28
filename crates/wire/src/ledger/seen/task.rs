// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a task: its id where a wait on a message lists it, where it stands, how it ended, who it is between, its times, each custody it has had, and the messages that opened it, joined it and ended it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CustodySeen, Detail, Ending, Natural, Open, Position, Text, expect};

/// What a reader sees of a task: its id where a wait on a message lists it, its position, how it ended, whether it is unattended, its two seats, its times, each custody it has had, and its messages by their ids (§4.5; §13, the read `{task}`). A task ended `refused` whose last custody ended `ended` was refused by that custody's holder. Otherwise no holder refused it: it was refused at its doors (§8.4, rule 2).
///
/// Every field is read at the grade of the envelope, so each reader that sees
/// the task sees them all, and one that does not sees [`Seen::Nothing`](crate::Seen::Nothing).
/// Each optional field is absent where the task has none of what it names, or
/// where a munus older than the field wrote it; the latter gives no `message`.
///
/// A task that has ended gives its `answer` only where an answer ended it,
/// which its `detail` says. One that ended in any other way has none, and its
/// `ending` and `detail` say which: a report, or a turn's attention, completed
/// it and said nothing back, or it was refused, canceled or expired. What the
/// answer says is read with the message's id, as [`MessageSeen`](crate::MessageSeen).
///
/// # Examples
///
/// ```
/// use munus_wire::{Detail, Ending, Open, Position, TaskSeen};
///
/// let line = r#"{"position":"closed","ending":"completed","detail":"answer","unattended":false,"message":"m1","joined_messages":["m2"],"answer":"m2"}"#;
/// let seen: TaskSeen = serde_json::from_str(line)?;
/// assert_eq!(seen.ending, Some(Open::Known(Ending::Completed)));
/// assert_eq!(seen.detail, Some(Open::Known(Detail::Answer)));
/// assert_eq!(seen.answer.as_ref().map(|answer| answer.as_str()), Some("m2"));
/// assert_eq!(serde_json::to_string(&seen)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct TaskSeen {
    /// The task, by its id, where a wait on a message lists it; absent where its reader named it (§1.3; §13, the read `{task}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub id: Option<Text>,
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
    /// The message it is the copy of, by its id (§4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub message: Option<Text>,
    /// The messages that joined it, by their ids, in the order they joined, its answer among them; absent where none has. How many there are, `joined` of §13's read `{task}`, is this list's length (§4.3, §13).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_messages: Vec<Text>,
    /// The message that ended it, by its id, where an answer did: `detail` then reads `answer`, and a task that ended in another way has none (§4.3, §4.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub answer: Option<Text>,
    /// The seat that sent it, to which it is owed, where a seat did (§4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub from: Option<Text>,
    /// The seat it is addressed to (§4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub to: Option<Text>,
    /// When it was opened, in seconds of the ledger's time (§1.1, §4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub opened_at: Option<Natural>,
    /// When it ended, in seconds of the ledger's time, where it has ended (§1.1, §4.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub ended_at: Option<Natural>,
    /// When it expires if it has not ended, in seconds of the ledger's time (§4.5, §5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub deadline: Option<Natural>,
    /// By when its open question is to be replied to, in seconds of the ledger's time, while one stops its clock: its custodian asked it of the seat that sent the task, and the clock runs again at that time, or once that seat says something about the task (§4.3, §5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub reply_by: Option<Natural>,
    /// When its seat took it on, in seconds of the ledger's time, where it has and the task is open (§4.2, §4.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub taken_on_at: Option<Natural>,
    /// Each custody the task has had, oldest first: the seat that held it and when it was taken; when it was handed, where a door's reply took it; when it was first shown, where a pull under it fetched the task; and how and when it ended, where it has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custodies: Vec<CustodySeen>,
}

/// How a task seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "TaskSeen")]
struct TaskSeenFields {
    /// The task, where a wait on a message lists it.
    #[serde(default, deserialize_with = "expect::present")]
    id: Option<Text>,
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
    /// The message it is the copy of.
    #[serde(default, deserialize_with = "expect::present")]
    message: Option<Text>,
    /// The messages that joined it, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    joined_messages: Vec<Text>,
    /// The message that ended it, where an answer did.
    #[serde(default, deserialize_with = "expect::present")]
    answer: Option<Text>,
    /// The seat that sent it.
    #[serde(default, deserialize_with = "expect::present")]
    from: Option<Text>,
    /// The seat it is addressed to.
    #[serde(default, deserialize_with = "expect::present")]
    to: Option<Text>,
    /// When it was opened.
    #[serde(default, deserialize_with = "expect::present")]
    opened_at: Option<Natural>,
    /// When it ended, where it has ended.
    #[serde(default, deserialize_with = "expect::present")]
    ended_at: Option<Natural>,
    /// When it expires.
    #[serde(default, deserialize_with = "expect::present")]
    deadline: Option<Natural>,
    /// By when its open question is to be replied to, where one is open.
    #[serde(default, deserialize_with = "expect::present")]
    reply_by: Option<Natural>,
    /// When its seat took it on, where it has.
    #[serde(default, deserialize_with = "expect::present")]
    taken_on_at: Option<Natural>,
    /// Each custody it has had, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    custodies: Vec<CustodySeen>,
}

expect::own_object!(TaskSeen, fields TaskSeenFields, "a task seen, which is a JSON object");

impl TaskSeen {
    /// Returns what is seen of an open task at `position` that is not unattended, and nothing more of it; a caller sets [`TaskSeen::unattended`] where it is, and each optional field it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Position, TaskSeen};
    ///
    /// let mut seen = TaskSeen::new(Position::Waiting);
    /// seen.unattended = true;
    /// assert!(seen.ending.is_none() && seen.detail.is_none() && seen.answer.is_none());
    /// assert_eq!(serde_json::to_string(&seen)?, r#"{"position":"waiting","unattended":true}"#);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn new(position: Position) -> Self {
        Self {
            id: None,
            position: Open::Known(position),
            ending: None,
            detail: None,
            unattended: false,
            message: None,
            joined_messages: Vec::new(),
            answer: None,
            from: None,
            to: None,
            opened_at: None,
            ended_at: None,
            deadline: None,
            reply_by: None,
            taken_on_at: None,
            custodies: Vec::new(),
        }
    }
}
