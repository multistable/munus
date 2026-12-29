// SPDX-License-Identifier: Apache-2.0
//! What has fallen due in a space, each due thing apart from the rest, in the order of §8.2, for a
//! caller whose pass over all of it at once cannot be decided and which then passes over one at a
//! time ([`super::Alone`]): by the first of the steps that has a reaction to make on
//! it, and within one step in the order of the revisions that made the facts, as the step itself
//! orders them. It decides no reaction and reads only what orders them: the entries that made each
//! task and admitted each gated act, all asked together, so that its rounds do not grow with what
//! is due.

use alloc::vec::Vec;

use crate::admit::due::taken;
use crate::doors::place::made;
use crate::react::expired::admitted;
use crate::react::{unfetched, wakes};
use crate::saying::joined::{self, Clock};
use crate::saying::task;
use crate::shape::act::Gated;
use crate::shape::ask::{Decider, Fault, Round, Stop, Written, kind};
use crate::shape::hand::Hands;
use crate::shape::ledger::{Bookmark, Fact, Generation, Id, Revision, Space, Time};
use crate::shape::saying::Set;
use crate::shape::seats::{Hold, Seat};
use crate::shape::task::Task;
use crate::time::deadline;

/// The decider of what has fallen due in a space by a time, in the order of §8.2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Apart;

/// One thing that has fallen due, by its id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// A hold.
    Hold(Id),
    /// A gated act.
    Gated(Id),
    /// A task.
    Task(Id),
    /// A set.
    Set(Id),
    /// A door, by its registration.
    Door(Id),
    /// What is owed of wakes at an address.
    Wakes(Seat),
}

/// What has fallen due, in the order of §8.2.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts(pub Vec<Part>);

impl Written for Parts {
    fn noted(self) -> Result<Self, Fault> {
        Ok(self)
    }
}

/// Where a due thing stands in the order of §8.2: its step, the place of the entry that made it or
/// began it, and its place among that entry's effects.
type Place = (u8, Bookmark, usize);

/// The place after every entry's, for what no entry orders.
const LAST: Bookmark = Bookmark {
    generation: Generation(u64::MAX),
    revision: Revision(u64::MAX),
};

impl Decider for Apart {
    type Happened = Space;
    type Output = Parts;

    fn reads(_: &Space, now: Time, round: &mut Round<'_>) {
        round.read::<kind::RunOut>(now);
        let Some(due) = round.read::<kind::Due>(now) else {
            return;
        };
        for fact in due {
            match fact {
                Fact::Task(found) => {
                    round.read::<kind::Entries>(task::envelope(found).source.act.clone());
                }
                Fact::Gated(Gated::Waiting(waiting)) => {
                    round.read::<kind::Entries>(waiting.act.clone());
                }
                Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
                | Fact::Hold(_)
                | Fact::Role(_)
                | Fact::Message(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_) => {}
            }
        }
    }

    fn checks(_: &Space, now: Time, round: &mut Round<'_>) -> Result<Parts, Stop> {
        let mut parts: Vec<(Place, Part)> = Vec::new();
        for fact in round.need::<kind::Due>(now)? {
            parts.extend(placed(fact, now, round)?);
        }
        for (registration, hands) in round.need::<kind::RunOut>(now)? {
            parts.push((rung(hands, now), Part::Door(registration.clone())));
        }
        parts.sort_by_key(|(place, _)| *place);
        Ok(Parts(parts.into_iter().map(|(_, part)| part).collect()))
    }
}

/// Returns `fact`, due by `now`, as a part beside its place; none for a fact of a kind that falls
/// due at no time.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries that order it are not known.
fn placed(fact: &Fact, now: Time, round: &mut Round<'_>) -> Result<Option<(Place, Part)>, Stop> {
    Ok(match fact {
        Fact::Hold(Hold::Live(live)) => Some(((1, taken(live), 0), Part::Hold(live.id.clone()))),
        Fact::Gated(Gated::Waiting(waiting)) => {
            let at = known(admitted(waiting, round))?.unwrap_or(LAST);
            Some(((2, at, 0), Part::Gated(waiting.id.clone())))
        }
        Fact::Set(Set::Open(open)) => Some(((5, LAST, 0), Part::Set(open.id.clone()))),
        Fact::Wakes(wakes) => {
            let first = (wakes.requests.iter())
                .filter_map(|request| request.came)
                .min();
            let at = first.map_or(LAST, |revision| Bookmark {
                generation: Generation(0),
                revision,
            });
            Some(((11, at, 0), Part::Wakes(wakes.to.clone())))
        }
        Fact::Task(found) => {
            let (at, effect) = known(made(found, round))?.unwrap_or((LAST, 0));
            let id = Part::Task(task::id(found).clone());
            Some((stepped(found, (at, effect), now), id))
        }
        // jscpd:ignore-start: each reader of what is due names every fact that never is
        Fact::Hold(Hold::Ended(_))
        | Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
        | Fact::Set(Set::Closed(_))
        | Fact::Role(_)
        | Fact::Message(_)
        | Fact::Offer(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_) => None,
        // jscpd:ignore-end
    })
}

/// Returns what `found` gave, or none where no entry orders the fact, which its own pass finds.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries are not known, and any stop but a fault.
fn known<T>(found: Result<T, Stop>) -> Result<Option<T>, Stop> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(Stop::Fault(_)) => Ok(None),
        Err(stop) => Err(stop),
    }
}

/// Returns where the due task `found`, made at `made`, stands at `now`: at the clock of its
/// question, where its time to reply ran out (step 3), by when it was asked; at its end at its
/// deadline (step 4), at its start where it waits gated (step 7), or at its hand where it waits at
/// its seat and more than a wake is due (step 10), by its making; taken back, where it was taken at
/// a door and not fetched in time (step 9), by its take; or, where nothing before is due of it, at
/// the wake it owes (step 11), by its making.
fn stepped(found: &Task, (at, effect): (Bookmark, usize), now: Time) -> Place {
    let asked = task::history(found).pause.reply.map(|open| open.asked);
    if let (Clock::RanOut(_), Some(revision)) = (joined::clock(found, now), asked) {
        let generation = Generation(0);
        return (
            3,
            Bookmark {
                generation,
                revision,
            },
            0,
        );
    }
    if deadline::come(found, now).is_some() {
        return (4, at, effect);
    }
    match task::position(found) {
        task::Position::Gated => (7, at, effect),
        task::Position::Taken | task::Position::Working if unfetched::come(found, now) => {
            (9, task::history(found).hands.taken.unwrap_or(at), effect)
        }
        task::Position::Waiting if !wakes::alone(found, now) => (10, at, effect),
        task::Position::Taken
        | task::Position::Working
        | task::Position::Waiting
        | task::Position::InputRequired
        | task::Position::SetAside
        | task::Position::Closed => (11, at, effect),
    }
}

/// Returns where a due door whose hands are `hands` stands at `now`: at its first hand whose wait
/// ran out (step 8), or at the first task of its queue, which it has room for (step 10).
fn rung(hands: &Hands, now: Time) -> Place {
    let ran_out = (hands.outstanding.iter())
        .filter(|hand| hand.counts_until <= now)
        .map(|hand| hand.at)
        .min();
    match (ran_out, hands.queue.first()) {
        (Some(at), _) => (8, at, 0),
        (None, Some(queued)) => (10, queued.made, usize::try_from(queued.effect).unwrap_or(0)),
        (None, None) => (10, LAST, 0),
    }
}
