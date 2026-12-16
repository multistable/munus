// SPDX-License-Identifier: Apache-2.0
//! A task as a scan reads it (`Scanned`): the few fields a read that looks at many tasks to keep a
//! few chooses and orders them by, read straight from the bytes the store holds, without reading
//! the rest of the task into its type.
//!
//! A scan of a seat's tasks reads thousands to keep a page, and the whole reader builds every
//! field of each, through a JSON value, before its type: about 9 µs a task, of which the scan
//! needs a fifth. This reader names every field of the spelling's task, its history and its
//! envelope, and reads those the scan keeps, each small value through the whole reader's own
//! spelling of its type (a party, an ending), and skips the others unread; so a field the spelling's
//! task gains fails it on every task of the spelling, until it is named here, read or skipped. A
//! task of an earlier spelling is read whole and gives the same fields. Held to the whole reader,
//! field by field, over every task of every spelling's file of values (`tests/machine/spell.rs`).

use kernel::saying::task;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::Seat;
use kernel::shape::task::{Ending, Position, Task};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use super::spelling::{Spelling, Unread};
use super::{SPELLING, read_fact};

/// A task as a scan reads it: what chooses it, where it stands, and when it came there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    /// Its id.
    pub id: Id,
    /// The message that opened it.
    pub message: Id,
    /// The seat it is owed to.
    pub to: Seat,
    /// Its sender, as `kernel::saying::task::sender` names it.
    pub sender: Option<Party>,
    /// Its position, as `kernel::saying::task::position` reads it.
    pub position: Position,
    /// Whether it is unattended, as `kernel::saying::task::unattended` reads it.
    pub unattended: bool,
    /// How it ended, where it has.
    pub ending: Option<Ending>,
    /// When it was opened: its envelope's start.
    pub opened: Time,
    /// When its seat took it on, where it has and it is open.
    pub taken_on: Option<Time>,
    /// When it ended, where it has.
    pub ended: Option<Time>,
    /// Its first deadline, as `kernel::saying::task::deadline` reads it.
    pub deadline: Option<Time>,
    /// When the question open on it is to be replied to by, where one is open.
    pub reply_by: Option<Time>,
    /// The messages that joined it, in the order they did.
    pub joined: Vec<Id>,
}

/// Reads a task as a scan does from the bytes the whole reader ([`read_fact`]) reads; none where
/// they hold no task.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no fact of a spelled kind, as the whole reader says; and where
/// a task of the current spelling holds a field this reader does not name.
pub fn scanned(bytes: &[u8]) -> Result<Option<Scanned>, Unread> {
    if super::kind(bytes) != Some("task") {
        return Ok(None);
    }
    if spelled(bytes) != Some(SPELLING) {
        return Ok(task::of(&read_fact(bytes)?).map(of_task));
    }
    let read: Kept = serde_json::from_slice(bytes)
        .map_err(|error| Unread(format!("a task a scan cannot read: {error}")))?;
    read.task.scanned()
}

/// Returns a task as a scan reads it, from the whole task.
#[must_use]
pub fn of_task(found: &Task) -> Scanned {
    let envelope = task::envelope(found);
    let (taken_on, ended, ending) = match found {
        Task::Waiting(waiting) => (waiting.taken_on, None, None),
        Task::Taken(taken) => (taken.taken_on, None, None),
        Task::Working(working) => (Some(working.taken_on), None, None),
        Task::Gated(_) => (None, None, None),
        Task::Closed(closed) => (None, Some(closed.ended), Some(closed.ending)),
    };
    let history = task::history(found);
    Scanned {
        id: task::id(found).clone(),
        message: task::message(found).clone(),
        to: task::to(found).clone(),
        sender: task::sender(envelope).cloned(),
        position: task::position(found),
        unattended: task::unattended(found),
        ending,
        opened: envelope.lifetime.started,
        taken_on,
        ended,
        deadline: task::deadline(envelope),
        reply_by: (history.pause.reply)
            .filter(|_| task::open(found))
            .map(|reply| reply.by),
        joined: history.joined.clone(),
    }
}

/// The number of the spelling `bytes` are written in, read from their opening alone.
pub(super) fn spelled(bytes: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(bytes.get(..32.min(bytes.len()))?).ok()?;
    let rest = text.strip_prefix("{\"spelling\":")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The bytes of a task of the current spelling, as a scan reads them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    /// The spelling's number.
    #[serde(rename = "spelling")]
    _spelling: IgnoredAny,
    /// The task, by its case.
    task: Cased,
}

/// A task, by its case, as the spelling writes the kernel's sum.
#[derive(Deserialize)]
enum Cased {
    /// Gated.
    Gated(Fields),
    /// Waiting.
    Waiting(Fields),
    /// Taken.
    Taken(Fields),
    /// Working.
    Working(Fields),
    /// Closed.
    Closed(Fields),
}

/// The fields of every case of a task, each named; those a case has not are absent.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Fields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// When it was taken on.
    #[serde(default)]
    taken_on: Option<u64>,
    /// Where the plane set it aside.
    #[serde(default)]
    aside: Option<IgnoredAny>,
    /// Its custody.
    #[serde(default)]
    custody: Option<IgnoredAny>,
    /// When it ended.
    #[serde(default)]
    ended: Option<u64>,
    /// How it ended.
    #[serde(default)]
    ending: Option<Value>,
    /// Its history.
    history: History,
}

/// A task's envelope, each field named, the three a scan keeps read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Envelope {
    /// Skipped.
    kind: IgnoredAny,
    /// Skipped.
    source: IgnoredAny,
    /// Its parties, by their labels.
    parties: Vec<(String, Value)>,
    /// Skipped.
    scope: IgnoredAny,
    /// Skipped.
    about: IgnoredAny,
    /// Skipped.
    audience: IgnoredAny,
    /// Its lifetime.
    lifetime: Lifetime,
    /// Skipped.
    declared: IgnoredAny,
    /// Skipped.
    observed: IgnoredAny,
    /// Skipped.
    evidence: IgnoredAny,
    /// Skipped.
    serves: IgnoredAny,
}

/// An envelope's lifetime, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(super) struct Lifetime {
    /// When it started.
    pub(super) started: u64,
    /// Skipped.
    generation: IgnoredAny,
    /// Its ends, each as the spelling writes it.
    ends: Vec<Value>,
}

/// A task's history, each field named, the two a scan keeps read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct History {
    /// Skipped.
    stamp: IgnoredAny,
    /// Skipped.
    turn: IgnoredAny,
    /// Skipped.
    gated: IgnoredAny,
    /// Skipped.
    formers: IgnoredAny,
    /// Skipped.
    releases: IgnoredAny,
    /// Skipped.
    redrives: IgnoredAny,
    /// Skipped.
    offer: IgnoredAny,
    /// The messages that joined it.
    joined: Vec<String>,
    /// Skipped.
    acts: IgnoredAny,
    /// Its pause, with the question open on it.
    pause: Pause,
    /// Skipped.
    set: IgnoredAny,
    /// Skipped.
    hands: IgnoredAny,
    /// Skipped.
    said: IgnoredAny,
    /// Skipped.
    wakes: IgnoredAny,
    /// Skipped.
    positions: IgnoredAny,
}

/// A task's pause, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Pause {
    /// Skipped.
    length: IgnoredAny,
    /// Skipped.
    taken: IgnoredAny,
    /// The question open on it, where one is.
    reply: Option<Reply>,
    /// Skipped.
    unanswered: IgnoredAny,
}

/// A question open on a task, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Reply {
    /// Skipped.
    since: IgnoredAny,
    /// When it is to be replied to by.
    by: u64,
    /// Skipped.
    asked: IgnoredAny,
}

impl Cased {
    /// Returns the task as a scan reads it, its position and whether it is unattended as the
    /// kernel reads them of its case.
    fn scanned(self) -> Result<Option<Scanned>, Unread> {
        let asked = |fields: &Fields, own: Position| {
            if fields.history.pause.reply.is_some() {
                Position::InputRequired
            } else {
                own
            }
        };
        let (fields, position, unattended, open) = match self {
            Self::Gated(fields) => (fields, Position::Gated, false, true),
            Self::Waiting(fields) => {
                let position = if fields.aside.is_some() {
                    Position::SetAside
                } else {
                    asked(&fields, Position::Waiting)
                };
                let unattended = fields.taken_on.is_none();
                (fields, position, unattended, true)
            }
            Self::Taken(fields) => {
                let position = asked(&fields, Position::Taken);
                let unattended = fields.taken_on.is_none();
                (fields, position, unattended, true)
            }
            Self::Working(fields) => {
                let position = asked(&fields, Position::Working);
                (fields, position, false, true)
            }
            Self::Closed(fields) => (fields, Position::Closed, false, false),
        };
        let mut sender = None;
        for (label, party) in &fields.envelope.parties {
            if label == "Creditor" {
                sender = Some(Party::get(party)?);
                break;
            }
        }
        let deadline = (fields.envelope.lifetime.ends.iter())
            .find_map(|end| end.get("Deadline").and_then(Value::as_u64))
            .map(Time);
        Ok(Some(Scanned {
            id: Id(fields.id),
            message: Id(fields.message),
            to: Seat::get(&fields.to)?,
            sender,
            position,
            unattended,
            ending: fields.ending.as_ref().map(Ending::get).transpose()?,
            opened: Time(fields.envelope.lifetime.started),
            taken_on: fields.taken_on.filter(|_| open).map(Time),
            ended: fields.ended.map(Time),
            deadline,
            reply_by: (fields.history.pause.reply)
                .filter(|_| open)
                .map(|reply| Time(reply.by)),
            joined: fields.history.joined.into_iter().map(Id).collect(),
        }))
    }
}
