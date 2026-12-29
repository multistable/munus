// SPDX-License-Identifier: Apache-2.0
//! State (§1): the space and its ledger, entries, facts, signals, measures and meters.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::act::{Act, Gated};
use crate::shape::parties::{Author, Party, Principal};
use crate::shape::saying::{Message, Set};
use crate::shape::seats::wakes::Looked;
use crate::shape::seats::{Hold, Offer, Region, Role};
use crate::shape::task::Task;

/// A name: a declared name (§6.6), a role's, a key, a turn's, a principal's opaque name (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(pub String);

/// The unit of order, atomicity, uniqueness and failure, with one ledger (§1.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Space(pub Name);

/// A generation: the space's (§1.1), a fact's (§1.2) or a hold's (§3.3, rule 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Generation(pub u64);

/// An entry's place in the order, within one generation of the space (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Revision(pub u64);

/// The ledger's time, in seconds: an instant, or a length of time (§1.1, §5). The kernel is
/// given it in each call, and has no clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time(pub u64);

/// An id: an act's, which its author's client made before it sent the act, scoped to its
/// author (§9, clause 3); a fact's, which outlives the fact (§9, clause 3); or a reaction's,
/// derived from its parts (§8.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub String);

impl Id {
    /// Returns the id the plane makes for the fact of the kind `word` that is the `count`-th of its
    /// kind in the space: `<word>-<count>`, each space of the word a hyphen, so that every id is one
    /// word, as `gated-act-1`; the count is kept under the word as it is (§9, clause 3).
    #[must_use]
    pub fn made(word: &Name, count: u64) -> Self {
        Self(format!("{}-{count}", word.0.replace(' ', "-")))
    }

    /// Returns the count of the id the plane made for a fact of the kind `word`, where this id is
    /// one, as [`Id::made`] writes it: `<word>-<count>`, each space of the word a hyphen and the
    /// count in decimal with no sign and no leading zero; none for any other id.
    #[must_use]
    pub fn count_of(&self, word: &Name) -> Option<u64> {
        let prefix = format!("{}-", word.0.replace(' ', "-"));
        let digits = self.0.strip_prefix(&prefix)?;
        let count: u64 = digits.parse().ok()?;
        (format!("{count}") == digits).then_some(count)
    }
}

/// A digest, which the kernel compares and never makes (§1.1, §9, clause 3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub String);

/// **bookmark**: what a reader holds in place of a revision, opaque outside the plane (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bookmark {
    /// The space's generation.
    pub generation: Generation,
    /// The revision within it.
    pub revision: Revision,
}

/// One entry of the ledger: one admitted act, one gated act, one reaction of the plane, or a
/// gated act's taking effect at its pass (§1.1). An entry never changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The space's own generation.
    pub generation: Generation,
    /// Its place in the order.
    pub revision: Revision,
    /// The ledger's time.
    pub time: Time,
    /// The principal, the seat it acted as and the capacity it named; or the plane.
    pub author: Author,
    /// The act: one of the closed set of acts, or a reaction of the plane.
    pub act: Act,
    /// What its author stated.
    pub declared: crate::shape::envelope::Declared,
    /// The id its author's client made, or the reaction's derived id.
    pub id: Id,
    /// The digest of the act (§9, clause 3).
    pub digest: Digest,
    /// Admitted or gated; applied, for a reaction.
    pub outcome: Outcome,
    /// Every fact the entry made or changed.
    pub effects: Vec<Effect>,
}

/// An entry's outcome (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// An act admitted, in effect from its entry.
    Admitted,
    /// An act gated: recorded, and not in effect (§5).
    Gated,
    /// A reaction of the plane, applied.
    Applied {
        /// The time at which it was due.
        due: Time,
    },
}

/// A fact that an entry made or changed (§1.1). A struct, so that what an effect records of
/// its fact can grow without changing what holds effects.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effect {
    /// The fact.
    pub fact: Id,
}

impl From<Id> for Effect {
    fn from(fact: Id) -> Self {
        Self { fact }
    }
}

/// What a runtime tells the plane that moves a time, a count or a cursor and changes no fact
/// (§1.3). The five complete the set of acts (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    /// A heartbeat: a registration's presence (§3.2).
    Heartbeat,
    /// Progress.
    Progress,
    /// A cursor: taken through, or shown through (§4.6).
    Cursor,
    /// A pull: the tasks a turn fetches as it opens (§4.6).
    Pull,
    /// A wait: asks to be served the ending of a message, a task or a set.
    Wait,
    /// A door: how the plane reaches a registration's runtime (§3.4, §8.4).
    Door,
    /// A card: what a registration's agent says of itself (§8.4, §12).
    Card,
    /// What happened at an address where a wake is owed, and when it is looked at next (§8.4, rule 7).
    Looked,
}

/// The last value of a signal, for what it names: when it came, and when what it names next
/// falls due, as the section that decides the signal says (§1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kept {
    /// When it came.
    pub at: Time,
    /// When what it names next falls due, or none.
    pub due: Option<Time>,
}

/// What the plane keeps of a signal, one case for each kind of signal it keeps: the signal's last
/// value for what it names (§1.3). Closed: the section that builds a signal adds its case.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signalled {
    /// A heartbeat (§3.2): the hold it names, when it came, and when that hold next falls due.
    Heartbeat {
        /// The hold it names.
        hold: Id,
        /// Its value.
        kept: Kept,
    },
    /// A pull (§4.6): the registration that pulled, and the turn it opened or added to, at its
    /// new value.
    Pull {
        /// The registration that pulled.
        registration: Id,
        /// The turn.
        turn: alloc::boxed::Box<crate::shape::turn::Turn>,
        /// Its value.
        kept: Kept,
    },
    /// A cursor shown through (§4.6): the registration that reported it, the seat whose head it is
    /// a position on, and the position: a position alone, as the model keeps it; a restore clears
    /// them.
    Cursor {
        /// The registration that reported it.
        registration: Id,
        /// The seat.
        seat: crate::shape::seats::Seat,
        /// How far the seat's head was shown through.
        position: crate::shape::turn::Head,
        /// Its value.
        kept: Kept,
    },
    /// A door opened on a registration (§3.4, §8.4): the door, which names its registration,
    /// and each task it found waiting under its region with when it may first hand it, which
    /// that task falls due at, as a signal moves a fact's due time (rule 2: what waits is handed
    /// once a door serves it again).
    Door {
        /// The door.
        door: crate::shape::seats::Door,
        /// Each task waiting under it, with when it falls due to be handed.
        wakes: alloc::vec::Vec<(Id, Time)>,
        /// Each address under its region at which a wake is owed, by what is kept of it: due at once.
        addresses: alloc::vec::Vec<(Id, Looked)>,
        /// When the hands outstanding at it, and what it queues, next fall due, where the opening
        /// moves that: the door has as many hands at once as it says now (rule 4).
        hands: Option<Time>,
        /// Its value.
        kept: Kept,
    },
    /// A registration's card (§8.4, §12).
    Card {
        /// The registration.
        registration: Id,
        /// What the card says.
        card: crate::shape::seats::Card,
        /// Each address under its region at which a wake is owed, where the card now lets it be
        /// woken: due at once.
        addresses: alloc::vec::Vec<(Id, Looked)>,
        /// Its value.
        kept: Kept,
    },
}

impl Signalled {
    /// Returns which signal it is.
    #[must_use]
    pub const fn signal(&self) -> Signal {
        match self {
            Self::Heartbeat { hold: _, kept: _ } => Signal::Heartbeat,
            Self::Pull {
                registration: _,
                turn: _,
                kept: _,
            } => Signal::Pull,
            Self::Cursor {
                registration: _,
                seat: _,
                position: _,
                kept: _,
            } => Signal::Cursor,
            Self::Door {
                door: _,
                wakes: _,
                addresses: _,
                hands: _,
                kept: _,
            } => Signal::Door,
            Self::Card {
                registration: _,
                card: _,
                addresses: _,
                kept: _,
            } => Signal::Card,
        }
    }

    /// Returns what it names.
    #[must_use]
    pub const fn about(&self) -> &Id {
        match self {
            Self::Heartbeat { hold, kept: _ } => hold,
            Self::Pull {
                registration,
                turn: _,
                kept: _,
            }
            | Self::Cursor {
                registration,
                seat: _,
                position: _,
                kept: _,
            }
            | Self::Card {
                registration,
                card: _,
                addresses: _,
                kept: _,
            } => registration,
            Self::Door {
                door,
                wakes: _,
                addresses: _,
                hands: _,
                kept: _,
            } => &door.registration,
        }
    }

    /// Returns its value.
    #[must_use]
    pub const fn kept(&self) -> Kept {
        match self {
            Self::Heartbeat { hold: _, kept }
            | Self::Pull {
                registration: _,
                turn: _,
                kept,
            }
            | Self::Cursor {
                registration: _,
                seat: _,
                position: _,
                kept,
            }
            | Self::Door {
                door: _,
                wakes: _,
                addresses: _,
                hands: _,
                kept,
            }
            | Self::Card {
                registration: _,
                card: _,
                addresses: _,
                kept,
            } => *kept,
        }
    }
}

/// A fact at the value a verdict gives it, put whole (§1.2, §8.1, step 6): what a step makes or
/// moves, so that what applies a verdict computes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// A role's declaration, a declared name (§3.2, §6.6).
    Role(Role),
    /// A hold of a seat (§3.3).
    Hold(Hold),
    /// A message (§4.1).
    Message(Message),
    /// A task (§4.2).
    Task(Task),
    /// A gated act, under the id the plane made for it (§5).
    Gated(Gated),
    /// An offer, under whom it is to and what it is of (§3.3, rule 1).
    Offer(Offer),
    /// A set: the one more task the plane holds for copies under a line (§4.7).
    Set(Set),
    /// A clause in force put by an act, by its scope and its name: an owner's line of §6.7, a
    /// clause of its scope's charter (§6.1, §6.7).
    Clause(crate::shape::rules::Clause),
    /// The plan a seat last made under a digest, by its seat and that digest (§5).
    PlanIndex(crate::shape::act::PlanIndex),
    /// What is owed of wakes at one address, by that address (§8.4, rule 7).
    Wakes(crate::shape::seats::wakes::Wakes),
}

/// A value a measure groups or selects by, as a guard's sentence names it (§1.4, §6.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grouped {
    /// A party: the repeats guard counts what is sent "from the same seat to the same address"
    /// (§6.7).
    Party(Party),
    /// A content's digest: two messages say the same "when their contents have the same digest"
    /// (§6.7).
    Digest(Digest),
    /// What a message is about: the same thing when "they are `about` the same fact, or both
    /// about none" (§6.7).
    About(Option<Id>),
    /// A principal: the rate and the burst count "the messages one principal says" (§6.7).
    Principal(Principal),
}

/// A number the plane keeps about the record, a declared name of a closed list, taken over live
/// facts or over entries in a window (§1.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Measure {
    /// Its declared name.
    pub name: Name,
}

/// The entries a measure over a window is taken over (§1.4, §6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Window {
    /// Rolling: what was recorded less than this length before the time it is read at.
    Rolling(Time),
    /// Fixed between two stated times: what was recorded from the first and before the second.
    Fixed {
        /// The first time it holds.
        from: Time,
        /// The first time it no longer holds.
        to: Time,
    },
}

/// What a step adds to one group of a measure over a window, in the step that changes it
/// (§1.4, §8.1, step 6).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Appended {
    /// The measure.
    pub measure: Measure,
    /// The values of the group it adds to.
    pub group: Vec<Grouped>,
    /// The amount it adds.
    pub amount: i64,
}

/// Holds the keys a fact is found by: its rows in the indexes by party, by overlap of regions
/// and by due time.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Keys {
    /// The parties its envelope names.
    pub parties: Vec<Party>,
    /// The regions it covers, where it is a hold.
    pub regions: Vec<Region>,
    /// The regions it is found within, which it covers nothing of: a task's seat, while it waits
    /// there to be handed at a door that a hold covering it opens (§8.4), or while it is gated at
    /// a cap there, for a step that frees a place to wake (§6.7). A read by overlap of regions
    /// finds it, and no hold begun at a region counts it.
    pub within: Vec<Region>,
    /// When it next falls due, or none: the step makes, moves or removes the fact's one due
    /// time by it, whatever signals moved it before.
    pub due: Option<Time>,
    /// Each group of a measure over live facts it counts in, in place of the ones before (§1.4).
    pub counts: Vec<Counts>,
}

/// Names one group of a measure over live facts that a fact counts in, what it counts there once,
/// and since when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counts {
    /// The measure.
    pub measure: Measure,
    /// The values of the group it counts in, in the kernel's terms.
    pub group: Vec<Grouped>,
    /// The id counted once, whatever facts count it: a message, for its copies.
    pub once: Id,
    /// When it began to count, which a window holds or does not; where one fact states one id in
    /// one group twice, the later.
    pub since: Time,
}

/// A named unit of cost: `money`, `tokens`, or a declared name (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Meter(pub Name);

/// An amount on a meter (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(pub i64);

/// **budget**: an amount on one meter, carried by a task, and nothing else (§12, §1.5). It
/// names the task it was drawn on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Budget {
    /// The meter.
    pub meter: Meter,
    /// The amount allotted.
    pub amount: Amount,
    /// The task it was drawn on, or none where nothing above carried one.
    pub drawn_on: Option<Id>,
}

/// A budget as what carries it keeps it, on its meter (§1.5): the budget, what carries it, whether
/// that is open, what is allotted and what is used under it, and whether an overrun was
/// recorded at it. What is left is the budget less what is allotted and what is used.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Carried {
    /// The task that carries it, or the gated send that holds what it drew while it waits.
    pub carrier: Id,
    /// The budget.
    pub budget: Budget,
    /// Whether the task is open, or the gated send still waits.
    pub open: bool,
    /// What is allotted under it.
    pub allotted: Amount,
    /// What is used under it.
    pub used: Amount,
    /// Whether an overrun was recorded at it; it is never cleared.
    pub overrun: bool,
}

/// **legal hold**: an owner's instruction that named evidence be kept past the life its kind
/// declares (§9, clause 10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LegalHold {
    /// The evidence it keeps.
    pub evidence: Vec<Id>,
}
