// SPDX-License-Identifier: Apache-2.0
//! What a decider of an act decides: its verdict, which holds everything decided, so that applying
//! it computes nothing.

use alloc::vec::Vec;

use crate::shape::ledger::{Appended, Carried, Entry, Fact, Id, Signal, Time};
use crate::shape::machine::{Receipt, Refusal};
use crate::shape::turn::{Served, Turn};

/// What a decider of an act decided: what fell due on the way, the take the act lands first, and
/// the act's entry or its refusal, with the plane's reactions that follow it, the facts it makes
/// or moves, what it serves to heads, the turns it moves, its receipt and the signals it rested
/// on. It holds everything decided, so that applying it computes nothing. A retry under the act's
/// id that finds the act recorded is a read: its verdict holds the act's entry as recorded and
/// what it answered, and appends nothing (§8.1, step 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// What fell due on the way: the plane's own entries, which stay when the act is refused
    /// (§1.1, §8.1, step 4).
    pub due: Vec<Entry>,
    /// The take the act lands first, where it is made on a task that nobody holds (§8.4, rule
    /// 3): its author's own entry, before the act's.
    pub landed: Option<Entry>,
    /// The act's entry, admitted or gated; or its refusal, which makes no entry (§1.1).
    pub act: Result<Entry, Refusal>,
    /// The plane's reactions that the act makes true, right after its entry, in order (§8.2).
    pub follows: Vec<Entry>,
    /// Each fact the commit makes or moves, at its new value (§8.1, step 6).
    pub facts: Vec<Fact>,
    /// What the commit adds to each group of a measure over a window, in the same step (§1.4,
    /// §8.1, step 6). A measure over live facts is kept by an index, and is never appended.
    pub measures: Vec<Appended>,
    /// Each budget the commit gives or moves, at its new numbers (§1.5): folded up the tree of
    /// tasks by the decider, and no measure.
    pub budgets: Vec<Carried>,
    /// What the commit serves to each seat's head, in order (§4.6).
    pub heads: Vec<Served>,
    /// Each turn the commit opens, moves or ends, at its new value (§10): a turn is no fact.
    pub turns: Vec<Turn>,
    /// What the act answers its author, where it answers anything (§13).
    pub receipt: Option<Receipt>,
    /// The last value of each signal the verdict rested on, by what it names: its commit
    /// lands only while each is unchanged, since a signal moves no revision (§1.3).
    pub signals: Vec<(Signal, Id, Time)>,
    /// The work under a hold that the act is, where it is admitted and names a binding as its
    /// capacity or its custody: kept beside the ledger by its commit, with the hold's next due
    /// time (§3.2).
    pub worked: Option<crate::shape::seats::Worked>,
    /// What the act moves of the hands at each door, by its registration, at its new value: an act
    /// that takes a task handed at a door ends that hand there, as the reply `taken` would (§4.4;
    /// §8.4, rules 3 and 4). No fact: kept beside the ledger.
    pub doors: Vec<(Id, crate::shape::hand::Hands)>,
    /// Each hand the act ends, the last at its door's key (§8.4, rule 9).
    pub ended: Vec<crate::shape::hand::Ended>,
    /// Whether the act is a retry that found its act recorded under its key with the same digest
    /// (§8.1, step 2; §9, clause 3): then `act` is the act's entry as recorded, `receipt` what it
    /// answered, and nothing else is decided, so the verdict appends nothing.
    pub retried: bool,
}

impl Verdict {
    /// Returns every entry the verdict appends, in the order of their revisions: what fell due,
    /// the take the act lands, the act's own entry, and what follows it; for a retry, none, its
    /// act's entry being recorded already.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        let act = if self.retried {
            None
        } else {
            self.act.as_ref().ok()
        };
        self.due
            .iter()
            .chain(self.landed.iter())
            .chain(act)
            .chain(self.follows.iter())
    }
}
