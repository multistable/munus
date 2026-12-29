// SPDX-License-Identifier: Apache-2.0
//! Step 7 of a pass (§8.2): the start of tasks gated at a cap (§6.7), after the steps before it.
//! A gated task starts, in the order of its opening, where starting it brings neither its address
//! past the cap of unattended tasks nor its principal past its share of it, so that one held at a
//! full share holds back no other principal's. Each start is the plane's `pass` on the task, which
//! then waits at its seat and is served to its head, as a send's task is; the next is counted with
//! it. The counts are the store's at the pass's time, moved by what the steps before moved: a task
//! a hold's end returned to its seat, and one a deadline closed. A task's place in the order is
//! read only at an address below its cap, so that a pass over a full seat reads its counts alone.
//!
//! A gated task is due only once a step that freed a place at its address woke it (`rules::room`).
//! Each one the pass meets and does not start sleeps again, due at its deadline alone, so that no
//! later pass reads it until room comes for it again.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::entry::reaction;
use crate::admit::task::Order;
use crate::rules::caps;
use crate::rules::guards::{self, Guard};
use crate::saying::{send, task};
use crate::shape::act::Act;
use crate::shape::ask::{Held, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::Declared;
use crate::shape::ledger::{Entry, Fact, Grouped, Id, Revision, Space, Time};
use crate::shape::machine::Reaction;
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;
use crate::shape::seats::wakes::{Request, Wakes};
use crate::shape::task::Task;
use crate::shape::turn::{Item, Served};

/// What step 7 recorded: the plane's `pass` of each task it started, in order, each task as it
/// now waits, and what each serves to its seat's head; each task it met and did not start, asleep;
/// and the place of its last entry.
#[derive(Clone, Debug)]
pub struct Started {
    /// The place of the last entry recorded so far, which the next step's first follows.
    pub order: Order,
    /// Its entries, in the order of their revisions.
    pub entries: Vec<Entry>,
    /// Each task it started, waiting at its seat.
    pub tasks: Vec<Task>,
    /// What it serves: each task to its seat's head (§4.6).
    pub served: Vec<Served>,
    /// Each task it met gated and did not start, still gated, asleep until room comes for it.
    pub slept: Vec<Task>,
    /// What is owed of wakes at the address of each it started that asked for one, which waited for its
    /// start.
    pub wakes: Vec<Wakes>,
}

/// Returns whether `found` waits gated at a cap of its address at `now`, which only step 7 moves:
/// it is gated, and its deadline has not come, which would end it at step 4 instead.
#[must_use]
pub fn waits(found: &Task, now: Time) -> bool {
    gated(found) && crate::time::deadline::come(found, now).is_none()
}

/// Returns the tasks step 7 meets at `now`: each of `capped`, due, and each gated at an address
/// where a deadline of one of `owed`, as `fallen` left it, freed a place and brought room where
/// there was none (`rules::room`), which starts in the same pass.
///
/// # Errors
///
/// As `rules::room::roomed`.
pub fn met<'a>(
    capped: &[&'a Task],
    owed: &[&'a Task],
    fallen: &Fallen,
    now: Time,
    round: &mut Round<'a>,
) -> Result<Vec<&'a Task>, Stop> {
    let freed: Vec<&Task> = (owed.iter().copied())
        .filter(|found| task::unattended(found))
        .filter(|found| {
            super::tasks::stepped(fallen, task::id(found)).is_some_and(|after| {
                !task::unattended(after) && task::position(after) != task::Position::Gated
            })
        })
        .collect();
    let mut met = capped.to_vec();
    for found in crate::rules::room::roomed(&freed, now, round)? {
        let id = task::id(found);
        if waits(found, now) && !met.iter().any(|was| task::id(was) == id) {
            met.push(found);
        }
    }
    Ok(met)
}

/// Names the reads step 7 rests on for the due facts `due` in `space` at `now`, where a task among
/// them waits gated ([`waits`]): the clauses that bound a send, and the count of unattended tasks
/// at each such task's address and at its address and principal. The entries that made each are
/// asked only where its address has room.
pub fn reads(due: &[Fact], space: &Space, now: Time, round: &mut Round<'_>) {
    let mut waiting = (due.iter().filter_map(task::of))
        .filter(|found| waits(found, now))
        .peekable();
    if waiting.peek().is_none() {
        return;
    }
    round.read::<kind::Rules>((Scope::Space(space.clone()), Act::Send));
    for found in waiting {
        for group in groups(found) {
            round.read::<kind::Measure>((guards::measure(Guard::Unattended), group, now));
        }
    }
}

/// Returns step 7 at `now` recorded after `order`: each of the tasks `capped` that wait gated
/// ([`waits`]), due or at an address where a step before freed a place, in the order of its
/// opening, started where its address and its principal have room under the clauses of `space`
/// (`caps::room`), counted as `fallen` left them. Only at an
/// address below the cap is a task's place in the order read. Where those clauses hold a line the
/// kernel has not built, each task is held in `held`, and none starts.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a count below 0,
/// and for a task that no entry under its source's act made.
pub fn started(
    space: &Space,
    capped: &[&Task],
    fallen: &Fallen,
    order: Order,
    now: Time,
    round: &mut Round<'_>,
    held: &mut Vec<Held>,
) -> Result<Started, Stop> {
    let mut step = Started {
        order,
        entries: Vec::new(),
        tasks: Vec::new(),
        served: Vec::new(),
        slept: Vec::new(),
        wakes: Vec::new(),
    };
    if capped.is_empty() {
        return Ok(step);
    }
    let rules = round.need::<kind::Rules>((Scope::Space(space.clone()), Act::Send))?;
    let lines = match caps::lines(rules) {
        Ok(lines) => lines,
        Err(Stop::NotBuilt(NotBuilt(words))) => {
            held.extend(capped.iter().map(|found| Held {
                fact: task::id(found).clone(),
                words,
            }));
            return Ok(step);
        }
        Err(other) => return Err(other),
    };
    let mut counts = counts(capped, fallen, now, round)?;
    let room = |found: &&&Task| {
        let at = caps::at(task::to(found));
        lines
            .unattended
            .is_none_or(|cap| counts.get(&at).copied().unwrap_or_default() < i64::from(cap))
    };
    let candidates: Vec<&Task> = capped.iter().filter(room).copied().collect();
    for found in &candidates {
        round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    }
    let mut waiting = Vec::with_capacity(candidates.len());
    for found in candidates {
        waiting.push((super::tasks::made(found, round)?, found));
    }
    waiting.sort_by_key(|(place, _)| *place);
    for (_, found) in &waiting {
        if !task::history(found).wakes.is_empty() {
            round.read::<kind::Wakes>(task::to(found).clone());
        }
    }
    for (_, found) in waiting {
        let mut groups = groups(found).into_iter();
        let at = groups.next().unwrap_or_default();
        let mine = groups.next();
        let all = counts.get(&at).copied().unwrap_or_default();
        let own = mine
            .as_ref()
            .map(|mine| counts.get(mine).copied().unwrap_or_default());
        if !caps::room(&lines, all, own)? {
            continue;
        }
        for group in core::iter::once(at).chain(mine) {
            let count = counts.entry(group).or_default();
            *count = count.saturating_add(1);
        }
        let id = task::id(found).clone();
        let place = step.order.next();
        begun(&mut step.wakes, found, place.revision, now, round)?;
        (step.entries).push(reaction(
            Reaction::Pass,
            Declared::default(),
            place,
            now,
            &[&id],
        ));
        step.tasks
            .push(send::started(found.clone()).map_err(Stop::Fault)?);
        step.served.push(Served {
            seat: task::to(found).clone(),
            word: Item::Task,
            fact: id,
        });
    }
    Ok(step)
}

/// Has each request for a wake that waited for `found` to start stand, in `wakes`, from its start at
/// `came`: a call that began before it was made for none of them, and its address is looked at now. A day
/// still runs from when each was asked. Where none waited for it, what is kept there is left as it is,
/// with when it is looked at next.
///
/// # Errors
///
/// [`Stop::Ask`] where what is owed at its address is not known.
fn begun(
    wakes: &mut Vec<Wakes>,
    found: &Task,
    came: Revision,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let to = task::to(found);
    let waited = |kept: &Wakes| {
        let of = |request: &Request| request.task == *task::id(found) && request.came.is_none();
        kept.to == *to && kept.requests.iter().any(of)
    };
    if task::history(found).wakes.is_empty() {
        return Ok(());
    }
    if !wakes.iter().any(|kept| kept.to == *to) {
        let kept = round.need::<kind::Wakes>(to.clone())?.clone();
        wakes.extend(kept.filter(waited));
    }
    if let Some(kept) = (wakes.iter_mut()).find(|kept| waited(kept)) {
        for request in &mut kept.requests {
            if request.task == *task::id(found) && request.came.is_none() {
                request.came = Some(came);
            }
        }
        (kept.next, kept.moved) = (now, came);
        kept.requests
            .sort_by_key(|request| (request.came.is_none(), request.came));
    }
    Ok(())
}

/// Returns `step` with each of the tasks `due` that it met and did not start asleep: still gated,
/// due at its deadline alone, so that no later pass reads it until room comes for it again.
#[must_use]
pub fn slept(mut step: Started, due: &[&Task]) -> Started {
    for found in due {
        let id = task::id(found);
        if !(step.tasks.iter()).any(|started| task::id(started) == id) {
            let mut slept = (*found).clone();
            task::parts_mut(&mut slept).1.hands.next = None;
            step.slept.push(slept);
        }
    }
    step
}

/// Returns whether `found` is gated at a cap of its address.
fn gated(found: &Task) -> bool {
    task::position(found) == task::Position::Gated
}

/// Returns the groups of the cap of unattended tasks a task gated at its address is counted by:
/// its address, then its address and its principal, where it has one (`caps::at`, `caps::mine`).
fn groups(found: &Task) -> Vec<Vec<Grouped>> {
    let to = task::to(found);
    let principal = crate::parties::principal(&task::envelope(found).source.author);
    core::iter::once(caps::at(to))
        .chain(principal.map(|principal| caps::mine(to, principal)))
        .collect()
}

/// Returns the count of unattended tasks in each group the tasks `capped` are counted by, as the
/// store answers it at `now`, moved by what `fallen` moved: for each task a step before moved, the
/// count it now makes less the count the store holds of it, as the store answers it, a task it
/// holds not counting (`guards::counts`).
///
/// # Errors
///
/// [`Stop::Ask`] where a count or a task is not known.
fn counts(
    capped: &[&Task],
    fallen: &Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<BTreeMap<Vec<Grouped>, i64>, Stop> {
    let measure = guards::measure(Guard::Unattended);
    let mut counts = BTreeMap::new();
    for found in capped {
        for group in groups(found) {
            counts.entry(group).or_insert(0);
        }
    }
    let mut moved: Vec<&Id> = Vec::new();
    for id in (fallen.returned.iter())
        .chain(fallen.expired.iter().filter_map(task::of))
        .map(task::id)
    {
        if !moved.contains(&id) {
            moved.push(id);
        }
    }
    let seats: Vec<&Seat> = capped.iter().map(|found| task::to(found)).collect();
    moved.retain(|id| {
        super::tasks::stepped(fallen, id).is_some_and(|found| seats.contains(&task::to(found)))
    });
    for id in &moved {
        round.read::<kind::Task>((*id).clone());
    }
    for group in counts.keys() {
        round.read::<kind::Measure>((measure.clone(), group.clone(), now));
    }
    for (group, count) in &mut counts {
        *count = *round.need::<kind::Measure>((measure.clone(), group.clone(), now))?;
    }
    for id in moved {
        let before = round.need::<kind::Task>(id.clone())?.as_ref();
        let after = super::tasks::stepped(fallen, id);
        for (group, count) in &mut counts {
            let made = |found: Option<&Task>| {
                i64::from(found.is_some_and(|found| {
                    (guards::counts(found, None).iter())
                        .any(|counted| counted.measure == measure && counted.group == *group)
                }))
            };
            *count = count
                .saturating_add(made(after))
                .saturating_sub(made(before));
        }
    }
    Ok(counts)
}
