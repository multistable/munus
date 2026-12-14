// SPDX-License-Identifier: Apache-2.0
//! A fact's envelope (§1.2): what the plane reads of every fact, of every family. Where a fact
//! stands is its kind's own position, such as a task's or a hold's, which carries the
//! envelope; the envelope's `observed` holds what was recorded about it.

use alloc::vec::Vec;

use crate::shape::ledger::{Budget, Digest, Generation, Id, Name, Time};
use crate::shape::machine::Audience;
use crate::shape::parties::{Author, Party, Principal};
use crate::shape::rules::{Epoch, Scope};
use crate::shape::seats::{Lease, Seat};

/// The envelope of a fact (§1.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Envelope {
    /// Its kind.
    pub kind: Kind,
    /// The entry that made it, stamped by the plane.
    pub source: Source,
    /// The parties it names, each under its label: its stakeholders.
    pub parties: Vec<(Label, Party)>,
    /// Where it applies.
    pub scope: Scope,
    /// The fact it moves, answers or observes, where it has one.
    pub about: Option<About>,
    /// Who else may see it.
    pub audience: Audience,
    /// When it is in effect, and its ends.
    pub lifetime: Lifetime,
    /// What its author's act stated.
    pub declared: Declared,
    /// What the plane or a witness recorded about it.
    pub observed: Vec<Recorded>,
    /// What it relies on, by reference.
    pub evidence: Vec<Id>,
    /// The objective or rule it exists for.
    pub serves: Option<Id>,
}

/// A fact's kind, one of a closed sum by family (§1.2). The names inside a kind are the
/// adopter's declared names (§6.6).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Standing: a scope.
    Scope,
    /// Standing: a seat.
    Seat,
    /// Standing: a registration.
    Registration,
    /// Standing: a binding.
    Binding,
    /// Standing: a grant.
    Grant,
    /// Standing: a selection.
    Selection,
    /// Standing: a subscription.
    Subscription,
    /// Commitment: a task, of its message's declared kind.
    Task(Option<Name>),
    /// Evidence: a message, of a declared kind or none.
    Message(Option<Name>),
    /// Evidence: a report, of a declared kind or none.
    Report(Option<Name>),
    /// Evidence: a record, of a declared kind or none.
    Record(Option<Name>),
    /// Rule: a clause.
    Clause,
    /// Rule: a declared name.
    DeclaredName,
    /// Rule: a protocol.
    Protocol,
}

/// The entry that made a fact, as the plane stamps it (§1.2, §8.1, step 3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Source {
    /// The act's id.
    pub act: Id,
    /// Its author: the principal, the seat and the capacity.
    pub author: Author,
    /// On whose behalf, where a grant to act in a grantor's name was used (§6.3).
    pub behalf: Option<Principal>,
    /// The fact it was made from, where it has one: a send's parent (§10).
    pub parent: Option<Id>,
    /// The epochs in force.
    pub epochs: Vec<Epoch>,
}

/// The label under which a fact names a party (§1.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Label {
    /// The party that owes.
    Debtor,
    /// The party that is owed.
    Creditor,
    /// The party that holds.
    Holder,
    /// The party that witnesses.
    Witness,
    /// The party it is about.
    Subject,
}

/// The fact that a fact moves, answers or observes, with what its mover saw (§1.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct About {
    /// The fact.
    pub fact: Id,
    /// The generation it read, where it moves the fact.
    pub generation: Option<Generation>,
    /// The digest of the state it saw, where it observes one (§6.4).
    pub digest: Option<Digest>,
}

/// When a fact is in effect: from a start until the first of its ends (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lifetime {
    /// When it started.
    pub started: Time,
    /// Its generation (§1.2).
    pub generation: Generation,
    /// Its ends, the first of which ends it.
    pub ends: Vec<End>,
}

/// One end of a fact (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum End {
    /// A deadline, which the party owed moves by `amend`.
    Deadline(Time),
    /// A lease, which the holder moves by what breaks its silence.
    Lease(Lease),
    /// A term, which only whoever conferred it moves.
    Term(Time),
    /// The end of its source.
    Source(Id),
    /// A condition over the record, a clause's.
    Condition(Name),
}

/// What an author's act stated (§1.1, §1.2): what it stated that is no fact, in the act's own
/// order; each value it named, with its name; and the budget it gives, on each meter (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Declared {
    /// What the act stated that is no fact, in its own order: the bare part of `declared`.
    pub said: Vec<Said>,
    /// Each value it named, as the pair of the name and the value said, which `declared` writes
    /// after the bare part in the order of the names: a typed field by its declared name among
    /// them.
    pub fields: Vec<(Name, Said)>,
    /// The budget given, on each meter.
    pub budgets: Vec<Budget>,
}

/// One thing an act stated, as `declared` writes it (§1.1): bare, or as the value of a pair.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Said {
    /// A name: a role's, a point's, a kind's, a field's value as it was said.
    Name(Name),
    /// A seat.
    Seat(Seat),
    /// A list of seats, in the order stated: a selection's (§4.7).
    Seats(Vec<Seat>),
    /// A digest: a selection's, which its entry records (§4.7).
    Digest(Digest),
    /// A number: a deadline, an amount.
    Number(i64),
    /// What a gated act waits for, its entry's `waits` (§5).
    Waits(crate::shape::act::Waits),
    /// The lines a limit sets, each by its name, in the order the act named them (§6.7).
    Lines(Vec<(Name, crate::shape::rules::Line)>),
    /// Nothing, where the act named none: the attribute a `count_by` that clears it names
    /// (§10), which `declared` writes as `null`.
    Nothing,
}

/// What was recorded about a fact, by the plane or a witness (§1.2, §4.5, §6.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recorded {
    /// A witness's record over one exact state.
    Witnessed {
        /// The witness.
        by: Party,
        /// The digest of the state.
        over: Digest,
    },
    /// A completion that nobody holding the power has witnessed.
    Unverified,
    /// A norm breached, by an act: a fact about the norm, and no ending.
    Breached {
        /// The norm.
        norm: Name,
        /// The act.
        by: Id,
    },
    /// A durable report that its author, or a witness with the power, replaced.
    Superseded {
        /// What replaced it.
        by: Id,
    },
}
