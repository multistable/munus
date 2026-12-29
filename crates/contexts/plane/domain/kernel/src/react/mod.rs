// SPDX-License-Identifier: Apache-2.0
//! React (§8.2): the courier, the plane's one actor in time, as one pass over a space at a time.
//!
//! [`React`] is the decider of one pass, in two halves. Its first half names the revision and
//! what falls due by the time, then what each due fact's end rests on: for a hold, its role, its
//! last heartbeat and work, the holds that cover its seat and, where its end has come, the tasks
//! held under it (`holds`); for a gated act that still waits, the entries under its act and the
//! draw it holds (`expired`); for a task, the entries under the act that made it and its budgets
//! (`tasks`). Its checks make the reactions in §8.2's order, each the plane's own entry, applied,
//! with when it was due and an id derived from the kind of reaction, the fact it acts on and the
//! space's generation. They are made by the functions an act records what falls due on its own
//! facts with (§8.1, step 4), so that an end recorded by an act and one recorded by the courier
//! are one entry.
//!
//! Built are step 1, the ends of holds by lease or term, each returning what was in hand to its
//! seat, in the order of the takes that began them, until none is left; step 2, the expiries of
//! gated acts that still wait, a plan's among them, in the order they were admitted (`expired`);
//! step 3, the clocks of questions whose time to reply ran out, in the order they were asked; step
//! 4, the deadlines of tasks, in the order of the revisions that made them, each closed so standing
//! in what the pass moves at doors (`closed`); step 7, the start of tasks gated at a cap, in the
//! order of their opening, those due and those where a deadline brought room (`rules::room`), each
//! due one it does not start asleep again (`gated`); at doors that ring a bell, step 8, the hands
//! whose wait ran out, and step 10, the hands due (`doors`); and step 11, the wakes owed and the
//! folds that ended (`wakes`), a closed task's among them, which falls due for its wake alone. Step
//! 9 has nothing to do yet: no task is taken at a door that pushes. A pass with nothing due records
//! nothing.
//!
//! The reaction to a restore is a decider of its own, [`restore::Restore`]: a restore is no pass
//! over what falls due by a time, and it is decided whole.
//!
//! A fact whose reaction is not built is held ([`Held`]): the pass records nothing of it, decides
//! the rest without it, and names it in its output, so that one fact never stops a whole space and
//! a pass never records a reaction in part. It stays due as it stood, and every later pass meets it
//! again; but an address whose wake is held is looked at next when its door, its card or what serves it
//! changes. So are held the end of a hold's source, which the model does not record; a set's deadline
//! and a copy under it (steps 5 and 6); a gated task, where the clauses that bound its start hold a
//! line not built; a task several doors serve, and one at a door that pushes; and a hand whose wait
//! ran out at a door whose registration covers no seat with a head.

pub mod apart;
mod closed;
mod doors;
mod expired;
mod gated;
mod holds;
pub mod restore;
pub mod start;
mod tasks;
mod unfetched;
mod waiting;
pub(crate) mod wakes;

pub use doors::HANDS;

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::task::Order;
use crate::react::wakes::Calls;
use crate::saying::task;
use crate::seats::door;
use crate::shape::act::Gated;
use crate::shape::ask::{Decider, Fault, Held, Reacted, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Fact, Space, Time};
use crate::shape::saying::Set;
use crate::shape::seats::wakes::Wakes;
use crate::shape::seats::{Hold, Region};
use crate::shape::task::Task;

/// The decider of one pass of the courier over a space (§8.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct React;

/// The decider of a pass over one due thing alone, answered that one as due and no other
/// ([`apart`]): what [`React`] makes of it, as far as the first step that makes anything. Where a
/// step before the hands at doors did, those are the door's own turn: what the pass moved is keyed at
/// the door (`waiting`), whose room and queue make it due at once. A task due to be handed is handed
/// at its own key, and a door due hands one task. So the rounds a thing takes rest on the thing, and
/// on nothing else that waits at the door it touches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Alone;

/// How far a pass goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// Through every step of §8.2, over everything due.
    Whole,
    /// To the first step that makes something of the one thing it is over.
    Alone,
}

impl Decider for Alone {
    type Happened = Space;
    type Output = Reacted;

    fn reads(space: &Space, now: Time, round: &mut Round<'_>) {
        React::reads(space, now, round);
    }

    fn checks(space: &Space, now: Time, round: &mut Round<'_>) -> Result<Reacted, Stop> {
        passed(space, now, Reach::Alone, round)
    }
}

impl Decider for React {
    type Happened = Space;
    type Output = Reacted;

    fn reads(space: &Space, now: Time, round: &mut Round<'_>) {
        round.read::<kind::Revision>(());
        let Some(due) = round.read::<kind::Due>(now) else {
            doors::reads(&[], now, round);
            return;
        };
        doors::reads(due, now, round);
        wakes::reads(due, space, now, round);
        unfetched::reads(due, round);
        gated::reads(due, space, now, round);
        for fact in due {
            match fact {
                Fact::Hold(Hold::Live(live)) => holds::reads(live, now, round),
                Fact::Gated(Gated::Waiting(waiting)) => expired::reads(waiting, round),
                Fact::Task(found) if gated::waits(found, now) => {}
                Fact::Task(Task::Closed(_))
                | Fact::Hold(Hold::Ended(_))
                | Fact::Role(_)
                | Fact::Message(_)
                | Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_) => {}
                Fact::Task(found) => {
                    tasks::reads(found, round);
                    if task::unattended(found) && crate::time::deadline::come(found, now).is_some()
                    {
                        crate::rules::room::reads(task::to(found), now, round);
                    }
                }
            }
        }
    }

    fn checks(space: &Space, now: Time, round: &mut Round<'_>) -> Result<Reacted, Stop> {
        passed(space, now, Reach::Whole, round)
    }
}

/// Returns what one pass at `now` over what is answered as due makes, in §8.2's order, as far
/// as `reach`.
///
/// # Errors
///
/// As each step's.
fn passed(space: &Space, now: Time, reach: Reach, round: &mut Round<'_>) -> Result<Reacted, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let due = round.need::<kind::Due>(now)?;
    let mut held = Vec::new();
    let mut lives = Vec::new();
    let mut owed = Vec::new();
    let mut closed = Vec::new();
    let mut waiting = Vec::new();
    for fact in due {
        match fact {
            Fact::Hold(Hold::Live(live)) => lives.push(live),
            Fact::Task(found @ Task::Closed(_)) => closed.push(owing(found)?),
            Fact::Hold(Hold::Ended(_))
            | Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
            | Fact::Set(Set::Closed(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Offer(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_) => return Err(no_time()),
            Fact::Wakes(_) => {}
            Fact::Task(found) => owed.push(found),
            Fact::Gated(Gated::Waiting(found)) => waiting.push(found),
            Fact::Set(Set::Open(open)) => held.push(Held {
                fact: open.id.clone(),
                words: tasks::SETS,
            }),
        }
    }
    let (capped, owed): (Vec<&Task>, Vec<&Task>) = (tasks::built(owed, now, &mut held))
        .into_iter()
        .partition(|found| gated::waits(found, now));
    let fallen = holds::ended(lives, &Fallen::default(), (at, now), round, &mut held)?;
    let fallen = expired::expired(&waiting, fallen, at, now, round)?;
    let fallen = tasks::expired(&owed, fallen, at, now, round)?;
    let order = Order(fallen.after(at));
    let met = gated::met(&capped, &owed, &fallen, now, round)?;
    let started = gated::started(space, &met, &fallen, order, now, round, &mut held)?;
    let started = gated::slept(started, &capped);
    let rung = doors::Rung::new(started.order, now);
    let rung = closed::ended(rung, &owed, &fallen, round)?;
    let rung = doors::ran_out(rung, round)?;
    let placed = placed(owed, &started.tasks, &fallen, round)?;
    let rung = unfetched::taken_back(&placed, rung, round)?;
    let rung = waiting::queued(&placed, rung, round)?;
    let due: Vec<_> = (round.need::<kind::RunOut>(now)?.iter())
        .map(|(registration, _)| registration.clone())
        .collect();
    let rung = match reach {
        Reach::Alone if rung.recorded(at) => rung,
        Reach::Alone if due.is_empty() => waiting::own(rung, &placed, round)?,
        Reach::Alone => waiting::drained(rung, (&placed, &due), 1, round)?,
        Reach::Whole => waiting::drained(rung, (&placed, &due), HANDS, round)?,
    };
    let calls = match reach {
        Reach::Alone if rung.recorded(at) => Calls::Awaited,
        Reach::Alone | Reach::Whole => Calls::Every,
    };
    let mut rung = rung;
    for wakes in &started.wakes {
        rung.put_wakes(wakes.clone());
    }
    let met = (
        placed.as_slice(),
        started.slept.as_slice(),
        closed.as_slice(),
    );
    let reacted = fallen.reacted();
    let regions = wakes::changed(&reacted.facts, round)?;
    let rung = wakes::called(rung, met, (calls, space, &regions), round)?;
    held.extend(rung.held());
    let mut reacted = settled(reacted, started, rung, (at, now, &regions), round)?;
    reacted.held = held;
    Ok(reacted)
}

/// Returns `reacted`, what the steps of a pass over `at` at `now` that end things came to, with what
/// step 7 `started` and what the `rung` holds; and, where it records anything, with each address under
/// `regions` at which a wake is owed due.
///
/// # Errors
///
/// As `rules::wakes::due`.
fn settled(
    mut reacted: Reacted,
    started: gated::Started,
    mut rung: doors::Rung,
    (at, now, regions): (Bookmark, Time, &[Region]),
    round: &mut Round<'_>,
) -> Result<Reacted, Stop> {
    reacted.due.extend(started.entries);
    (reacted.facts).extend(started.tasks.into_iter().map(Fact::Task));
    (reacted.facts).extend(started.slept.into_iter().map(Fact::Task));
    reacted.heads.extend(started.served);
    reacted.due.extend(rung.entries());
    reacted.heads.extend(rung.heads());
    if !reacted.due.is_empty() {
        rung = rung.kept();
    }
    let moved = rung.facts();
    reacted
        .facts
        .retain(|fact| !moved.iter().any(|by| same(fact, by)));
    reacted.facts.extend(moved);
    reacted.doors = rung.doors();
    reacted.ended = rung.ended();
    reacted.calls = rung.calls();
    if reacted.due.is_empty() {
        reacted.later = rung.later();
    } else {
        let at = (reacted.due.last()).map_or(at.revision, |fell| fell.revision);
        let wakes = rung.wakes().into_iter();
        (reacted.facts).extend(wakes.map(|wakes| Fact::Wakes(Wakes { moved: at, ..wakes })));
        reacted.facts = crate::rules::wakes::due(reacted.facts, regions, (at, now), round)?;
    }
    Ok(reacted)
}

/// Returns the tasks the pass meets due, `owed`, `started` and those `fallen` returned, once each, as
/// the steps before left it, in the order of the places that made them, each beside its own.
///
/// # Errors
///
/// As `tasks::made`.
fn placed<'a>(
    owed: Vec<&'a Task>,
    started: &'a [Task],
    fallen: &'a Fallen,
    round: &mut Round<'_>,
) -> Result<Vec<(Task, usize)>, Stop> {
    let mut placed = Vec::new();
    for found in (owed.into_iter().chain(started)).chain(&fallen.returned) {
        let place = tasks::made(found, round)?;
        let found = tasks::stepped(fallen, task::id(found)).unwrap_or(found);
        if !placed
            .iter()
            .any(|(_, was): &(_, Task)| task::id(was) == task::id(found))
        {
            placed.push((place, found.clone()));
        }
    }
    placed.sort_by_key(|(place, _)| *place);
    Ok((placed.into_iter().enumerate())
        .map(|(at, (_, found))| (found, at))
        .collect())
}

/// Returns whether two facts are one task.
fn same(one: &Fact, other: &Fact) -> bool {
    match (one, other) {
        (Fact::Task(one), Fact::Task(other)) => task::id(one) == task::id(other),
        _ => false,
    }
}

/// Returns the closed task `found`, answered as due, where a wake is owed to it, for which alone it
/// falls due (§8.4, rule 7).
///
/// # Errors
///
/// The fault of a fact that falls due at no time, where it is owed no wake ([`no_time`]).
fn owing(found: &Task) -> Result<Task, Stop> {
    if door::owes(found).next().is_some() {
        return Ok(found.clone());
    }
    Err(no_time())
}

/// The fault of a fact answered as due that falls due at no time: a closed task owed no wake, an
/// ended hold, a live hold whose role has neither a lease nor a term, and any fact of a kind that is
/// never due.
pub(crate) const fn no_time() -> Stop {
    Stop::Fault(Fault("a fact answered as due that falls due at no time"))
}
