// SPDX-License-Identifier: Apache-2.0
//! The machine (§8): a refusal, the plane's reactions, and what a reader sees.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::ledger::{Amount, Digest, Generation, Id, Name, Outcome, Revision, Time};
use crate::shape::parties::Party;
use crate::shape::rules::Bound;
use crate::shape::seats::{Holder, Seat};
use crate::shape::task::Deferral;

/// What admission returns for an act it did not admit: the code, the rule, and the values that
/// §8.1 asks for where its case has them (§8.1, §13). It makes no entry (§1.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Refusal {
    /// The code.
    pub code: Name,
    /// The rule that refused, where one did.
    pub rule: Option<Name>,
    /// The values its case asks for, one kind of them or none.
    pub values: Values,
}

/// The values a refusal carries beside its code: one kind for each case, or none. §8.1 asks for
/// each, and §13 observes it, but for [`Values::Past`], and for the address, the line and the count
/// a refusal of a send to several addresses names ([`Values::Missed`]'s address, [`Values::Address`],
/// [`Values::Most`] and [`Values::Unattended`]), which the kernel gives beside them. An address
/// is boxed, so that a refusal stays as small as its other values keep it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Values {
    /// None: the refusal's case asks for no values.
    None,
    /// The nearest valid names, where a lookup missed.
    Nearest(Vec<Name>),
    /// The first address of a send whose role the space does not declare, in the order stated,
    /// with the declared roles nearest its role (§3.1, §8.1): its author stated the address.
    Missed {
        /// The address.
        address: Box<Seat>,
        /// The declared roles nearest its role, nearest first; none where none is near.
        nearest: Vec<Name>,
    },
    /// The first address a list names twice: of its addresses named more than once, the one
    /// whose second mention comes first in the order stated (§4.7). Its author stated the list.
    Address(Box<Seat>),
    /// The most addresses one send or `ask` may name, the line on a selection's size the rules in
    /// force hold (§6.7), which its author may read as it reads a rate's or a burst's line (§8.1).
    Most(u32),
    /// Where a send is past the repeats guard: the first of its addresses, in the order stated,
    /// that holds an unattended copy of the same message from the seat it is made as, and how many
    /// of its addresses hold one (§6.7). Each such copy is the seat's own act, which its author may
    /// read (§8.3); no copy from another seat counts.
    Unattended {
        /// The first such address.
        address: Box<Seat>,
        /// How many of the send's addresses hold one, the first among them.
        count: u32,
    },
    /// What the entry recorded under the act's id refers to, where the digest differs.
    Recorded(Id),
    /// What is left of the budget a send would draw on, where its sum is more.
    Left(Amount),
    /// Who holds a full seat's places, each as it holds, where a take finds no place free: a
    /// principal for a registration, the agent's seat its taker acted as for a binding.
    Holders(Vec<Holder>),
    /// The line of §6.7 a message is past, of the guards on messages, which the rules in force
    /// hold, and, for the rate and the burst, from when the guard that refused would admit the
    /// same message, nothing more being said before then; another guard may still refuse it then.
    /// That second rests on what its own principal said, which its author may read (§8.1). A pair's
    /// refusal carries none: its count can hold a gated send to the author's seat that the author
    /// may not read (§8.3). A `repeat` refusal carries no line and no second: it frees on its
    /// addressee's attention, or when its window ends.
    Past {
        /// The line in force.
        line: Bound,
        /// From when the guard that refused admits it, in the ledger's time, for the rate and the
        /// burst; none where no wait does, the message alone counting more than the line allows,
        /// and for a pair.
        until: Option<Time>,
    },
    /// How a plan stopped waiting, where an `apply` finds it no longer waits: `passed`, `expired`,
    /// or the code it ended with at its pass (§5).
    State(Name),
}

/// What an act answers its author: what it opened or holds, and the outcome recorded with it,
/// where one is (§13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// What it opened or holds.
    pub refers: Referred,
    /// The outcome recorded with it: that of a send, for what it opened; none for a take, and
    /// none for several copies, which record none apart.
    pub outcome: Option<Outcome>,
    /// What the plane decided of the wake its send owed, where it owed one (§8.4, rule 7).
    pub wake: Option<Decision>,
    /// For a take of a seat, the incarnation of the hold it began or joined (§3.3); none for any
    /// other act, and for a retry once that hold has ended or started again since.
    pub incarnation: Option<Generation>,
}

/// What a receipt says of the wake a send owed (§8.4, rule 7; §13): decided at its admission, or,
/// for a gated send, at its pass, which the task it opens carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Decision {
    /// To be decided at the gated send's pass.
    AtThePass,
    /// Granted.
    Granted,
    /// Folded: a fold runs at the address, or a call there is outstanding or already due.
    Folded,
    /// Deferred, and why.
    Deferred(Deferral),
}

/// What a receipt refers to, by one id (§4.7, §13): one fact, a message, or a plan's answer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Referred {
    /// One fact: a task, a set, a hold or a gated act.
    One(Id),
    /// A message: the one that joined a task, which a send about the task answers with (§4.3), or
    /// the root of the several copies a send opened with no line (§4.7).
    Message(Id),
    /// A plan, by what its answer holds (§5).
    Plan(Planned),
}

/// What a plan's answer holds (§5): its digest, which its author's `apply` names; how many tasks
/// it would open, one at each address; the epoch it was made against; and its selection's digest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Planned {
    /// Its digest.
    pub digest: Digest,
    /// How many tasks it would open.
    pub count: u32,
    /// The epoch it was made against.
    pub epoch: Generation,
    /// Its selection's digest.
    pub selection: Digest,
}

/// A reaction of the plane, the courier's closed sum (§8.2), one case for each of its words.
/// Each is the plane's own entry, and records when it was due.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reaction {
    /// `hand`: hand a task at a door.
    Hand,
    /// `wake`: wake what runs at a door.
    Wake,
    /// `pass`: let a gated act pass.
    Pass,
    /// `end`: end a fact at its deadline, its lease, its term or the end of its source, or right
    /// after what caused its end (§1.1).
    End,
    /// `close`: close a set whose line is met.
    Close,
    /// `take back`: take a task back.
    TakeBack,
    /// `set aside`: set a task aside, where its lines say so.
    SetAside,
    /// `apply default`: apply a default that was declared in advance.
    ApplyDefault,
    /// `record breach`: record a breach.
    RecordBreach,
    /// `change status`: change a status.
    ChangeStatus,
    /// `reveal`: reveal.
    Reveal,
    /// `overrun`: record an overrun (§1.5).
    Overrun,
    /// `gate`: gate a task at a cap (§6.7).
    Gate,
    /// `unanswered`: tell a custodian that its question went unanswered (§5).
    Unanswered,
    /// `restore`: record a restore (§9, clause 4).
    Restore,
}

/// Each reaction, in the order in which §8.2 lists their words.
pub const REACTIONS: [Reaction; 15] = [
    Reaction::Hand,
    Reaction::Wake,
    Reaction::Pass,
    Reaction::End,
    Reaction::Close,
    Reaction::TakeBack,
    Reaction::SetAside,
    Reaction::ApplyDefault,
    Reaction::RecordBreach,
    Reaction::ChangeStatus,
    Reaction::Reveal,
    Reaction::Overrun,
    Reaction::Gate,
    Reaction::Unanswered,
    Reaction::Restore,
];

impl Reaction {
    /// Returns the reaction's one word in an entry (§8.2).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Wake => "wake",
            Self::Pass => "pass",
            Self::End => "end",
            Self::Close => "close",
            Self::TakeBack => "take back",
            Self::SetAside => "set aside",
            Self::ApplyDefault => "apply default",
            Self::RecordBreach => "record breach",
            Self::ChangeStatus => "change status",
            Self::Reveal => "reveal",
            Self::Overrun => "overrun",
            Self::Gate => "gate",
            Self::Unanswered => "unanswered",
            Self::Restore => "restore",
        }
    }
}

/// **grade**: how much of a fact a reader sees (§8.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grade {
    /// That it exists.
    Existence,
    /// Its envelope.
    Envelope,
    /// Its content.
    Content,
}

/// **audience**: the parties that may see a fact beyond its stakeholders, with a grade and a
/// timing (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Audience {
    /// The parties.
    pub parties: Vec<Party>,
    /// The grade they see it at.
    pub grade: Grade,
    /// As of now, or frozen at a revision.
    pub timing: Timing,
}

/// When an audience sees a fact as of (§12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Timing {
    /// As of now.
    Now,
    /// Frozen at the revision that recorded it.
    Frozen(Revision),
}

/// **subscription**: a standing request to be told of facts that match a filter, within the
/// subscriber's own projection (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subscription {
    /// The subscriber.
    pub subscriber: Seat,
    /// The filter, as it was declared.
    pub filter: String,
}

/// **effector**: an address whose door performs an effect outside the ledger, once, under the
/// id of the task it was sent (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effector(pub Seat);
