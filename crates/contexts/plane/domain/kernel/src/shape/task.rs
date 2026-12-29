// SPDX-License-Identifier: Apache-2.0
//! The task (§4.2 to §4.5): the one record of what is owed about a message, in its position.
//! `input-required` and `set aside` are read off other facts, and are no positions. Whatever its
//! position, a task carries its [`History`]: how it opened and what has happened to it since.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Digest, Generation, Id, Meter, Name, Revision, Time};
use crate::shape::parties::{Principal, Runtime};
use crate::shape::seats::Seat;

/// A task, in its position (§4.5). It ends exactly once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Task {
    /// It waits at a cap of its address (§6.7).
    Gated(Gated),
    /// The plane has it, whether or not the seat had taken it on before.
    Waiting(Waiting),
    /// A holder has it in hand, and nothing is owed yet.
    Taken(Taken),
    /// A holder has it, and the seat has taken it on.
    Working(Working),
    /// It has ended.
    Closed(Closed),
}

/// A task that waits at a cap of its address, and has not started (§6.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gated {
    /// The task's id.
    pub id: Id,
    /// Its envelope: its parties, its deadline, its typed fields as they are owed.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// What it holds whatever its position.
    pub history: Box<History>,
}

/// A task the plane has (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Waiting {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// When the seat took it on, where it did before it returned to the seat (§4.2).
    pub taken_on: Option<Time>,
    /// When the plane set it aside at one of its two lines, where no redrive has offered it
    /// again since (§4.5).
    pub aside: Option<Time>,
    /// What it holds whatever its position.
    pub history: Box<History>,
}

/// A task a holder has in hand, owing nothing yet (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Taken {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// Its custody.
    pub custody: Custody,
    /// When the seat took it on, where it did under an earlier custody: from then attention no
    /// longer completes it (§4.4).
    pub taken_on: Option<Time>,
    /// What it holds whatever its position.
    pub history: Box<History>,
}

/// A task a holder has, which the seat has taken on (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Working {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// Its custody.
    pub custody: Custody,
    /// When the seat took it on.
    pub taken_on: Time,
    /// What it holds whatever its position.
    pub history: Box<History>,
}

/// A task that has ended (§4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closed {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it was owed to.
    pub to: Seat,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
    /// When its seat first took it on, where it had before it ended: what it read as at work said
    /// since then, after it ended as before (§4.4, §4.5).
    pub taken_on: Option<Time>,
    /// When the plane set it aside, where it was set aside when it ended: it reads as set aside
    /// still (§4.5).
    pub aside: Option<Time>,
    /// What it holds whatever its position.
    pub history: Box<History>,
}

/// What a task holds whatever its position (§4.2, §4.5, §10): what it was stamped with and the
/// turn its send named, and what has happened to it since: each former custody, its releases and
/// redrives, the offer an `amend` left, and each act its custodian made on it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct History {
    /// What it was stamped with when it opened.
    pub stamp: Stamp,
    /// The turn its send named; none for a send that said `turn: none` or said nothing (§10).
    pub turn: Option<Name>,
    /// The gated act at whose pass it opened, where it opened at one: its send was recorded
    /// `gated`, which an act's receipt on it answers (§5; §8.1, step 2).
    pub gated: Option<Id>,
    /// Each custody it was under that has ended, in order.
    pub formers: Vec<Former>,
    /// How often it was given back by `release` since it was last offered again (§4.5).
    pub releases: u32,
    /// How often it was offered again after it was set aside (§4.5).
    pub redrives: u32,
    /// The earlier deadline that an `amend` offered and its custodian has not taken (§7).
    pub offer: Option<Time>,
    /// The messages that joined it, an answer among them, in order (§4.3).
    pub joined: Vec<Id>,
    /// Each act its custodian made on it under a registration, which says whether a turn that
    /// fetched it finished (§4.5).
    pub acts: Vec<Acted>,
    /// How its custodian's questions have stopped its clock (§4.3, §5).
    pub pause: Pause,
    /// The set it is a copy under, where its send stated a line: the copy is then owed to the
    /// plane, which holds the set, and its own deadline is never read (§4.7).
    pub set: Option<Id>,
    /// How it stands at doors (§8.4).
    pub hands: Handing,
    /// What its message said, by the digest of its content, kept with the task so that the keys
    /// it is found by never read its message: the content its count in `repeats` is grouped by
    /// (§6.7). None for a task kept before it kept this, whose keys read its message.
    pub said: Option<Digest>,
    /// What the plane decided of the wake each arrival on it owed, in the order they came: its
    /// send's, and each joined message's, where it owed one (§6.7; §8.4, rule 7): what a receipt
    /// on each says again.
    pub wakes: Vec<Arrival>,
    /// What it read as after each step that changed that, in order (§4.5): so the last is what it
    /// reads as. None for a task kept before it kept them, until a step names it. No rule reads
    /// them.
    pub positions: Vec<Noted>,
}

/// A task's position, a view (§4.5): its own position, or one of the two that are read off
/// other facts in place of `waiting`, `taken` or `working`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Position {
    /// It waits at a cap of its address.
    Gated,
    /// The plane has it.
    Waiting,
    /// A holder has it in hand, and nothing is owed yet.
    Taken,
    /// A holder has it, and the seat has taken it on.
    Working,
    /// A question on it is open.
    InputRequired,
    /// The plane took it back at one of its two lines.
    SetAside,
    /// It has ended.
    Closed,
}

/// What a task read as after a step that changed that (§4.5): its position, at the revision of the
/// step's act, or of its last entry where the step is the plane's alone. A read sees a step whole,
/// so any revision of it tells a read alike; the act's is the one a message the act makes is said
/// at. So a message and the change its step made share one revision: an answer's step ends with the
/// plane's `end`, and noted there the answer and the close would stand apart, as a state between
/// them that no read ever saw, still open with the answer as its last word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Noted {
    /// The revision of the step's act, or of its last entry.
    pub at: Revision,
    /// What the task read as after the step.
    pub position: Position,
}

/// What arrived on a task and owed its address a wake, and what the plane decided of the wake
/// (§4.3; §8.4, rule 7): the send that opened the task, or a message that joined it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Arrival {
    /// What arrived, which names its wake: the task a send opened, or the message that joined it.
    pub of: Id,
    /// What was decided of its wake.
    pub wake: Wake,
}

/// What the plane decided of a wake a send owed its address (§6.7; §8.4, rule 7): a send owes one
/// where it asks for one, or where the card at its address says arrivals wake it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Wake {
    /// Granted and still owed, as a store kept it before an address kept what is owed at it: nothing
    /// writes it now.
    Granted(Granted),
    /// Granted: what is owed of it is kept by its address (`shape::seats::wakes::Wakes`).
    Ended,
    /// Folded: a fold ran at the address as it was asked, or a call there was outstanding or already
    /// due.
    Folded,
    /// Deferred, and why.
    Deferred(Deferral),
}

/// Why a wake was deferred (§8.4, rule 7). The spend on wakes is not yet a reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Deferral {
    /// The address's wakes of a day, with it, are past the line on wakes.
    Guard,
    /// Its sender's wakes at the address in a day, with it, are past the sender's share.
    Share,
    /// The card at the address says what runs there may not be woken.
    Card,
}

/// A granted wake still owed (§8.4, rule 7): when it was granted, when its fold ends, and what is
/// owed of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Granted {
    /// When it was granted, which its fold is counted from.
    pub at: Time,
    /// When its fold ends: the grant, and the line on the fold in force then.
    pub ends: Time,
    /// What is owed of it: its address and its calls.
    pub owed: Owed,
}

/// What is owed of a granted wake (§8.4, rule 7): the address it wakes, how often the plane has
/// called it, and when it calls it next, where a door serves its address; none while none does.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owed {
    /// The address it wakes: the seat what owed it came to, at whose door it is called.
    pub to: Seat,
    /// How often it has been called.
    pub calls: u32,
    /// When it is next called.
    pub next: Option<Time>,
}

/// How a task stands at doors (§8.4): how often the plane handed it to each door's registrant,
/// which counts towards neither of its lines (rule 2), and, while it waits at its seat, when the
/// courier next hands it: from its opening where a door served its seat, again when a hand's wait
/// ran out, by rule 9, and never while a hand of it is outstanding (§8.2, step 10). While it is
/// gated at a cap, the same time says when the courier next looks for room for it: at once, where a
/// step that freed a place at its seat woke it, and never while it sleeps (§8.2, step 7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Handing {
    /// Each registrant it was handed to, once, in the order of their names, with how often.
    pub counts: Vec<(Principal, u32)>,
    /// When the courier next hands it, where it does; while it is gated, when the courier next
    /// looks for room for it.
    pub next: Option<Time>,
    /// The place of its holder's take, while that holder has it: what a pull fetched at or after it
    /// was fetched under that custody (§4.5), and it is the order in which the plane takes back what
    /// a holder took at a door and never fetched (§8.2, step 9). None for a task taken by an act
    /// before the plane kept that place.
    pub taken: Option<crate::shape::ledger::Bookmark>,
}

/// How a task's clock stops for its custodian's questions: one pause exists, and no general one
/// (§4.3, §5). Every pause of a task, taken together, stays within the task's own length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pause {
    /// The task's own length, from its opening to its deadline as first set.
    pub length: Time,
    /// How long the pauses that have ended stopped its clock, taken together.
    pub taken: Time,
    /// The question that stops it now, where one is open.
    pub reply: Option<Reply>,
    /// How many of its questions went unanswered, by which the plane counts its next `unanswered`
    /// on the task (§8.2).
    pub unanswered: u32,
}

/// An open question on a task: since when its clock has stopped, the time to reply by, past which
/// it runs again (§4.3), and which question stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reply {
    /// When the pause began; a later question keeps it.
    pub since: Time,
    /// The time to reply by, held within the task's own length.
    pub by: Time,
    /// The revision of the question that stands, the latest asked: the clocks that run again in
    /// one pass do so in the order their questions were asked (§8.2, step 3).
    pub asked: Revision,
}

/// What a task is stamped with when it opens (§1.5, §6.7, §10), so that neither is a walk of
/// questions: its depth in the chain of parents, and on each meter the task that carries the
/// nearest budget at or above its parent.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Stamp {
    /// Its depth: 1 for a task with no parent, one more than its parent's otherwise.
    pub depth: u32,
    /// On each meter, the task that carries the nearest budget at or above its parent.
    pub nearest: Vec<(Meter, Id)>,
}

/// An act a custodian made on a task, by the registration and incarnation it was made under, and
/// its place in the order (§4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Acted {
    /// The registration.
    pub registration: Id,
    /// Its incarnation.
    pub incarnation: Generation,
    /// The revision of the act's entry.
    pub revision: Revision,
    /// When it was made.
    pub time: Time,
}

/// A custody of a task that has ended, and how it changed (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Former {
    /// The custody.
    pub custody: Custody,
    /// When it ended.
    pub ended: Time,
    /// How it changed.
    pub changed: Changed,
}

/// How a custody of a task ended: custody changes in these ways and no others, but by a take,
/// which begins one (§4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Changed {
    /// Its custodian's `release` returned the task to its seat.
    Released,
    /// A successor took the task that its custodian offered by `transfer`.
    Transferred,
    /// The hold it was taken under ended, or a `revoke` returned the task (§3.3, rule 5).
    Returned,
    /// The plane took the task back.
    TakenBack,
    /// The task ended.
    Ended,
}

/// Custody of a task: who holds it, under which hold, and its milestones (§3.1, §4.4, §4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Custody {
    /// The custodian.
    pub custodian: Custodian,
    /// The hold it was taken under, which is the custody's source (§3.3, rule 5).
    pub source: Id,
    /// The first time the task was handed, taken and shown under this custody.
    pub milestones: Milestones,
}

/// Who holds custody of a task, other than the plane (§3.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Custodian {
    /// At an agent's seat, the runtime that took it, at its incarnation, under the seat.
    Runtime(Runtime),
    /// At a seat that parties hold, the agent's seat of the holder that took it, with the
    /// principal that took it, which one copy each counts (§4.7).
    Seat {
        /// The agent's seat that holds the seat the task is at.
        seat: Seat,
        /// The principal that took it.
        principal: Principal,
    },
}

/// The first time a task was handed, taken and shown under one custody; none reads
/// `unknown` (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Milestones {
    /// Handed.
    pub handed: Option<Time>,
    /// Taken.
    pub taken: Option<Time>,
    /// Shown.
    pub shown: Option<Time>,
}

/// How a task ended (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// By its custodian.
    Completed(By),
    /// By the seat addressed, with a reason of one class.
    Refused(Reason),
    /// By the party it is owed to, or a party with the power; or by its set's close.
    Canceled(Canceled),
    /// By the clock: its deadline passed.
    Expired,
}

/// What canceled a task (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Canceled {
    /// The party it is owed to, or a party with the power: no detail.
    Party,
    /// Its set's close: the detail `at the close`.
    Close,
}

/// What completed a task (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    /// `attend`: a turn that showed it ran to its end.
    Attention,
    /// An `answer`.
    Answer,
    /// A `report` of kind `completion`.
    Report,
}

/// The class of a refusal's reason, given by the seat addressed (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// Declined.
    Declined,
    /// Failed.
    Failed,
    /// Gone.
    Gone,
}
