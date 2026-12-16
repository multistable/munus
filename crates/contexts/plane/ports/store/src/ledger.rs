// SPDX-License-Identifier: Apache-2.0
//! The group of a step: a read by one of the four indexes, which also says the space's head
//! as it was read; the read of one group of a measure over a window; the reads of what a step
//! carries beside its entries and facts, what was served to a seat's head, the last work under a
//! hold and how many holds began at a region; the read of one group of a measure over live facts;
//! the read of the turns by one of their keys; the read of the content kept apart with each of
//! some entries; the store's time; and the one conditional commit,
//! the only call that writes the ledger.
//!
//! An act and the reactions on the facts it names are one step (§9, clause 9), and the
//! courier's reactions are steps too, so the courier reads and commits through this group as
//! admission does. The commit checks, in this order: that each number the step names is below
//! 2^63, then the era, then the space's head, then each signal the step rests on, by its time and
//! then by its value, then each turn it writes over the turn it read, then the step's own form; it writes everything or nothing, and answers only once what it wrote is
//! durable (§9, clause 2).

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Signal, Space, Time, Window,
};
use kernel::shape::parties::{Author, Party};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::Served;

use crate::{Era, Error};

mod turns;

pub use turns::{Turn, TurnBy, Turns};

// The keys a fact is found by are the kernel's to decide (`kernel::ledger::keys`); the port keeps
// them as the kernel gives them.
pub use kernel::shape::ledger::{Counts, Keys};

/// Names what a step asks of a store: a read by an index with the space's head, the store's
/// time, and the one conditional commit.
pub trait Ledger {
    /// Reads a space by one of the four indexes, at one revision, and says the era and the
    /// space's head it was read at (§8.3). A space with no entry has the head of generation 0
    /// and revision 0. A read by ids that names none finds nothing, and says the head alone.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the region read by is an interval whose first or last point is
    /// not below 2^63, or the time read by due time is not; [`Error::Unavailable`] when the
    /// store does not answer; [`Error::Unreadable`] when what it holds does not read back;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn read(&self, space: &Space, by: By) -> impl Future<Output = Result<Read, Error>> + Send;

    /// Reads one group of a measure over a window at `now` (§1.4): the sum of the amounts the
    /// space's steps appended to the group, each at the time of its step's last entry, that the
    /// window holds, as the kernel's `ledger::measure::summed` sums them, in the order of their
    /// steps and, within a step, in the order the step names them. A window holds nothing
    /// recorded after `now`; a rolling one what was recorded less
    /// than its length before `now`, a fixed one what was recorded from its start and before its
    /// end. It says the era and the space's head it was read at; a group to which nothing was
    /// appended sums to 0.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when `now` or a time of the window is not below 2^63;
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what
    /// it holds does not read back; [`Error::NotBuilt`] when the store has not built the call,
    /// which is what a store answers that does not build it.
    fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> impl Future<Output = Result<Summed, Error>> + Send {
        let _ = (space, measure, group, window, now);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads what the space's steps have served to a seat's head, every item in the order served,
    /// and says the era and the space's head it was read at (§4.6). A seat that was never served
    /// anything has an empty head.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what it
    /// holds does not read back; [`Error::NotBuilt`] when the store has not built the call, which
    /// is what a store answers that does not build it.
    fn served(
        &self,
        space: &Space,
        seat: &Seat,
    ) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        let _ = (space, seat);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads how many facts the space's steps have keyed at exactly a region, each fact once,
    /// whatever later steps key it by: the holds begun at that region, which a hold's generation
    /// counts (§3.3, rule 3; §9, clause 3). A prefix and a seat inside it count apart. It says the
    /// era and the space's head it was read at; a region never keyed counts 0. It is a count the
    /// store keeps, never a search of what a region covers now.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the region is an interval whose first or last point is not below
    /// 2^63; [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when
    /// what it holds does not read back; [`Error::NotBuilt`] when the store has not built the
    /// call, which is what a store answers that does not build it.
    fn begun(
        &self,
        space: &Space,
        region: &Region,
    ) -> impl Future<Output = Result<Begun, Error>> + Send {
        let _ = (space, region);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads when the last work under a hold came, as the step that is the work kept it, or none
    /// where none was kept, and says the era and the space's head it was read at (§3.2).
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what it
    /// holds does not read back; [`Error::NotBuilt`] when the store has not built the call, which
    /// is what a store answers that does not build it.
    fn worked(&self, space: &Space, hold: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        let _ = (space, hold);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads one group of a measure over live facts at `now` (§1.4): how many ids the space's facts
    /// count once in the group, as each fact's last step states what it counts in, and says the era
    /// and the space's head it was read at. Where a window is given, a fact counts where the window
    /// holds, read at `now`, the time it began to count, as the reference model holds it
    /// (`kernel::ledger::measure::within`), one that began after `now` included; where none is,
    /// every one counts. What the fact `without` counts in is left out, and another
    /// fact that counts the same id still counts it. A group in which nothing counts reads 0. Which
    /// facts count, and in what, the store is told and never decides.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when `now` or a time of the window is not below 2^63;
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what it
    /// holds does not read back; [`Error::NotBuilt`] when the store has not built the call, which
    /// is what a store answers that does not build it.
    fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        let _ = (space, group, window, now, without);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads the space's turns by one of their three keys, and says the era and the space's head
    /// it was read at (§4.6): the turn under its own key; every turn that fetched a task, by the
    /// revision at which each first fetched it and then by their keys; or every turn of a
    /// registration that is open as it was last kept, by their keys. A turn is kept as a step or a
    /// pull gives it, with what it is found by, and the store decides nothing of it ([`Turn`]).
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the incarnation read by is not below 2^63; [`Error::Unavailable`]
    /// when the store does not answer; [`Error::Unreadable`] when what it holds does not read back;
    /// [`Error::NotBuilt`] when the store has not built the call, which is what a store answers
    /// that does not build it.
    fn turns(
        &self,
        space: &Space,
        by: TurnBy,
    ) -> impl Future<Output = Result<Turns, Error>> + Send {
        let _ = (space, by);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads the content kept apart with the entry at each place of `at` in the space's order, in
    /// the order `at` names them, each byte for byte as its step gave it, all at one revision, and
    /// says the era and the space's head it was read at: none at a place where no entry of that
    /// generation is (§1.2). A place named twice is answered twice; no place at all, the head
    /// alone. Whose content a reader may read is the plane's to say (§8.3); the store keeps it and
    /// gives it back.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when a place's generation or revision is not below 2^63, before
    /// anything is read; [`Error::Unavailable`] when the store does not answer;
    /// [`Error::Unreadable`] when what it holds does not read back; [`Error::NotBuilt`] when the
    /// store has not built the call, which is what a store answers that does not build it.
    fn contents(
        &self,
        space: &Space,
        at: &[Bookmark],
    ) -> impl Future<Output = Result<Contents, Error>> + Send {
        let _ = (space, at);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Returns the store's time, which never runs back: the database's clock, or the one
    /// host's (§1.1).
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send;

    /// Commits a step in one short transaction, and answers only once it is durable.
    ///
    /// It lands only if the step's era is the store's, the space's head is the one the step
    /// expects, each signal the step rests on still has, as its last value, the one it was read
    /// at, by its time for a guard and by its bytes for a value, or none where none was read, and
    /// each turn it carries is still, under its key, the one it was read over, or there is none
    /// where none was read. A step that lands also keeps what it carries beside its entries and facts: each
    /// item it serves, after those served before to the same seat's head; its work under a hold,
    /// in place of the one before, which, where the space holds the hold as a fact, makes the
    /// hold's due time the work's, removing it where the work states none, and counts the step as
    /// the hold's last move, after the step's own facts are written; and, for each region a fact
    /// of the step is keyed at that the fact was never keyed at before, one more for that
    /// region: the store counts the facts it is told cover a region, and that only a hold does is
    /// its caller's to hold; and each turn it carries, in place of the one before under its key.
    /// Where the head moved it says so, and checks no signal; where a signal
    /// changed it names each that did, its guards' and then its values', in the order the step
    /// names them, and checks no turn; where only a turn moved it names each that did. A signal of
    /// which no value was ever kept has changed for a guard. Either way it writes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the step names a generation, a revision, a time or an era not
    /// below 2^63, its work's time or due time, the time a fact began to count, and a turn's
    /// incarnation or a revision it fetched at among them, or a fact of it covers an interval whose first or last point is not, before
    /// any other check, a stale era and a moved head among them;
    /// [`Error::StaleEra`] when the step's era is not the store's; [`Error::EmptyStep`],
    /// [`Error::NotNext`], [`Error::TimeBehind`], [`Error::IdRecorded`] and
    /// [`Error::MadeTwice`] when the step is not one the ledger can take, in that order, each
    /// checked over the whole step before the next: an id recorded in its first entry does not
    /// hide its second entry out of order;
    /// [`Error::Unavailable`] when the store does
    /// not answer, in which case the step may or may not have landed; [`Error::NotBuilt`] when
    /// the store has not built the call. Nothing is written on any error but the last two.
    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send;
}

/// Names one of the indexes, with its key: a read is by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    /// By id: the facts under any of these ids (§1.2), each once, in the order of their ids, by
    /// the bytes of each, however often an id is named; an id that names no fact finds none.
    Facts(Vec<Id>),
    /// By id: the entries recorded under any of these ids, of whichever author (§9, clause 3),
    /// each once, in the order of their revisions, however often an id is named.
    Entries(Vec<Id>),
    /// By party: the facts whose envelope names the party, under any label (§1.2): members,
    /// and what a holder holds.
    Party(Party),
    /// By overlap of regions: the facts whose regions overlap this one (§3.1), the holders of
    /// a seat, and those found within a region that overlaps it, the tasks waiting under a door
    /// (§8.4).
    Region(Region),
    /// By due time: the facts of the space whose due time has come by this time (§8.2).
    Due(Time),
    /// By the start of an id: the facts of the space whose id begins with this text, in the order
    /// of their ids, by the bytes of each: the roles a charter declares, whose facts' ids share
    /// a start (§3.2).
    Begins(String),
}

/// Holds what one read found, with the era and the head it was read at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// What was found, each once.
    pub rows: Vec<Row>,
}

/// Holds one group of a measure read over a window, with the era and the head it was read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summed {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// The sum of what the window holds.
    pub sum: i64,
}

/// Holds one fact or entry as it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its id.
    pub id: Id,
    /// The bytes the plane wrote of it.
    pub written: Vec<u8>,
}

/// Holds what one commit writes: the specification's step (§9, clause 2) as one commit
/// writes it, as the wire's entry is the kernel's entry as it travels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The space whose ledger it writes.
    pub space: Space,
    /// The era its writer holds: the check of the era.
    pub era: Era,
    /// The space's head as the read saw it.
    pub expected: Bookmark,
    /// Each signal the step rests on, at the time of the value it was read at (§1.3).
    pub signals: Vec<Guard>,
    /// Each signal's last value the step rests on, by the bytes it was read at, or none where
    /// none was kept.
    pub values: Vec<ValueOver>,
    /// What fell due on the way and then the act's entry, in the order of their revisions.
    pub entries: Vec<Recorded>,
    /// Each fact the step makes or moves, at its new value, saying which.
    pub facts: Vec<Fact>,
    /// What the step adds to each measure, in the same step and in the order a read sums them
    /// (§1.4).
    pub measures: Vec<Appended>,
    /// What the step serves to each seat's head, in order: each advances its seat's head by one
    /// (§4.6).
    pub heads: Vec<Served>,
    /// The work under a hold that the step is, where it is one: when it came, and when the hold
    /// next falls due with it (§3.2). It changes no fact: the store moves the hold's due time by
    /// it, and nothing of what was written of the hold.
    pub worked: Option<Worked>,
    /// Each turn the step opens, moves or ends, at its new value, over the turn it was read at
    /// (§10): a turn is no fact.
    pub turns: Vec<TurnOver>,
}

/// Holds a turn a step writes, and the bytes of the turn under its key that the step was read
/// at, or none where none stood: the step lands only while that turn is still the one standing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOver {
    /// The turn at its new value.
    pub turn: Turn,
    /// The bytes of the turn read under its key, or none.
    pub read: Option<Vec<u8>>,
}

/// Holds one signal's last value a step rests on, by its bytes: the step lands only while the
/// value kept for that signal and what it names is still those bytes, or there is none where none
/// was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueOver {
    /// The signal.
    pub signal: Signal,
    /// What it names.
    pub about: Id,
    /// The bytes of the value read, or none.
    pub read: Option<Vec<u8>>,
}

/// Holds what was served to one seat's head, with the era and the head it was read at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatHead {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// Every item served to the seat's head, in the order served.
    pub served: Vec<Served>,
}

/// Holds the content kept with each of some entries, with the era and the head they were read at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// The content kept apart with the entry at each place read, in the order the places were
    /// named, or none where no entry is there.
    pub contents: Vec<Option<Vec<u8>>>,
}

/// Holds how many facts were ever keyed at one region, with the era and the head it was read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Begun {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// How many facts were ever keyed at exactly the region.
    pub count: u64,
}

/// Holds how many ids count in one group of a measure over live facts, with the era and the head it
/// was read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// How many ids count.
    pub count: u64,
}

/// Holds when the last work under one hold came, with the era and the head it was read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    /// The store's era.
    pub era: Era,
    /// The space's head: the bookmark of its last entry.
    pub head: Bookmark,
    /// When the last work under the hold came, or none where none was kept.
    pub at: Option<Time>,
}

/// Holds one signal a step rests on and the time of the value it was read at: the commit lands
/// only while that value is the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guard {
    /// The signal.
    pub signal: Signal,
    /// What it names: a registration, a task or a set.
    pub about: Id,
    /// When the value it was read at came.
    pub at: Time,
}

/// Holds one amount a step adds to one group of a measure over a window, at the time of the
/// step's last entry, as the kernel applies it (§1.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appended {
    /// The measure.
    pub measure: Measure,
    /// The values of the group it adds to, in the kernel's terms: a rate is counted by
    /// principal, which a party cannot name.
    pub group: Vec<Grouped>,
    /// The amount.
    pub amount: i64,
}

/// Holds one entry as a step writes it: the keys it is found by, in the kernel's types, and
/// the bytes the plane wrote of it, its content kept apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// Its generation and revision (§1.1).
    pub at: Bookmark,
    /// The ledger's time.
    pub time: Time,
    /// Its author: the principal and the seat it named, the scope's owner, or the plane.
    pub author: Author,
    /// The id it is recorded under, with its author: the record of the id (§9, clause 3).
    pub id: Id,
    /// The bytes the plane wrote of it, its content left out.
    pub written: Vec<u8>,
    /// Its content, kept apart, so that the entry stays when the content goes.
    pub content: Vec<u8>,
}

/// Holds a fact's present state and the keys it is found by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    /// Its id.
    pub id: Id,
    /// Whether the step makes it, under an id that names no fact of the space yet (§1.1; §9,
    /// clause 3); otherwise the step moves it, in place of the state before.
    pub made: bool,
    /// The bytes the plane wrote of its state.
    pub written: Vec<u8>,
    /// The keys it is found by.
    pub keys: Keys,
}

/// Says what a commit did: landed at a head, or found what moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Commit {
    /// The step landed, and this is the space's head after it.
    Landed(Bookmark),
    /// Something the step rests on moved, and nothing was written.
    Moved(Moved),
}

/// Says what moved since the read: the space's head, a signal or a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moved {
    /// The space's head is not the one the step expects; the signals were not checked.
    Head {
        /// The head as it is now.
        now: Bookmark,
    },
    /// The head is where the step expects, and these signals have another last value than the
    /// one the step was read at, or none.
    Signal {
        /// Each signal that changed, by what it names, in the order of the step's guards and then
        /// of its values.
        changed: Vec<(Signal, Id)>,
    },
    /// The head and the signals are where the step expects, and these turns are other than the
    /// turn the step was read over under their keys, or there is one where none was read.
    Turn {
        /// Each turn that moved, by its key, in the order of the step's turns.
        changed: Vec<(Id, Generation, Name)>,
    },
}
