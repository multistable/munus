// SPDX-License-Identifier: Apache-2.0
//! Step 11 of a pass (§8.2): the addresses at which a wake is owed (§8.4, rule 7).
//!
//! What is owed at an address is kept once for it ([`Wakes`]), with one time to look at it next. A
//! pass looks at each address that is due: a request came, a door that covers it was opened, a card
//! there said that it may be woken, a registration that covers it began, began anew or ended, or a line
//! on wakes changed; its call's reply time came, or its retry; its fold ended, or the guard has room
//! again; or a day has passed since its newest request was asked.
//!
//! A look drops each request that is met or a day old. It makes one call for all that are left, but
//! those whose task still waits at a cap, where no call is outstanding there, the guard on wakes allows
//! one of them, the schedule of retries allows it, and a door serves the address (`rules::wakes`): the
//! plane's `wake` is recorded on the task of the last asked, which names it, stating the address and
//! the attempt, before the call is made, as a hand is (rule 1). A call is outstanding through the last
//! second at which a reply to it counts, however soon it fails and whatever becomes of its
//! registration. With no `ok` another is made on the schedule (rule 9), which starts again only at an
//! `ok`, or when the guard allows a request that no call was made for: a door opened, a card or a
//! registration that changes only has the address looked at. A look that calls nobody records nothing,
//! and puts the address off until there is reason to look again.
//!
//! It is called only at the door of the registration that serves its address at the call
//! (`acting::serving`), and only where that registration's own card says what runs there may be woken;
//! never at another's. One at an address that the registrations of several principals serve, a
//! pool's, one at a door that pushes, and one whose serving registration opens no door where another
//! registration over its address does, are held.
//!
//! A wake a store kept on its task, before an address kept what is owed at it, is due with its task,
//! at its own retry, once that has started, and is kept by its address from the first call made for it.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use crate::admit::entry::named;
use crate::ledger::keys;
use crate::parties::acting;
use crate::react::doors::{PUSH, Rung};
use crate::rules::wakes;
use crate::saying::task;
use crate::seats::door::{self, wakeable};
use crate::seats::region::covers;
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::hand::{Call, Carries};
use crate::shape::ledger::{Fact, Id, Revision, Space, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;
use crate::shape::seats::wakes::{Called, Request, Wakes};
use crate::shape::seats::{Door, Hold, Holder, Region, Seat};
use crate::shape::task::{Granted, Task, Wake};

/// The stop of a wake called at an address that the registrations of several principals serve.
const POOL: &str = "a wake called at an address that the registrations of several principals \
                    serve, a pool (§3.4; §8.4, rule 7)";

/// The stop of a wake called at a door whose registration's card says what runs there may not be
/// woken, or gives none.
const UNWAKEABLE: &str = "a wake called at a door whose registration's card says what runs there \
                          may not be woken (§8.4, rule 7)";

/// The stop of a wake called at an address whose serving registration, whose card it was decided
/// by, opens no door, where another registration that covers it opens one.
const ELSEWHERE: &str = "a wake called at an address whose serving registration opens no door, \
                         where another registration that covers it opens one (§3.1; §8.4, rule 7)";

/// Names the reads step 11 rests on at `now` in `space`: for each address among the due facts `due`,
/// its holders, with the door and the card of each registration among them, what happened there, the
/// lines on wakes, and what each who asked was counted there.
pub fn reads(due: &[Fact], space: &Space, now: Time, round: &mut Round<'_>) {
    for wakes in due.iter().filter_map(wakes::of) {
        if wakes.requests.is_empty() {
            continue;
        }
        round.read::<kind::Looked>(wakes.id.clone());
        wakes::stand(wakes, now, round);
        round.read::<kind::Rules>((Scope::Space(space.clone()), Act::Send));
        let asked: BTreeSet<&Principal> = (wakes.requests.iter())
            .filter_map(|request| request.by.as_ref())
            .collect();
        for principal in asked {
            wakes::reads(&wakes.to, principal, now, round);
        }
        let holders = round.read::<kind::Holders>(wakes.to.clone());
        for hold in holders.into_iter().flatten() {
            if let Hold::Live(live) = hold
                && let Holder::Principal(_) = live.holder
            {
                round.read::<kind::Door>(live.id.clone());
                round.read::<kind::Card>(live.id.clone());
            }
        }
    }
}

/// Returns the region of each registration `facts` begins, begins anew or ends: what serves an address
/// there may change, so each address there is looked at again, and no more. One whose first take is
/// after the head is begun by it, and is not asked for as it stood; the rest are asked for together.
///
/// # Errors
///
/// [`Stop::Ask`] where the head, or one as it stood, is not known.
pub(crate) fn changed(facts: &[Fact], round: &mut Round<'_>) -> Result<Vec<Region>, Stop> {
    for fact in facts {
        if let Fact::Hold(Hold::Live(live)) = fact
            && let Holder::Principal(_) = live.holder
            && (round.read::<kind::Revision>(())).is_some_and(|head| live.taken <= head.revision)
        {
            round.read::<kind::Hold>(live.id.clone());
        }
    }
    let mut regions = Vec::new();
    for fact in facts {
        let Fact::Hold(hold) = fact else { continue };
        let (holder, region, changes) = match hold {
            Hold::Ended(ended) => (&ended.holder, &ended.region, true),
            Hold::Live(live) => {
                let begun = live.taken > round.need::<kind::Revision>(())?.revision;
                let anew = match (&live.holder, begun) {
                    (Holder::Principal(_), false) => {
                        match round.need::<kind::Hold>(live.id.clone())? {
                            Some(Hold::Live(was)) => was.generation != live.generation,
                            Some(Hold::Ended(_)) | None => true,
                        }
                    }
                    (_, begun) => begun,
                };
                (&live.holder, &live.region, anew)
            }
        };
        if changes && let Holder::Principal(_) = holder {
            regions.push(region.clone());
        }
    }
    Ok(regions)
}

/// Returns whether `found`, which waits at its seat, is due at `now` for a wake owed to it alone: its
/// own clock has come, and the time of its hand has not. One due though its clock has not come was
/// brought due by its door's opening, for its hand as well.
pub(super) fn alone(found: &Task, now: Time) -> bool {
    keys::due(found).is_some_and(|due| due <= now)
        && task::history(found)
            .hands
            .next
            .is_none_or(|next| next > now)
}

/// Which of the wakes a pass meets it calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calls {
    /// Every one.
    Every,
    /// Those alone that a store kept on their tasks and that wait for a door, which no clock of theirs
    /// brings due again. The rest fall due by their own, and are left to a pass of their own.
    Awaited,
}

/// A wake a store kept on its task: the task, what names it and its grant.
type Older = (Task, Id, Granted);

/// Returns `rung` with step 11 recorded after what it holds: each address due, of those `calls` says,
/// looked at, in the order of the first request at each; an older store's wakes are those of the tasks
/// the pass meets or moves, `placed`, `slept`, those gated at a cap it met due and did not start,
/// `closed`, the closed tasks it met due, and those the rung moved, each as the steps before left it.
/// One under `regions`, whose registrations ended in the pass, is left to the next.
///
/// # Errors
///
/// [`Stop::Ask`] where what an address rests on is not known.
pub fn called(
    mut rung: Rung,
    (placed, slept, closed): (&[(Task, usize)], &[Task], &[Task]),
    (calls, space, regions): (Calls, &Space, &[Region]),
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let now = rung.now();
    let mut addresses: BTreeMap<Seat, (Wakes, Vec<Older>)> = BTreeMap::new();
    if calls == Calls::Every {
        for wakes in round.need::<kind::Due>(now)?.iter().filter_map(wakes::of) {
            addresses.insert(wakes.to.clone(), (wakes.clone(), Vec::new()));
        }
        for wakes in rung.wakes().iter().filter(|wakes| wakes.next <= now) {
            addresses.insert(wakes.to.clone(), (wakes.clone(), Vec::new()));
        }
    }
    // One answered as due before any clock of its own was brought due by a door's opening.
    let opened: BTreeSet<Id> = (round.need::<kind::Due>(now)?.iter())
        .filter_map(task::of)
        .filter(|found| keys::due(found).is_none_or(|due| due > now))
        .map(|found| task::id(found).clone())
        .collect();
    let mut asks = false;
    let mut met: BTreeSet<Id> = BTreeSet::new();
    let tasks: Vec<Task> = (rung.tasks().into_iter())
        .chain(placed.iter().map(|(found, _)| found.clone()))
        .chain(slept.iter().cloned())
        .chain(closed.iter().cloned())
        .collect();
    for found in (tasks.iter()).filter(|found| met.insert(task::id(found).clone())) {
        for (of, granted) in door::owes(found) {
            let next = granted.owed.next;
            let comes = next.is_none_or(|next| next <= now) || granted.ends <= now;
            let brought = opened.contains(task::id(found));
            if !(comes || brought) || calls == Calls::Awaited && next.is_some() {
                continue;
            }
            let to = &granted.owed.to;
            if task::position(found) == task::Position::Gated && task::to(found) == to {
                rung.sleeps(found, granted.at);
                continue;
            }
            if !addresses.contains_key(to) {
                match round.need::<kind::Wakes>(to.clone()) {
                    Ok(kept) => {
                        let kept = kept.clone().unwrap_or_else(|| wakes::none(to));
                        addresses.insert(to.clone(), (kept, Vec::new()));
                    }
                    Err(Stop::Ask) => asks = true,
                    Err(stop) => return Err(stop),
                }
            }
            if let Some((_, older)) = addresses.get_mut(to) {
                older.push((found.clone(), of.clone(), granted.clone()));
            }
        }
    }
    let first = |(wakes, _): &(Wakes, Vec<Older>)| {
        (wakes.requests.iter())
            .filter_map(|request| request.came)
            .min()
    };
    let mut addresses: Vec<_> = addresses.into_values().collect();
    addresses.sort_by_key(first);
    for (mut wakes, older) in addresses {
        if regions.iter().any(|region| covers(region, &wakes.to)) {
            match wakes::left(&mut wakes, |id| rung.task(id).cloned(), now, round) {
                Ok(()) => {}
                Err(Stop::Ask) => asks = true,
                Err(stop) => return Err(stop),
            }
            wakes.next = now;
            rung.put_wakes(wakes);
            continue;
        }
        match looked(&mut rung, (wakes, &older), space, round) {
            Ok(()) => {}
            Err(Stop::Ask) => asks = true,
            Err(stop) => return Err(stop),
        }
    }
    if asks { Err(Stop::Ask) } else { Ok(rung) }
}

/// Looks at the address of `wakes`, at which `older` are owed too, and calls once for all that stands
/// there, or puts it off, as the module says.
///
/// # Errors
///
/// As [`called`].
fn looked(
    rung: &mut Rung,
    (mut wakes, older): (Wakes, &[Older]),
    space: &Space,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let now = rung.now();
    joined(&mut wakes, older);
    wakes::left(&mut wakes, |id| rung.task(id).cloned(), now, round)?;
    let latest = wakes::latest(&wakes);
    let brought = (*round.need::<kind::Looked>(wakes.id.clone())?).map_or(0, |was| was.brought);
    wakes.next = latest;
    let Some(newest) = (wakes.requests.iter().rev())
        .find(|request| request.came.is_some())
        .cloned()
    else {
        rung.put_off(wakes, brought, older);
        return Ok(());
    };
    let door = match door(&wakes.to, round) {
        Ok(Some(found)) => found,
        Ok(None) => {
            rung.put_off(wakes, brought, older);
            return Ok(());
        }
        Err(Stop::NotBuilt(NotBuilt(words))) => {
            rung.hold(&newest.task, words);
            rung.put_off(wakes, brought, older);
            return Ok(());
        }
        Err(stop) => return Err(stop),
    };
    if let Some(free) = wakes::outstanding(&wakes, now) {
        wakes.next = free.min(latest);
        rung.put_off(wakes, brought, older);
        return Ok(());
    }
    if wakes.called.is_none() {
        wakes.called = retried(older, now);
    }
    let rules = round.need::<kind::Rules>((Scope::Space(space.clone()), Act::Send))?;
    let coming = wakes::coming(&wakes, &wakes::lines(rules)?, now, round)?;
    let Some(coming) = coming.as_ref().filter(|coming| coming.at <= now) else {
        wakes.next = coming.map_or(latest, |coming| coming.at.min(latest));
        rung.put_off(wakes, brought, older);
        return Ok(());
    };
    let last = wakes.called.as_ref().filter(|_| !coming.anew);
    let calls = last.map_or(1, |called| called.calls.saturating_add(1));
    let called = call(
        rung,
        &wakes.to,
        &newest,
        (calls, coming.charged.clone()),
        &door,
    );
    wakes.next = called.again.min(latest);
    wakes.called = Some(called);
    ended(rung, older);
    rung.put_wakes(wakes);
    Ok(())
}

/// Ends each of `older` on its task: its address keeps what is owed there from its call on.
fn ended(rung: &mut Rung, older: &[Older]) {
    for (found, of, _) in older {
        let mut found = rung.task(task::id(found)).unwrap_or(found).clone();
        for arrival in &mut task::parts_mut(&mut found).1.wakes {
            if arrival.of == *of {
                arrival.wake = Wake::Ended;
            }
        }
        rung.moved(found);
    }
}

/// Adds to `wakes` each of `older`, as one asked at its grant, before every other.
fn joined(wakes: &mut Wakes, older: &[Older]) {
    let older = (older.iter()).map(|(found, of, granted)| wakes::older(found, of, granted));
    wakes.requests.splice(0..0, older);
}

/// Returns the last call made of those `older`: how often it was made, and when it is made again, are
/// kept.
fn retried(older: &[Older], now: Time) -> Option<Called> {
    (older.iter())
        .filter(|(_, _, granted)| granted.owed.calls > 0)
        .max_by_key(|(_, _, granted)| granted.owed.calls)
        .map(|(found, of, granted)| Called {
            id: of.clone(),
            of: of.clone(),
            task: task::id(found).clone(),
            calls: granted.owed.calls,
            until: now,
            again: granted.owed.next.unwrap_or(now),
            through: Revision(0),
            charged: None,
        })
}

/// Returns the door a wake owed at `to` is called at, where one is open: the door of the
/// registration that serves `to` at the call (`acting::serving`), where its own card says what runs
/// there may be woken, and never another's; none where no registration that covers `to` opens one.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of `to`, a door or a card is not known; [`Stop::NotBuilt`] where
/// the registrations of several principals serve it, a pool; where the one that does opens its door
/// and its card says what runs there may not be woken, or it gave none; where its door pushes; or
/// where it opens none, and another registration that covers `to` does.
fn door(to: &Seat, round: &mut Round<'_>) -> Result<Option<Door>, Stop> {
    let holders = round.need::<kind::Holders>(to.clone())?;
    let serving = match acting::serving(to, holders).as_slice() {
        [] => return Ok(None),
        [one] => *one,
        [_, _, ..] => return Err(Stop::NotBuilt(NotBuilt(POOL))),
    };
    if let Some(at) = round.need::<kind::Door>(serving.id.clone())? {
        if !round
            .need::<kind::Card>(serving.id.clone())?
            .is_some_and(|card| wakeable(&card))
        {
            return Err(Stop::NotBuilt(NotBuilt(UNWAKEABLE)));
        }
        if at.carries == Carries::Push {
            return Err(Stop::NotBuilt(NotBuilt(PUSH)));
        }
        return Ok(Some(at.clone()));
    }
    for hold in holders {
        if let Hold::Live(live) = hold
            && let Holder::Principal(_) = live.holder
            && round.need::<kind::Door>(live.id.clone())?.is_some()
        {
            return Err(Stop::NotBuilt(NotBuilt(ELSEWHERE)));
        }
    }
    Ok(None)
}

/// Records in `rung` the call `calls` at `to`, at `door`, that of the registration that serves it, for
/// all that stands there, `newest` the last asked of it, and returns it, an `ok` to it counted to
/// `charged`: the plane's `wake` on the newest's task, stating the address and the attempt, its id
/// derived from what names the wake and the entry's place, and the call put there to be made, a reply
/// counting until the door's wait runs out (rules 7 and 9).
fn call(
    rung: &mut Rung,
    to: &Seat,
    newest: &Request,
    (calls, charged): (u32, Option<Principal>),
    door: &Door,
) -> Called {
    let declared = Declared {
        said: vec![Said::Seat(to.clone()), Said::Number(i64::from(calls))],
        ..Declared::default()
    };
    let (_, id) = rung.record(|place, now| {
        let count = u32::try_from(place.revision.0).unwrap_or(u32::MAX);
        let about = (&newest.task, &newest.of);
        named(Reaction::Wake, declared, (place, now), about, count)
    });
    let now = rung.now();
    let until = Time(now.0.saturating_add(door.wait.0));
    rung.call(Call {
        id: id.clone(),
        of: newest.of.clone(),
        key: to.clone(),
        door: door.clone(),
        attempt: calls,
        counts_until: until,
    });
    Called {
        id,
        of: newest.of.clone(),
        task: newest.task.clone(),
        calls,
        until,
        again: door::recalled(door, calls, now),
        through: newest.came.unwrap_or(Revision(0)),
        charged,
    }
}
