// SPDX-License-Identifier: Apache-2.0
//! How the kernel is asked, and what it asks back.
//!
//! The kernel decides and performs no input or output, but what it must read depends on what
//! it finds. So each decider is a pure function of what happened, the time and what is known
//! so far: it returns its output, or the questions whose answers it lacks, as many at once as
//! it can name. Its caller reads every answer at one revision of the space, adds them to the
//! table, and calls it again from the start. The kernel keeps nothing between calls.
//!
//! Every decider is written in two halves ([`Decider`]): the reads it needs, which name every
//! question that what is known lets it name, and then its checks, in the specification's
//! order, each read they rest on taken with [`Round::need`]. A read left out of the first half
//! is still found by the checks, one round later; a test of the number of rounds each act
//! takes is what sees it. One round is fixed by the specification: once the principal is
//! known, the entry under the act's id is asked for and nothing else (§8.1, step 2), so the
//! first half names nothing beside it until it is known.
//!
//! The questions are a closed sum, [`Question`], and the table of answers, [`Answers`], holds
//! one map for each kind, so that an answer of one kind cannot stand under a question of
//! another. Each kind is also a type of [`kind`], which names the key and the value of its
//! answers.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::shape::ledger::{Appended, Carried, Entry, Fact, Id, Signal, Time};
use crate::shape::machine::{Receipt, Refusal};
use crate::shape::turn::{Served, Turn};

pub use crate::shape::heard::{Heard, Held, Reacted, Replied};

/// One kind of question: what it names, what answers it, and where the table keeps it.
pub trait Kind {
    /// What the question names.
    type Key: Ord + Clone + 'static;
    /// What answers it.
    type Value: Clone + 'static;
    /// The question, as the closed sum.
    fn question(key: Self::Key) -> Question;
    /// Where the table keeps this kind's answers.
    fn answers(table: &Answers) -> &BTreeMap<Self::Key, Self::Value>;
    /// The same, to fill.
    fn answers_mut(table: &mut Answers) -> &mut BTreeMap<Self::Key, Self::Value>;
}

/// Writes the closed sum of questions, the table with one map for each kind, and a type for
/// each kind, from one list.
macro_rules! questions {
    ($($(#[$doc:meta])* $kind:ident, $field:ident: $key:ty => $value:ty;)*) => {
        /// A question the kernel asks: the store, the seams' callouts and its caller answer
        /// them. Closed.
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Question {
            $($(#[$doc])* $kind($key),)*
        }

        /// The table of answers: one map for each kind of question.
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Answers {
            $($(#[$doc])* pub $field: BTreeMap<$key, $value>,)*
        }

        impl Answers {
            /// Puts the answer to `question` that `from` holds into this table, and returns
            /// whether `from` held one: how a caller adds what it read.
            pub fn fill(&mut self, question: &Question, from: &Answers) -> bool {
                match question {
                    $(Question::$kind(key) => match from.$field.get(key) {
                        Some(value) => {
                            self.$field.insert(key.clone(), value.clone());
                            true
                        }
                        None => false,
                    },)*
                }
            }
        }

        /// A type for each kind of question, which names its key and its value.
        pub mod kind {
            use alloc::collections::BTreeMap;

            use super::{Answers, Kind, Question};

            $(
                $(#[$doc])*
                #[derive(Clone, Copy, Debug, PartialEq, Eq)]
                pub struct $kind;

                impl Kind for $kind {
                    type Key = $key;
                    type Value = $value;
                    fn question(key: $key) -> Question {
                        Question::$kind(key)
                    }
                    fn answers(table: &Answers) -> &BTreeMap<$key, $value> {
                        &table.$field
                    }
                    fn answers_mut(table: &mut Answers) -> &mut BTreeMap<$key, $value> {
                        &mut table.$field
                    }
                }
            )*
        }
    };
}

questions! {
    /// The principal behind a credential, and the attributes the identity seam asserts
    /// (§8.1, step 1).
    Principal, principal: crate::shape::parties::Credential
        => (crate::shape::parties::Principal, crate::shape::parties::Attributes);
    /// The entry recorded under an id by its author, the principal and the seat it named, none
    /// for the scope's owner (§8.1, step 2; §9, clause 3).
    Entry, entry: (crate::shape::parties::Principal, Option<crate::shape::seats::Seat>, crate::shape::ledger::Id)
        => Option<crate::shape::ledger::Entry>;
    /// The principal that holds a scope's `owner` seat, where one does (§6.1, §12).
    Owner, owner: crate::shape::rules::Scope => Option<crate::shape::parties::Principal>;
    /// The epochs in force in a scope (§8.1, step 3; §6.1, law 3).
    Epochs, epochs: crate::shape::rules::Scope => alloc::vec::Vec<crate::shape::rules::Epoch>;
    /// The authorization seam's answer for a principal in a space: the grade up to which it may
    /// read, none where it may not enter, and the answer's age (§8.1, step 3).
    Authorization, authorization: (crate::shape::parties::Principal, crate::shape::ledger::Space)
        => (Option<crate::shape::machine::Grade>, crate::shape::ledger::Time);
    /// The chain of holds at the seat a principal acts as, in the capacity it names (§2): none
    /// where it holds no live registration of the seat; else one such registration, an act
    /// learning every other from the seat's holders, and the live binding of the seat that is the
    /// hold named, or covers the seat named, where there is one.
    /// Where several cover the seat named, it is the one of exactly that seat, else the one taken
    /// first.
    Chain, chain: (crate::shape::parties::Principal, crate::shape::seats::Seat, Option<crate::shape::parties::Capacity>)
        => Option<crate::shape::parties::Chain>;
    /// A hold, by its id (§3.3, rule 3).
    Hold, hold: crate::shape::ledger::Id => Option<crate::shape::seats::Hold>;
    /// How many holds have begun at a region, which a hold's generation counts: a count kept
    /// with the ledger, never a scan, of the holds begun at that exact region, a prefix and a seat
    /// under it apart (§3.3, rule 3; §9, clause 3).
    Begun, begun: crate::shape::seats::Region => u64;
    /// Whether a principal is revoked in a scope, where it may take nothing again (§10).
    Revoked, revoked: (crate::shape::parties::Principal, crate::shape::rules::Scope) => bool;
    /// Whether a seat is offered to a principal by `assign` (§3.2, §3.3, rule 1).
    Offered, offered: (crate::shape::seats::Seat, crate::shape::parties::Principal) => bool;
    /// Every live hold that covers a seat: its holders, what a take there meets, and every
    /// registration by which a principal attends the seat an act is made as (§2; §8.1, step 4;
    /// §4.7).
    Holders, holders: crate::shape::seats::Seat => alloc::vec::Vec<crate::shape::seats::Hold>;
    /// Every hold of a role whose region overlaps a region, as the store's read by overlap of
    /// regions answers it: each live one, and each that lapsed, whatever its role's `delay`; one
    /// released or handed keeps no region (`ledger::keys`). The decider holds a lapse to the
    /// delay in force at the take (`seats::take::occupying`; §3.3, rule 2; §8.1, step 4).
    Overlapping, overlapping: crate::shape::seats::Region => alloc::vec::Vec<crate::shape::seats::Hold>;
    /// Every live hold that a seat holds, its bindings, where the holders of a seat are those
    /// that cover it: what the capacity an act names could have been, where a refusal needs
    /// them (§2, §8.1); and the holds by which the seat an act is made as holds another, each
    /// brought up to date before what rests on it (§3.1, §8.1 step 4, §8.3).
    Held, held: crate::shape::seats::Seat => alloc::vec::Vec<crate::shape::seats::Hold>;
    /// The members of a scope, whose role in it carries membership (§2; §4.7).
    Members, members: crate::shape::rules::Scope => alloc::vec::Vec<crate::shape::seats::Seat>;
    /// A role's declaration (§3.2).
    Role, role: crate::shape::ledger::Name => Option<crate::shape::seats::Role>;
    /// The name of every role the space declares: whether its charter is empty, and what a
    /// role's name that missed is near (§3.2, §8.1).
    Roles, roles: () => alloc::vec::Vec<crate::shape::ledger::Name>;
    /// A grant, by its id, where an act names one as its capacity (§2).
    Grant, grant: crate::shape::ledger::Id => Option<crate::shape::rules::Grant>;
    /// The clauses that may match an act in a scope, for the kernel to match (§8.1, step 5).
    Rules, rules: (crate::shape::rules::Scope, crate::shape::act::Act)
        => alloc::vec::Vec<crate::shape::rules::Clause>;
    /// One group of a measure over live facts, by the values it is grouped by, read at a time:
    /// a count of the distinct ids that the facts it selects there count, each id once, so that a
    /// message's copies count once (§6.7), which an index keeps and no verdict appends to;
    /// a measure over a window is a `Sum` (§1.4).
    Measure, measure: (crate::shape::ledger::Measure, alloc::vec::Vec<crate::shape::ledger::Grouped>, crate::shape::ledger::Time)
        => i64;
    /// One group of a measure over live facts read at a time, as `Measure` is, with the fact of
    /// one id left out: what the repeats guard counts at a gated act's pass, which leaves the act
    /// itself out (§5, §6.7).
    Without, without: (crate::shape::ledger::Measure, alloc::vec::Vec<crate::shape::ledger::Grouped>, crate::shape::ledger::Time, crate::shape::ledger::Id)
        => i64;
    /// One group of a measure over a window, read at a time: what verdicts appended to the group
    /// in the steps the window holds, each amount at its step's time and in their order, whose sum
    /// the measure is (`ledger::measure::summed`); a count over live facts is a `Measure` (§1.4).
    Sum, sum: (crate::shape::ledger::Measure, alloc::vec::Vec<crate::shape::ledger::Grouped>, crate::shape::ledger::Window, crate::shape::ledger::Time)
        => alloc::vec::Vec<(crate::shape::ledger::Time, i64)>;
    /// A task, by its id (§4.2).
    Task, task: crate::shape::ledger::Id => Option<crate::shape::task::Task>;
    /// The tasks a holder has in hand under a hold, whose custody's source it is: those its end
    /// returns to their seat (§3.3, rule 5; §4.4).
    Sourced, sourced: crate::shape::ledger::Id => alloc::vec::Vec<crate::shape::task::Task>;
    /// A message, by its id (§4.1).
    Message, message: crate::shape::ledger::Id => Option<crate::shape::saying::Message>;
    /// What has been served to a seat's head, in the order served (§4.6).
    Head, head: crate::shape::seats::Seat => alloc::vec::Vec<crate::shape::turn::Served>;
    /// The tasks a message opened, in its order (§4.7).
    Copies, copies: crate::shape::ledger::Id => alloc::vec::Vec<crate::shape::task::Task>;
    /// A set of copies or an ask, by its id (§4.7).
    Set, set: crate::shape::ledger::Id => Option<crate::shape::saying::Set>;
    /// A gated act, by the id the plane made for it (§5; §9, clause 3).
    Gated, gated: crate::shape::ledger::Id => Option<crate::shape::act::Gated>;
    /// The gated acts and the sets that wait on a fact the act moves (§5).
    Waiting, waiting: crate::shape::ledger::Id => alloc::vec::Vec<crate::shape::ledger::Id>;
    /// A budget on a meter as the task, or the gated send, that carries it keeps it, with what
    /// is allotted and what is used under it; none where it carries none on that meter (§1.5).
    Budget, budget: (crate::shape::ledger::Id, crate::shape::ledger::Meter)
        => Option<crate::shape::ledger::Carried>;
    /// A meter as the space declares it: the parties that may record usage against it; none
    /// where it is not declared (§1.5).
    Meter, meter: crate::shape::ledger::Meter => Option<alloc::vec::Vec<crate::shape::parties::Party>>;
    /// A turn, by the registration that pulled it, at its incarnation, and its name (§4.6).
    Turn, turn: (crate::shape::ledger::Id, crate::shape::ledger::Generation, crate::shape::ledger::Name)
        => Option<crate::shape::turn::Turn>;
    /// The turns that fetched a task since it was last offered again, open or ended, in the
    /// order of their first pull of it: its showings (§4.5).
    Shown, shown: crate::shape::ledger::Id => alloc::vec::Vec<crate::shape::turn::Turn>;
    /// A turn a registration has open at a seat, as each is at every seat the registration covers:
    /// any one of several, since what is asked is whether one is open (§4.6, §10).
    OpenTurn, open_turn: (crate::shape::ledger::Id, crate::shape::seats::Seat)
        => Option<crate::shape::ledger::Name>;
    /// When the last value of a signal came, for what it names: a heartbeat for a
    /// registration, progress or a wait (§1.3).
    Signal, signal: (crate::shape::ledger::Signal, crate::shape::ledger::Id) => Option<crate::shape::ledger::Time>;
    /// When the last work under a hold came: the latest admitted act that named it as its
    /// capacity or its custody, as the plane keeps it beside the ledger (§3.2).
    Worked, worked: crate::shape::ledger::Id => Option<crate::shape::ledger::Time>;
    /// A registration's two cursors at a seat, taken through and shown through (§4.6).
    Cursor, cursor: (crate::shape::ledger::Id, crate::shape::seats::Seat)
        => (Option<crate::shape::turn::Cursor>, Option<crate::shape::turn::Cursor>);
    /// What falls due by a time (§8.2): each fact of the space whose one due time has come by it,
    /// at its value, as the store's read by due time finds it. A fact falls due at the time its
    /// keys state (`ledger::keys`), which a signal may have moved later, never earlier: the courier
    /// decides what has come.
    Due, due: crate::shape::ledger::Time => alloc::vec::Vec<crate::shape::ledger::Fact>;
    /// The entries recorded under an id, of whichever author, in the order of their revisions (§9,
    /// clause 3): the entry that made a fact is one of those under its source's act, the one whose
    /// effects name it (§1.2).
    Entries, entries: crate::shape::ledger::Id => alloc::vec::Vec<crate::shape::ledger::Entry>;
    /// A registration's door, where one was opened on it (§3.4, §8.4).
    Door, door: crate::shape::ledger::Id => Option<crate::shape::seats::Door>;
    /// A registration's card, where it gave one (§8.4, §12).
    Card, card: crate::shape::ledger::Id => Option<crate::shape::seats::Card>;
    /// What the plane keeps of the hands at a registration's door (§8.2, §8.4): none outstanding
    /// and reached, where it keeps nothing.
    Hands, hands: crate::shape::ledger::Id => crate::shape::hand::Hands;
    /// The last hand that ended at a registration's door at a key, where one did (§8.4, rules 2
    /// and 9): what the next attempt there, and whether there is one, rest on.
    Keyed, keyed: (crate::shape::ledger::Id, crate::shape::seats::Seat) => Option<crate::shape::hand::Ended>;
    /// Each task waiting under a region, not set aside, found within a seat the region covers,
    /// as the store's read by overlap of regions finds it (§8.4).
    Under, under: crate::shape::seats::Region => alloc::vec::Vec<crate::shape::task::Task>;
    /// Each task at a seat a region covers to which a wake is owed, whatever its position, found
    /// within its seat, as the store's read by overlap of regions finds it (§8.4, rule 7).
    Owed, owed: crate::shape::seats::Region => alloc::vec::Vec<crate::shape::task::Task>;
    /// Each task gated at a cap of a seat a region covers, found within its seat, as the store's
    /// read by overlap of regions finds it: what a step that frees a place there, or puts a line
    /// that may bring room, wakes (§6.7; §8.2, step 7).
    Capped, capped: crate::shape::seats::Region => alloc::vec::Vec<crate::shape::task::Task>;
    /// Each door at which a hand's wait has run out by a time, by its registration, with its
    /// hands, as the store's read by due time finds them (§8.2, step 8).
    RunOut, run_out: crate::shape::ledger::Time
        => alloc::vec::Vec<(crate::shape::ledger::Id, crate::shape::hand::Hands)>;
    /// Whether a registration's runtime is live, where its engine can say; none where it
    /// cannot (§12, seam).
    Live, live: crate::shape::ledger::Id => Option<bool>;
    /// The revision the answers are read at: a read is made at it (§8.3), and a verdict's entries
    /// take the revisions after it, its commit landing only while it is the head (§8.1, step 6).
    Revision, revision: () => crate::shape::ledger::Bookmark;
    /// The id the plane makes for the `n`-th fact of a kind, by its word, that one act makes:
    /// the next of the count of its kind (§9, clause 3).
    Made, made: (crate::shape::ledger::Name, u32) => crate::shape::ledger::Id;
    /// The nearest valid names to one that missed, among what the reader may see (§8.1).
    Nearest, nearest: (crate::shape::parties::Principal, crate::shape::ledger::Name)
        => alloc::vec::Vec<crate::shape::ledger::Name>;
    /// A clause's condition, by the clause, evaluated over an act (§6.2).
    Condition, condition: (crate::shape::ledger::Name, crate::shape::ledger::Id) => bool;
    /// The digest of a selection, which the kernel compares and never makes (§4.7).
    Digest, digest: alloc::vec::Vec<crate::shape::seats::Seat> => crate::shape::ledger::Digest;
    /// A draw among the eligible, where a seat is filled by lot (§3.2).
    Draw, draw: (crate::shape::seats::Seat, alloc::vec::Vec<crate::shape::parties::Principal>)
        => crate::shape::parties::Principal;
}

impl Answers {
    /// The answer to a question of kind `K`, where the table holds it.
    #[must_use]
    pub fn get<K: Kind>(&self, key: &K::Key) -> Option<&K::Value> {
        K::answers(self).get(key)
    }

    /// Puts the answer to a question of kind `K`.
    pub fn put<K: Kind>(&mut self, key: K::Key, value: K::Value) {
        K::answers_mut(self).insert(key, value);
    }
}

/// A check that a decider meets and has not built, in the specification's words: it stops there,
/// and never passes, so that what is not built is out of scope (§13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotBuilt(pub &'static str);

/// What a decider stops for before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// It needs answers it lacks: every question named so far goes back together.
    Ask,
    /// It met a check it has not built.
    NotBuilt(NotBuilt),
    /// Its answers do not fit together: a fault of whoever answered, and no refusal.
    Fault(Fault),
}

/// Answers that do not fit together, which a decider cannot decide on, with what did not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault(pub &'static str);

/// One call of a decider: the table it was given, and the questions it has named, in the order
/// named and as a set, so that naming one again costs no walk of those named before it.
#[derive(Debug)]
pub struct Round<'a> {
    known: &'a Answers,
    asked: Vec<Question>,
    named: BTreeSet<Question>,
}

impl<'a> Round<'a> {
    /// A round over a table.
    #[must_use]
    pub const fn new(known: &'a Answers) -> Self {
        Self {
            known,
            asked: Vec::new(),
            named: BTreeSet::new(),
        }
    }

    /// Reads an answer, and names its question where the table lacks it. It never stops: the
    /// first half of a decider reads with it.
    pub fn read<K: Kind>(&mut self, key: K::Key) -> Option<&'a K::Value> {
        let found = self.known.get::<K>(&key);
        if found.is_none() {
            let question = K::question(key);
            if self.named.insert(question.clone()) {
                self.asked.push(question);
            }
        }
        found
    }

    /// Reads an answer a check rests on, and stops the round where the table lacks it.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] when the answer is not known; its question is named.
    pub fn need<K: Kind>(&mut self, key: K::Key) -> Result<&'a K::Value, Stop> {
        self.read::<K>(key).ok_or(Stop::Ask)
    }

    /// The questions named, in the order they were named.
    #[must_use]
    pub fn into_questions(self) -> Vec<Question> {
        self.asked
    }
}

/// What one call of a decider returns: its output, or the questions it lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked<O> {
    /// Everything it needed was known.
    Output(O),
    /// Answer these, add them to the table, and call again from the start.
    Questions(Vec<Question>),
    /// It met a check it has not built, and decided nothing.
    NotBuilt(NotBuilt),
}

/// What a decider returns, as its step writes it: each task among its facts noted with what it
/// reads as, where the step changed that (§4.5), which [`decide`] alone does, to every output.
pub trait Written: Sized {
    /// Returns it noted.
    ///
    /// # Errors
    ///
    /// The [`Fault`] where a task's position changed and the output records no entry.
    fn noted(self) -> Result<Self, Fault>;
}

/// A decider, written in two halves over the time and what is known so far. It keeps nothing
/// between calls, and given every answer it returns its output at once.
pub trait Decider {
    /// What happened: an act, a signal, a time, a read, a door's reply or a restore.
    type Happened;
    /// What it returns: for an act, a [`Verdict`].
    type Output: Written;

    /// The first half: names every read it needs that what is known lets it name, and decides
    /// nothing.
    fn reads(happened: &Self::Happened, now: Time, round: &mut Round<'_>);

    /// The second half: the checks, in the specification's order, each read it rests on taken
    /// with [`Round::need`].
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known, [`Stop::NotBuilt`] at a check it
    /// has not built, [`Stop::Fault`] where its answers do not fit together.
    fn checks(
        happened: &Self::Happened,
        now: Time,
        round: &mut Round<'_>,
    ) -> Result<Self::Output, Stop>;
}

/// Calls a decider once over a table: its two halves, then its output, or every question the
/// round named.
///
/// # Errors
///
/// The [`Fault`] where the decider's answers do not fit together.
pub fn decide<D: Decider>(
    happened: &D::Happened,
    now: Time,
    known: &Answers,
) -> Result<Asked<D::Output>, Fault> {
    let mut round = Round::new(known);
    D::reads(happened, now, &mut round);
    match D::checks(happened, now, &mut round) {
        Ok(output) => Ok(Asked::Output(output.noted()?)),
        Err(Stop::Ask) => Ok(Asked::Questions(round.into_questions())),
        Err(Stop::NotBuilt(what)) => Ok(Asked::NotBuilt(what)),
        Err(Stop::Fault(fault)) => Err(fault),
    }
}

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
