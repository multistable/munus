// SPDX-License-Identifier: Apache-2.0
//! The acts (§7), and a gated act in its position (§5), with what it waits for and what it opens
//! at its pass. What each act requires and does is no part of the nouns.

use alloc::vec::Vec;

use crate::shape::ledger::{Budget, Digest, Generation, Id, Name, Time};
use crate::shape::machine::{Reaction, Refusal};
use crate::shape::parties::{Author, Principal};
use crate::shape::saying::{ClosingRule, Rest, SetDefault};
use crate::shape::seats::Seat;
use crate::shape::task::Stamp;

/// **act**: what a party puts to the plane (§12), one of §7's closed set, or a reaction of the
/// plane, one of §8.2's, as an entry names it; what its author stated is the entry's `declared`.
/// A signal is not an act (§4.4), and makes no entry (§1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Act {
    /// Begins a hold or takes a task: `register`, `claim take` and `seat take` are this one act.
    Take,
    /// Offers what its holder holds to a successor.
    Hand,
    /// Says a message, opening a task at each address it is to.
    Send,
    /// Puts a question to an expected set, closed by a line.
    Ask,
    /// Opens a task its author owes, taken on from the start.
    Promise,
    /// Offers a task under a power, or offers again one set aside.
    Assign,
    /// Changes what a task declares.
    Amend,
    /// Ends a hold, or gives a task back, by its holder.
    Release,
    /// Ends a task as refused, by the seat addressed.
    Refuse,
    /// A joined message that also discharges.
    Answer,
    /// Files a report about its author's own work.
    Report,
    /// A runtime's end of a turn, naming it.
    Attend,
    /// Ends a task, by the party it is owed to.
    Cancel,
    /// Ends a hold, a grant or a gated act, by an authority, with its ground.
    Revoke,
    /// Says one message, read by revision.
    Post,
    /// Records an outcome, under the power to witness it.
    Witness,
    /// Confirms a plan of its author's own.
    Apply,
    /// Leaves a subscription.
    Watch,
    /// Changes the rules.
    Rule,
    /// Passes a power or a read grade on.
    Grant,
    /// Opens an enactment of a protocol under a key.
    Open,
    /// Removes content, and leaves the entry.
    Redact,
    /// A reaction of the plane, which enters admission as the plane's act (§2, §8.2).
    Reaction(Reaction),
}

/// A gated act, in its position (§5): recorded as an entry, and not in effect until it passes. It
/// is a fact, under the id the plane made for it (§1.1; §9, clause 3); it takes effect at most
/// once, and never after it expires.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gated {
    /// It waits at its gate.
    Waiting(Waiting),
    /// It passed, and took effect.
    Passed(Passed),
    /// It ended without passing.
    Ended(Ended),
}

/// A gated act that waits at its gate (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Waiting {
    /// The id the plane made for it, by which an approval names it (§9, clause 3).
    pub id: Id,
    /// The id its author's client made for the act (§8.1, step 2).
    pub act: Id,
    /// Its author: the principal, the seat it acted as and the capacity it named, with the
    /// generation of each hold in that chain, which its pass reads again (§1.1).
    pub author: Author,
    /// The act's digest (§9, clause 3).
    pub digest: Digest,
    /// What it waits for.
    pub waits: Waits,
    /// When it expires.
    pub expires: Time,
    /// When it was admitted, from which the repeats guard counts it (§6.7).
    pub admitted: Time,
    /// What it opens at its pass.
    pub opens: Opens,
}

/// A gated act that passed, and took effect (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Passed {
    /// The id the plane made for it.
    pub id: Id,
    /// The id its author's client made for the act.
    pub act: Id,
    /// Its author.
    pub author: Author,
    /// The act's digest.
    pub digest: Digest,
    /// What it waited for.
    pub waits: Waits,
    /// When it would have expired.
    pub expires: Time,
    /// When it was admitted.
    pub admitted: Time,
    /// What it opened at its pass.
    pub opens: Opens,
    /// When it passed.
    pub passed: Time,
}

/// A gated act that ended without passing (§5); its author is told.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The id the plane made for it.
    pub id: Id,
    /// The id its author's client made for the act.
    pub act: Id,
    /// Its author.
    pub author: Author,
    /// The act's digest.
    pub digest: Digest,
    /// What it waited for.
    pub waits: Waits,
    /// When it expires, or expired.
    pub expires: Time,
    /// When it was admitted.
    pub admitted: Time,
    /// What it would have opened at its pass.
    pub opens: Opens,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// What a gated act waits for, as its entry's `waits` writes it (§5): what the text has, and no
/// more.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Waits {
    /// `approval`, or `[approval, <principals>]`: an approval by any one of the witnesses a rule's
    /// gate names, in the order of their names; none where it names none, and the scope's owner
    /// stands in (§6.1).
    Approval(Vec<Principal>),
    /// `[judged, <clause>]`: a judged record over the act, by the judged clause (§6.4).
    Judged(Name),
    /// `{set: <id>}`: the close of a set, by its id, which `--after` named (§4.7).
    Set(Id),
    /// `apply`: its author's own `--apply` of the same digest, which `--plan` waits for.
    Apply,
}

/// What a gated act opens at its pass, as its admission fixed it (§5). Closed: one case for each
/// act that waits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Opens {
    /// A send to one seat: its message and its task, in its author's `send` (§1.1, §4.2).
    Send(Send),
    /// A plan of a send: a task at each address of its selection, in its author's `send` at its
    /// `apply`, decided then as a selection's (§5, §4.7).
    Plan(Plan),
}

/// A gated send, restated here from what it states, since `shape` names no other folder, with what
/// its admission fixed and its pass does not read again: the parent it fixed, the budget it gave
/// and what its task is stamped with (§5, §1.5, §10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Send {
    /// The seat it is to.
    pub to: Seat,
    /// The digest of its content, which the plane compares and never reads.
    pub content: Digest,
    /// Its task's deadline, counted from its admission (§4.2).
    pub deadline: Time,
    /// The parent its admission fixed, among what its turn fetched, where it named one (§10).
    pub parent: Option<Id>,
    /// What its task is stamped with, as its admission stamped it (§1.5, §6.7).
    pub stamp: Stamp,
    /// What it said of its turn, where it said anything, which its pass records (§10).
    pub turn: Option<Turned>,
    /// The budget it gives its task on each meter, each with the task it was drawn on, held while
    /// it waits (§1.5).
    pub budgets: Vec<Budget>,
    /// Whether it owes a wake, decided at its pass: it asked for one, or the card at its address
    /// said arrivals wake it when it was admitted (§8.4, rule 7).
    pub wake: bool,
}

/// A plan of a send, restated here from what it states, since `shape` names no other folder (§5):
/// what its digest covers, that digest and its selection's, and what its making fixed and its pass
/// does not read again: its tasks' deadline counted from its admission, the parent it fixed, what
/// its tasks are stamped with, and what it said of its turn (§1.5, §10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Plan {
    /// What its digest covers.
    pub form: Form,
    /// Its digest, which its author's `apply` names.
    pub digest: Digest,
    /// The digest of its selection, its seats in their order (§4.7).
    pub selection: Digest,
    /// Its tasks' deadline, counted from its admission (§4.2).
    pub deadline: Time,
    /// The parent its making fixed, among what its turn fetched, where it named one (§10).
    pub parent: Option<Id>,
    /// What its tasks are stamped with, as its making stamped them (§1.5, §6.7).
    pub stamp: Stamp,
    /// What it said of its turn, where it said anything, which its pass records (§10).
    pub turn: Option<Turned>,
}

/// What a plan's digest covers (§5): the seat it is made as, its selection, the digest of its
/// content and the epoch it is made against, and what else it states that a selection takes, each
/// part of what it is, so that the same send stating any of them otherwise is another plan. Its
/// addresses, its shape and the caps are decided at its pass, never at its making.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Form {
    /// The seat it is made as.
    pub seat: Seat,
    /// Its seats, in the order stated: one seat's plan is a plan of a selection of that seat.
    pub to: Vec<Seat>,
    /// The digest of its content, which the plane compares and never reads.
    pub content: Digest,
    /// The epoch of its scope's rulebook it is made against (§6.1).
    pub epoch: Generation,
    /// The deadline it stated, where it stated one.
    pub deadline: Option<Time>,
    /// The copies it stated: 1 where it stated none.
    pub copies: u32,
    /// The fact it is about, where it stated one.
    pub about: Option<Id>,
    /// The line its copies would close by as a set, where it stated one (§4.7).
    pub set: Option<Closing>,
    /// The name its author gives the conversation, where it gives one.
    pub context: Option<Name>,
}

/// How a plan's copies would close together as a set (§4.7), restated here from what it states:
/// its line, what the close does to the copies still open, and its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closing {
    /// Its line.
    pub line: ClosingRule,
    /// What the close does to the copies still open.
    pub rest: Rest,
    /// What follows for an act gated after the close.
    pub default: SetDefault,
}

/// What a plan's author's `apply` of its digest finds, as its seat (§5): the plan that seat last
/// made under that digest, by the id the plane made for it, its last value read by that id. A
/// fact no entry names, kept by its seat and its digest; a plan made again under them replaces it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanIndex {
    /// The seat the plan was made as.
    pub seat: Seat,
    /// The plan's digest.
    pub digest: Digest,
    /// The id the plane made for the plan's gated act.
    pub gated: Id,
}

/// What a gated send said of its turn (§10), restated here from what it states.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turned {
    /// It named a turn.
    Turn(Name),
    /// It said `turn: none`.
    None,
}

/// How a gated act ended without passing (§5, §6.4, §4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// The capacity it was made in was no live hold when it was read again at its pass: its entry
    /// states `capacity_gone` (§1.1).
    CapacityGone,
    /// A check failed when it was read again at its pass, stated by its code.
    Refused(Refusal),
    /// It expired.
    Expired,
    /// A `revoke` named it, its author's own included.
    Revoke,
    /// A default of `stop` ended it.
    Stop,
}
