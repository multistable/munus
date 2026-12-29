// SPDX-License-Identifier: Apache-2.0
//! What a decider decides that is no act's verdict: what the plane keeps of a signal, what the
//! courier records at one time, and what a door's reply records. Each holds everything decided,
//! so that folding it computes nothing.

use alloc::vec::Vec;

use crate::shape::hand::{Call, Ended, Hands};
use crate::shape::ledger::{Appended, Carried, Entry, Fact, Id, Signalled};
use crate::shape::machine::Refusal;
use crate::shape::seats::wakes::Looked;
use crate::shape::turn::Served;

/// **heard**: what a decider of a signal decided: what the plane kept of the signal, or its
/// refusal, and what followed on its way, the plane's entries that fell due or that it made true,
/// as a pull sets aside a task at its line, with the facts they move and what they serve. It holds
/// everything decided, so that folding it computes nothing; a signal takes no revision, and each
/// entry that followed takes its own (§1.3, §4.5, §9, clause 7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// What the plane kept of the signal, its last value for what it names; nothing, where the
    /// plane hears it and keeps nothing of it, as the model drops a heartbeat whose role does not
    /// keep its lease alive by one or whose principal neither took the hold nor attends the seat
    /// that holds it, and then nothing follows; or its refusal.
    pub kept: Result<Option<Signalled>, Refusal>,
    /// The plane's own entries that followed on its way: those that fell due, which stay when it
    /// is refused, then those it made true, a pull's `set aside` of each task at its line.
    pub due: Vec<Entry>,
    /// Each fact those entries make or move, at its new value.
    pub facts: Vec<Fact>,
    /// What they serve to each seat's head, in order (§4.6).
    pub heads: Vec<Served>,
}

/// **reacted**: what the courier's decider decided at one time: the plane's own entries that fell
/// due by it, in §8.2's order, each fact they make or move, what they serve and what they move of
/// each budget; and each fact it held at a reaction it has not built, which it decided without. It
/// holds everything decided, so that folding it computes nothing; it has no act, so nothing is
/// refused (§8.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reacted {
    /// The plane's entries, in the order of their revisions.
    pub due: Vec<Entry>,
    /// Each fact they make or move, at its new value.
    pub facts: Vec<Fact>,
    /// What they serve to each seat's head, in order (§4.6).
    pub heads: Vec<Served>,
    /// What they move of each budget, at its new numbers (§1.5).
    pub budgets: Vec<Carried>,
    /// What they move of the hands at each door, by its registration, at its new value (§8.4):
    /// no fact, kept beside the ledger.
    pub doors: Vec<(Id, Hands)>,
    /// Each hand they end, the last at its door's key (§8.4, rules 2 and 9).
    pub ended: Vec<Ended>,
    /// Each wake's call they record, to be made at its door, in the order of their entries
    /// (§8.4, rule 7).
    pub calls: Vec<Call>,
    /// What a pass that records nothing puts off, by its id, with when it falls due next: an address
    /// whose wakes it looked at and called for none of (§8.4, rule 7).
    pub later: Vec<(Id, Looked)>,
    /// Each fact the pass held, in the order it met them: nothing is recorded of it, and the rest
    /// of the pass was decided without it.
    pub held: Vec<Held>,
}

/// A fact that fell due, held by the courier's pass at a reaction the kernel has not built: the
/// pass records nothing of it and decides the rest without it, so that one fact never stops a
/// whole space. It stays due as it stood, and the next pass meets it again (§8.2, §13); but an address
/// whose wake is held is looked at next when its door, its card or what serves it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The fact held: a hold, a task, a gated act or a set; for a hand whose wait ran out, its
    /// task.
    pub fact: Id,
    /// What is not built, in the specification's words, which name its step.
    pub words: &'static str,
}

/// **replied**: what the decider of a door's reply to a hand decided (§8.4, rules 2 and 3): the
/// entries it records, in the order of their revisions (the plane's `change status` of a door
/// reached again, then the runtime's `take`, the plane's `end`, or the plane's `hand` that states
/// the reply where its task no longer waits for that door), what they make or move and serve, and
/// what it moves of the door's hands and its key; and its refusal, where the runtime's take it
/// makes is refused. One refused because its task no longer waits there has its entries beside the
/// refusal; one refused while its task waits there moves nothing. A reply that is none, or that
/// comes once its hand has ended, decides nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Replied {
    /// The refusal of the take it makes, where that is refused.
    pub refused: Option<Refusal>,
    /// Its entries, in the order of their revisions.
    pub entries: Vec<Entry>,
    /// Each fact they make or move, at its new value.
    pub facts: Vec<Fact>,
    /// What they serve to each seat's head, in order (§4.6).
    pub heads: Vec<Served>,
    /// What they move of each budget, at its new numbers (§1.5).
    pub budgets: Vec<Carried>,
    /// What they move of the hands at the door that replied, by its registration, at its new value.
    pub doors: Vec<(Id, Hands)>,
    /// The hand it ends, the last at its key, where it ends one.
    pub ended: Option<Ended>,
    /// What it appends to the measures: a wake it answers, counted (§6.7).
    pub measures: Vec<Appended>,
}
