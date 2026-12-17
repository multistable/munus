// SPDX-License-Identifier: Apache-2.0
//! A task as a scan reads it (`Scanned`): the few fields a read that looks at many tasks to keep a
//! few chooses and orders them by, read straight from the bytes the store holds, without reading
//! the rest of the task into its type.
//!
//! A scan of a seat's tasks reads thousands to keep a page, and the whole reader builds every
//! field of each, through a JSON value, before its type: about 9 µs a task, of which the scan
//! needs a fifth. This reader names every field of the spelling's task, its history and its
//! envelope, and reads those the scan keeps, each small value through the whole reader's own
//! spelling of its type (a party, an ending), and skips the others unread.
//!
//! When it is not sure, the whole reader decides: bytes not in the shape it expects (another
//! spelling, its keys in another order, space where it reads none, cut short, a field it does not
//! name) and a field it reads holding a value it does not expect each go to the whole reader, which
//! answers or refuses as it always did; so a scan never answers less than the whole read would.
//! What it skips it does not check: that is what makes it lean, and a reader that keeps a task
//! reads it whole after. A row of another kind is read whole as such, and answers none.
//!
//! Held to the whole reader (`tests/machine/spell/scanned.rs`): over every task of every
//! spelling's file of values; over every combination of what the kernel's rules of position and
//! attendance read; and over rows of each shape it is not sure of. A field the spelling's task
//! gains makes its lean read unsure on every task, which those tests see, until it is named here.

use kernel::saying::task;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::Seat;
use kernel::shape::task::{Ending, Position, Task};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use super::SPELLING;
use super::spelling::{Spelling, Unread};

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

/// Reads a task as a scan does from the bytes the whole reader (`spell::read_fact`) reads; none where
/// they hold no task.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no fact of a spelled kind, as the whole reader says; and where
/// a task of the current spelling holds a field this reader does not name.
pub fn scanned(bytes: &[u8]) -> Result<Option<Scanned>, Unread> {
    match super::kind(bytes) {
        Some("task") => {}
        Some(_) => {
            super::door::read_row(bytes)?;
            return Ok(None);
        }
        None => return whole(bytes),
    }
    match scan_only(bytes) {
        Some(found) => Ok(Some(found)),
        None => whole(bytes),
    }
}

/// Reads a task as a scan does from the bytes of a task of the current spelling, the lean way
/// alone: none wherever it is not sure, the bytes not in the shape it expects or a field it reads
/// not the value it expects, which [`scanned`] then gives the whole reader. What it skips it does
/// not check. Its tests hold it to the whole reader.
#[must_use]
pub fn scan_only(bytes: &[u8]) -> Option<Scanned> {
    if spelled(bytes) != Some(SPELLING) {
        return None;
    }
    let read: Kept = serde_json::from_slice(bytes).ok()?;
    read.task.scanned()
}

/// Reads a task from `bytes` with the whole reader, as a scan gives it; none where they hold a
/// fact of another kind.
fn whole(bytes: &[u8]) -> Result<Option<Scanned>, Unread> {
    match super::door::read_row(bytes)? {
        super::door::Row::Fact(fact) => Ok(task::of(&fact).map(of_task)),
        super::door::Row::Hands(..) | super::door::Row::Ended(_) => Ok(None),
    }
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

/// A task, by its case, as the spelling writes the kernel's sum, each case with the fields of its
/// own alone: a field of another case makes the read unsure.
#[derive(Deserialize)]
enum Cased {
    /// Gated.
    Gated(GatedFields),
    /// Waiting.
    Waiting(WaitingFields),
    /// Taken.
    Taken(TakenFields),
    /// Working.
    Working(WorkingFields),
    /// Closed.
    Closed(ClosedFields),
}

/// The fields of a task of the case `Gated`, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GatedFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// Its history.
    history: History,
}

/// The fields of a task of the case `Waiting`, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaitingFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// When it was taken on, where it was.
    taken_on: Option<u64>,
    /// Where the plane set it aside, where it did.
    aside: Option<IgnoredAny>,
    /// Its history.
    history: History,
}

/// The fields of a task of the case `Taken`, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct TakenFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// Its custody.
    custody: IgnoredAny,
    /// When it was taken on, where it was.
    taken_on: Option<u64>,
    /// Its history.
    history: History,
}

/// The fields of a task of the case `Working`, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct WorkingFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// Its custody.
    custody: IgnoredAny,
    /// When it was taken on.
    taken_on: u64,
    /// Its history.
    history: History,
}

/// The fields of a task of the case `Closed`, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct ClosedFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// When it ended.
    ended: u64,
    /// How it ended.
    ending: Value,
    /// Where the plane set it aside, where it did.
    aside: Option<IgnoredAny>,
    /// Its history.
    history: History,
}

/// What a scan reads of a task, of whichever case.
struct Fields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Its message.
    message: String,
    /// Its seat.
    to: Value,
    /// When it was taken on, where it was and it is open.
    taken_on: Option<u64>,
    /// When it ended, where it has.
    ended: Option<u64>,
    /// How it ended, where it has.
    ending: Option<Value>,
    /// Its history.
    history: History,
}

/// Returns the fields a scan reads, from the fields every case holds and those of its own.
fn common(
    (id, envelope, message, to, history): (String, Envelope, String, Value, History),
    (taken_on, ended, ending): (Option<u64>, Option<u64>, Option<Value>),
) -> Fields {
    Fields {
        id,
        envelope,
        message,
        to,
        taken_on,
        ended,
        ending,
        history,
    }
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
    /// Returns what a scan reads of the task, its position, whether it is unattended and whether
    /// it is open, as the kernel reads them of its case.
    fn standing(self) -> (Fields, Position, bool, bool) {
        let asked = |fields: &Fields, own: Position| {
            if fields.history.pause.reply.is_some() {
                Position::InputRequired
            } else {
                own
            }
        };
        match self {
            Self::Gated(f) => {
                let fields = common(
                    (f.id, f.envelope, f.message, f.to, f.history),
                    (None, None, None),
                );
                (fields, Position::Gated, false, true)
            }
            Self::Waiting(f) => {
                let aside = f.aside.is_some();
                let fields = common(
                    (f.id, f.envelope, f.message, f.to, f.history),
                    (f.taken_on, None, None),
                );
                let position = if aside {
                    Position::SetAside
                } else {
                    asked(&fields, Position::Waiting)
                };
                let unattended = fields.taken_on.is_none();
                (fields, position, unattended, true)
            }
            Self::Taken(f) => {
                let fields = common(
                    (f.id, f.envelope, f.message, f.to, f.history),
                    (f.taken_on, None, None),
                );
                let position = asked(&fields, Position::Taken);
                let unattended = fields.taken_on.is_none();
                (fields, position, unattended, true)
            }
            Self::Working(f) => {
                let fields = common(
                    (f.id, f.envelope, f.message, f.to, f.history),
                    (Some(f.taken_on), None, None),
                );
                let position = asked(&fields, Position::Working);
                (fields, position, false, true)
            }
            Self::Closed(f) => {
                let fields = common(
                    (f.id, f.envelope, f.message, f.to, f.history),
                    (None, Some(f.ended), Some(f.ending)),
                );
                (fields, Position::Closed, false, false)
            }
        }
    }

    /// Returns the task as a scan reads it, its position and whether it is unattended as the
    /// kernel reads them of its case; none where a field it reads is not as it expects.
    fn scanned(self) -> Option<Scanned> {
        let (fields, position, unattended, open) = self.standing();
        let mut sender = None;
        for (label, party) in &fields.envelope.parties {
            if label == "Creditor" {
                sender = Some(Party::get(party).ok()?);
                break;
            }
        }
        let mut deadline = None;
        for end in &fields.envelope.lifetime.ends {
            if let Some(at) = end.get("Deadline") {
                deadline = deadline.or(Some(Time(at.as_u64()?)));
            }
        }
        Some(Scanned {
            id: Id(fields.id),
            message: Id(fields.message),
            to: Seat::get(&fields.to).ok()?,
            sender,
            position,
            unattended,
            ending: fields.ending.as_ref().map(Ending::get).transpose().ok()?,
            opened: Time(fields.envelope.lifetime.started),
            taken_on: fields.taken_on.filter(|_| open).map(Time),
            ended: fields.ended.map(Time),
            deadline,
            reply_by: (fields.history.pause.reply)
                .filter(|_| open)
                .map(|reply| Time(reply.by)),
            joined: fields.history.joined.into_iter().map(Id).collect(),
        })
    }
}
