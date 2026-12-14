// SPDX-License-Identifier: Apache-2.0
//! The kinds of record an export holds, apart from their fields and bytes, which `kept::export`
//! gives: a refusal names a kind, so the kinds stand below the error.

/// Names a kind of record, in the order an export holds them; a key in its kept form is the form
/// [`kept::keys`](crate::kept::keys) writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The store's time: the latest it gave.
    Time,
    /// A space's head: the space, its generation, revision and time.
    Head,
    /// An entry: the space, its generation, revision and time, its author in its kept form, its
    /// id, what was written of it and its content.
    Entry,
    /// A fact: the space, its id, what was written of it, its last step's revision, its due time.
    Fact,
    /// A party a fact's envelope names: the space, the fact, the party in its kept form.
    Party,
    /// A seat a fact covers: the space, the fact, the seat's space and role in their kept form,
    /// its point.
    Seat,
    /// A prefix a fact covers: the space, the fact, its space and role, its text.
    Prefix,
    /// An interval a fact covers: the space, the fact, its space and role, its type, its first
    /// and last numbers, both held.
    Interval,
    /// Every seat of a role, which a fact covers: the space, the fact, its space and role.
    Every,
    /// An amount a step appended: the space, the step's revision, its place in the step, the
    /// measure, the group in its kept form, the time and the amount.
    Appended,
    /// A seat's head: the space, the seat in its kept form, how far it advanced.
    SeatHead,
    /// A signal's last value: the space, the signal's word, what it names, when it came, its
    /// value and its due time.
    Signal,
    /// A count of refusals: the space, the code, the rule and the author in their kept forms, the
    /// count.
    Refusal,
    /// The last time the plane could admit: the space and the time.
    LastAble,
    /// A follower's saved cursor: the space, the follower, a generation and a revision.
    Cursor,
    /// An item served to a seat's head: the space, the seat in its kept form, its place on the
    /// head from 1, its word in its kept form and the fact served.
    Served,
    /// The last work under a hold: the space, the hold and when the work came.
    Worked,
    /// A fact ever keyed at a region: the space, the region in its kept form and the fact.
    Begun,
    /// A kind of record the store the export is of does not keep: that kind's place among the
    /// kinds, from 1. A store that keeps the kind takes it as none of it, as a store moved forward
    /// to keep it holds none.
    Lacks,
    /// What a fact counts in: the space, the fact, the measure, the group in its kept form, the id
    /// counted once and when it began to count.
    Counted,
    /// A turn: the space, the registration that pulled it, its incarnation, its name, 1 where it
    /// is open as written and 0 where it is not, and what was written of it.
    Turn,
    /// A task a turn fetched: the space, the turn's registration, incarnation and name, the task,
    /// and the revision the pull that fetched it saw.
    Fetched,
}

impl Kind {
    /// Returns the kind's word, which a refusal names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Head => "head",
            Self::Entry => "entry",
            Self::Fact => "fact",
            Self::Party => "party",
            Self::Seat => "seat",
            Self::Prefix => "prefix",
            Self::Interval => "interval",
            Self::Every => "every",
            Self::Appended => "appended",
            Self::SeatHead => "seat_head",
            Self::Signal => "signal",
            Self::Refusal => "refusal",
            Self::LastAble => "last_able",
            Self::Cursor => "cursor",
            Self::Served => "served",
            Self::Worked => "worked",
            Self::Begun => "begun",
            Self::Lacks => "lacks",
            Self::Counted => "counted",
            Self::Turn => "turn",
            Self::Fetched => "fetched",
        }
    }

    /// Every kind, in the order an export holds them.
    pub const ALL: [Self; 22] = [
        Self::Time,
        Self::Head,
        Self::Entry,
        Self::Fact,
        Self::Party,
        Self::Seat,
        Self::Prefix,
        Self::Interval,
        Self::Every,
        Self::Appended,
        Self::SeatHead,
        Self::Signal,
        Self::Refusal,
        Self::LastAble,
        Self::Cursor,
        Self::Served,
        Self::Worked,
        Self::Begun,
        Self::Lacks,
        Self::Counted,
        Self::Turn,
        Self::Fetched,
    ];
}
