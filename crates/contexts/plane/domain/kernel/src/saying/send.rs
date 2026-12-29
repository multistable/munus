// SPDX-License-Identifier: Apache-2.0
//! A send (§4.1, §4.2, §4.6, §4.7, §10): what it states, to one seat or to a selection, and what it
//! opens; and the message any act leaves, about a fact or about nothing. A send about an open task
//! by one of its two parties to the other opens nothing: it joins the task (`saying::joined`). A
//! send to a selection opens a task at each of its seats, and its message is to the selection
//! (`saying::selection`).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::saying::parent::Said;
use crate::shape::ask::Fault;
use crate::shape::envelope::{About, Declared, End, Envelope, Kind, Label, Lifetime, Source};
use crate::shape::ledger::{Amount, Budget, Digest, Fact, Generation, Id, Meter, Name, Time};
use crate::shape::machine::{Audience, Grade, Timing};
use crate::shape::parties::{Author, Party};
use crate::shape::rules::Scope;
use crate::shape::saying::{ClosingRule, Message, Rest, SetDefault};
use crate::shape::seats::Seat;
use crate::shape::task::{Gated, History, Pause, Stamp, Task, Waiting};
use crate::shape::turn::{Item, Served};

/// A `send` (§4.2, §4.7, §7, §10): its address or its selection, the digest of its content, which
/// the plane compares and never reads, the deadline its author stated, the budget it gives each of
/// its tasks on each meter (§1.5), what it said of its turn and the parent it named, the time its
/// author stated as its expiry, should it wait at a gate (§5), what it is about, the name its author
/// gives its conversation, a time to
/// reply by (§4.3), how many copies its address is given, the line its copies close as a set by
/// (§4.7), whether it asks for a wake (§8.4, rule 7), and whether it is a plan (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Send {
    /// Whom it is to: one seat, or a selection.
    pub to: Addressed,
    /// The digest of its content.
    pub content: Digest,
    /// The deadline its author stated, where it stated one.
    pub deadline: Option<Time>,
    /// The time its author stated as its expiry, where it stated one: when it expires, should a
    /// rule gate it (§5).
    pub expires: Option<Time>,
    /// The amount it gives its task on each meter it names, in the order it names them.
    pub budget: Vec<(Meter, Amount)>,
    /// What it said of its turn, where it said anything (§10).
    pub turn: Option<Said>,
    /// The parent it named among what its turn fetched, where it named one (§10).
    pub parent: Option<Id>,
    /// What it is about, where it is about a fact: a message about a fact is in that fact's
    /// thread, and one about nothing starts its own (§4.1).
    pub about: Option<Topic>,
    /// The name its author gives the conversation the send is of, where it gives one: its author's
    /// own word, kept in the act's entry and read with what the message says, which no rule reads
    /// and nothing is found by. A message about a fact is in that fact's thread.
    pub context: Option<Name>,
    /// The time to reply by it names, where it names one: a custodian's joined message that names
    /// one is a question (§4.3).
    pub reply_by: Option<Time>,
    /// How many tasks its address is given, 1 by default: above 1, that many copies at the seat
    /// (§4.7).
    pub copies: u32,
    /// How its copies close together as a set, where it states a line (§4.7); without one, each
    /// copy ends by itself.
    pub set: Option<Closing>,
    /// Whether it asks for a wake at its address (§8.4, rule 7).
    pub wake: bool,
    /// Whether it is a plan, `--plan`: recorded gated, changing nothing, until its author's own
    /// `apply` of the same digest passes it (§5).
    pub plan: bool,
}

/// What a send is about (§4.1, §4.3), and what its author holds it to: the send is refused where the
/// fact, or what the send would do, is another than it says.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Topic {
    /// The fact an id names, as the text names it, by its id alone: a task, a set or a message,
    /// whichever it is.
    Fact(Id),
    /// A task: the id of any other fact is the id of no task.
    Task(Id),
    /// A message: the id of any other fact is the id of no message.
    Message(Id),
    /// A task it only joins: where it would open a task of its own, it is refused.
    Joins(Id),
}

impl Topic {
    /// Returns the id of the fact it names.
    #[must_use]
    pub const fn id(&self) -> &Id {
        match self {
            Self::Fact(id) | Self::Task(id) | Self::Message(id) | Self::Joins(id) => id,
        }
    }
}

/// Whom a send is to (§4.7): one seat, which is one address, or a selection, an explicit list of
/// seats applied as exactly that list.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Addressed {
    /// One seat.
    Seat(Seat),
    /// A selection: each seat in the order stated.
    Selection(Vec<Seat>),
}

/// Returns each address a send names, in its order: its one seat, or each seat of its selection
/// (§4.7).
#[must_use]
pub fn addresses(to: &Addressed) -> &[Seat] {
    match to {
        Addressed::Seat(seat) => core::slice::from_ref(seat),
        Addressed::Selection(seats) => seats,
    }
}

/// Returns how many tasks a send opens: its copies at each address it names, so its copies at its
/// one seat, and one at each address of a selection (§4.7).
#[must_use]
pub fn tasks(send: &Send) -> u32 {
    let addresses = u32::try_from(addresses(&send.to).len()).unwrap_or(u32::MAX);
    addresses.saturating_mul(send.copies)
}

/// How a send's copies close together as a set (§4.7): its line, what the close does to the copies
/// still open, and its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closing {
    /// Its line.
    pub line: ClosingRule,
    /// What the close does to the copies still open: `cancel` by default.
    pub rest: Rest,
    /// What follows for an act gated after the close where the set ends `refused` or `expired`:
    /// `stop` by default.
    pub default: SetDefault,
}

/// A task's deadline where its sender and its kind state none: fourteen days (§4.2).
pub const DEADLINE: Time = Time(14 * 24 * 60 * 60);

/// What a send to one seat opens (§4.1, §4.2, §4.6): the message, its task waiting at the
/// address, and the `task` served to the address's head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    /// The message.
    pub message: Message,
    /// Its task.
    pub task: Task,
    /// What it serves to the address's head.
    pub served: Served,
}

/// Who and what a send is: the act's id and author, the seat it is made as, the ids the plane
/// makes for its message and its task, the budgets its task carries, each stamped with the task
/// it was drawn on, its parent, and what its task is stamped with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The act's id.
    pub act: Id,
    /// Its author.
    pub author: Author,
    /// The seat it is made as: the task's sender.
    pub sender: Seat,
    /// The message's id.
    pub message: Id,
    /// The task's id.
    pub task: Id,
    /// The budget its task carries on each meter, with the task it was drawn on (§1.5).
    pub budgets: Vec<Budget>,
    /// Its parent: the task its turn fetched, where it has one (§10).
    pub parent: Option<Id>,
    /// What its task is stamped with (§1.5, §6.7).
    pub stamp: Stamp,
    /// The set its copies close as, where it states a line: each copy is then owed to the plane
    /// (§4.7).
    pub set: Option<Id>,
}

/// Who leaves a message, and about what (§4.1): the act and its author, the seat it is said as,
/// the party it is to, and the fact it is about, where it is about one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saying<'a> {
    /// The act's id.
    pub act: &'a Id,
    /// Its author.
    pub author: &'a Author,
    /// The seat it is said as.
    pub from: &'a Seat,
    /// The seat it is to.
    pub to: &'a Seat,
    /// The fact it is about, where it is about one.
    pub about: Option<&'a Id>,
}

/// Returns the envelope of what `saying` makes at `now`, of `kind`, with `ends` (§1.2, §8.1, step
/// 3): its stakeholders are the seat it is said as, owed, and the seat it is to, owing; nobody else
/// sees it, at no grade beyond theirs; it moves the fact it is about, where it is about one.
#[must_use]
pub fn envelope(saying: &Saying<'_>, kind: Kind, ends: Vec<End>, now: Time) -> Envelope {
    Envelope {
        kind,
        source: Source {
            act: saying.act.clone(),
            author: saying.author.clone(),
            behalf: None,
            parent: None,
            epochs: Vec::new(),
        },
        parties: vec![
            (Label::Creditor, Party::Seat(saying.from.clone())),
            (Label::Debtor, Party::Seat(saying.to.clone())),
        ],
        scope: Scope::Space(saying.to.space.clone()),
        about: saying.about.map(|fact| About {
            fact: fact.clone(),
            generation: None,
            digest: None,
        }),
        audience: Audience {
            parties: Vec::new(),
            grade: Grade::Content,
            timing: Timing::Now,
        },
        lifetime: Lifetime {
            started: now,
            generation: Generation(1),
            ends,
        },
        declared: Declared::default(),
        observed: Vec::new(),
        evidence: Vec::new(),
        serves: None,
    }
}

/// Returns the message `saying` leaves under the id `id` at `now`, of `kind`, with the digest of
/// `content` (§4.1): written once, in the thread of the fact it is about, or starting one of its
/// own.
#[must_use]
pub fn message(
    saying: &Saying<'_>,
    id: Id,
    kind: Option<Name>,
    content: Digest,
    now: Time,
) -> Message {
    let thread = Name(saying.about.unwrap_or(&id).0.clone());
    Message {
        envelope: envelope(saying, Kind::Message(kind), Vec::new(), now),
        to: Party::Seat(saying.to.clone()),
        thread,
        synopsis: None,
        content,
        id,
    }
}

/// Returns what `send`, made as `by` says, opens at `now` at its first address `at`: one message,
/// to that address, in the thread of the fact it is about, or starting one of its own (§4.1); and
/// one task, the address's copy, about the same fact, waiting with the plane, its deadline the
/// sender's or else [`DEADLINE`] from now, which fixes its own length (§4.2, §4.3), served to the
/// address's head as a `task` (§4.6), carrying the budgets the send gives it, as admission stamped
/// them (§1.5), under its parent, with its stamp and the turn its send named (§10). The message of
/// a send to a selection is to the selection (`saying::selection::addressed`).
#[must_use]
pub fn opened(send: &Send, at: &Seat, by: Sent, now: Time) -> Opened {
    let deadline = send
        .deadline
        .unwrap_or(Time(now.0.saturating_add(DEADLINE.0)));
    let saying = Saying {
        act: &by.act,
        author: &by.author,
        from: &by.sender,
        to: at,
        about: send.about.as_ref().map(Topic::id),
    };
    let message = message(&saying, by.message.clone(), None, send.content.clone(), now);
    let mut owed = envelope(
        &saying,
        Kind::Task(None),
        vec![End::Deadline(deadline)],
        now,
    );
    owed.declared.budgets = by.budgets;
    owed.source.parent = by.parent;
    let turn = match &send.turn {
        Some(Said::Turn(turn)) => Some(turn.clone()),
        Some(Said::None) | None => None,
    };
    let task = Task::Waiting(Waiting {
        id: by.task.clone(),
        envelope: owed,
        message: by.message,
        to: at.clone(),
        taken_on: None,
        aside: None,
        history: Box::new(History {
            stamp: by.stamp,
            turn,
            positions: Vec::new(),
            pause: Pause {
                length: Time(deadline.0.saturating_sub(now.0)),
                ..Pause::default()
            },
            set: by.set,
            said: Some(send.content.clone()),
            ..History::default()
        }),
    });
    Opened {
        message,
        task,
        served: Served {
            seat: at.clone(),
            word: Item::Task,
            fact: by.task,
        },
    }
}

/// Returns the message a fact is, where it is one.
#[must_use]
pub const fn message_of(fact: &Fact) -> Option<&Message> {
    match fact {
        Fact::Message(found) => Some(found),
        // jscpd:ignore-start: the closed sum of facts, matched in full so that a kind added later
        // stops the build here
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
        // jscpd:ignore-end
    }
}

/// Returns `task`, opened waiting, as one that waits at a cap of its address instead and has not
/// started (§4.5, §6.7): what it holds is its own, and it is served to nobody until it starts. It
/// sleeps, never due before its deadline until a step frees a place at its address (`rules::room`):
/// its address, or its principal's share, has none at its opening.
///
/// # Errors
///
/// A [`Fault`] for a task that does not wait, which only a send just opened is.
pub fn gated(task: Task) -> Result<Task, Fault> {
    match task {
        Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on: None,
            aside: None,
            mut history,
        }) => Ok(Task::Gated(Gated {
            id,
            envelope,
            message,
            to,
            history: {
                history.hands.next = None;
                history
            },
        })),
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {
            Err(Fault("a task gated at a cap that was not just opened"))
        }
    }
}

/// Returns `task`, gated at a cap of its address, started: it waits at its seat with the plane, as
/// a send opens one, what it holds its own (§6.7; §8.2, step 7), the time it was woken at no
/// longer its own.
///
/// # Errors
///
/// A [`Fault`] for a task that is not gated, which alone starts.
pub fn started(task: Task) -> Result<Task, Fault> {
    match task {
        Task::Gated(Gated {
            id,
            envelope,
            message,
            to,
            mut history,
        }) => Ok(Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on: None,
            aside: None,
            history: {
                history.hands.next = None;
                history
            },
        })),
        Task::Waiting(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {
            Err(Fault("a task started at the courier that was not gated"))
        }
    }
}
