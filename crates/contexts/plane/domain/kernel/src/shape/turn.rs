// SPDX-License-Identifier: Apache-2.0
//! The turn, heads and cursors (§4.6).

use alloc::vec::Vec;

use crate::shape::ledger::{Generation, Id, Name, Revision, Time};
use crate::shape::seats::Seat;

/// **turn**: one run of an agent's model, from what it is shown to the end of what it does
/// (§12), in its position. Its name belongs to the registration that pulls it, at its
/// incarnation (§4.6).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turn {
    /// Opened by a pull, and not yet ended.
    Open(Open),
    /// Ended; its name is refused from then on.
    Ended(Ended),
}

/// A turn that is open (§4.6). It keeps no seat: it is open at every seat its registration covers,
/// wherever it was pulled.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Open {
    /// The turn's name.
    pub name: Name,
    /// The registration that pulled it.
    pub registration: Id,
    /// That registration's incarnation.
    pub incarnation: Generation,
    /// When it opened.
    pub opened: Time,
    /// The tasks it fetched, each held in custody when fetched, each pull's in the order of the
    /// seat's head.
    pub fetched: Vec<Fetched>,
}

/// A task a turn fetched, with the revision of the pull that fetched it: a showing's place in the
/// order, by which the line of showings counts what came since a turn that finished (§4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fetched {
    /// The task.
    pub task: Id,
    /// The revision the pull saw.
    pub revision: Revision,
    /// When the pull was made; none for a pull that an earlier release kept, which kept no time.
    pub time: Option<Time>,
}

/// A turn that has ended (§4.6, §10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The turn's name.
    pub name: Name,
    /// The registration that pulled it.
    pub registration: Id,
    /// That registration's incarnation.
    pub incarnation: Generation,
    /// When it opened.
    pub opened: Time,
    /// The tasks it fetched, which stay its own.
    pub fetched: Vec<Fetched>,
    /// When it ended.
    pub ended: Time,
    /// What ended it.
    pub by: By,
}

/// What ended a turn (§4.6, §10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    /// Its runtime's `attend`, naming it, at the revision of the attend's entry: it finished for
    /// every task it fetched.
    Attend(Revision),
    /// Its stated time, an hour by default, ran out with no `attend`: it ended unfinished.
    Hour,
    /// Its registration ended, or started again: it ended unfinished.
    Registration,
}

/// One thing served to a seat's head, by its word (§4.6): what a step records, and what a read
/// of the head lists.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Served {
    /// The seat whose head it advances.
    pub seat: Seat,
    /// Its word.
    pub word: Item,
    /// The fact served.
    pub fact: Id,
}

/// The word under which a thing is served to a head, one of a closed list (§4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// `task`: a task's opening, or its start.
    Task,
    /// `joined`: a joined message, or an answer.
    Joined,
    /// `ending`: an ending.
    Ending,
    /// `crossing`: a take that crosses another hold.
    Crossing,
    /// `aside`: a task set aside.
    Aside,
    /// `unreached`: the start of `unreached`.
    Unreached,
    /// `ask`: an ask, or an escalation.
    Ask,
    /// `judged-gate`: a send that a judged clause gates, or an escalation on silence.
    JudgedGate,
    /// `unanswered`: a question's time to reply running out.
    Unanswered,
    /// `record-below-floor`: a judged record below its floor.
    RecordBelowFloor,
    /// `notice`: a notice that a subscription serves.
    Notice,
}

/// A seat's head: a counter that advances in the step that records anything served to it
/// (§4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Head(pub u64);

/// A cursor: the space's generation and a position on a seat's head (§4.6). A registration
/// reports two at each seat it covers, taken through and shown through; and it is what the mark of
/// an item of a seat's news holds beside the seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cursor {
    /// The space's generation.
    pub generation: Generation,
    /// The position on the head.
    pub position: Head,
}
