// SPDX-License-Identifier: Apache-2.0
//! What is owed of wakes at an address (§6.7; §8.4, rule 7): which requests stand there, and when the
//! guard on wakes allows a call there for one of those who asked.
//!
//! A request stands until it is met, until a door answered a call made for it, or until a day has
//! passed since it was asked. It is met where what arrived is at its task's own seat and the task has
//! ended, or a turn there fetched the task after it came.
//!
//! The guard counts a wake at the door's `ok`, over a day, at its address and at its address and the
//! principal it is counted to. It allows a principal's wake there once no fold runs, the address's
//! wakes of the last day, with it, are within the line on wakes, and the principal's there, with it,
//! within its share of that line, compared exactly (§6.2). A line set to none holds nothing. The principal is the one the send is made by: a charter's
//! attribute of identity, and a grant's grantor, are not built.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use crate::rules::caps;
use crate::rules::guards::{self, Guard};
use crate::saying::{task, turn};
use crate::seats::door;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Appended, Fact, Grouped, Id, Measure, Revision, Time, Window};
use crate::shape::parties::Principal;
use crate::shape::rules::{Bound, Clause, Share};
use crate::shape::seats::wakes::{Looked, Request, Wakes};
use crate::shape::seats::{Region, Seat};
use crate::shape::task::{Deferral, Granted, Task, Wake};

/// The day the line on wakes and each share of it count over (§6.7).
pub const DAY: Time = Time(86_400);

/// The lines on wakes in force: the line on an address's wakes in a day, the fold, and a
/// principal's share of the first, each where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// How many wakes a door may answer at an address in a day.
    pub wakes: Option<u32>,
    /// How long after a door's `ok` no wake is called at its address.
    pub fold: Option<Time>,
    /// A principal's share of an address's wakes in a day.
    pub share: Option<Share>,
}

/// Returns the lines on wakes in force among `rules`.
///
/// # Errors
///
/// As `guards::line` for each line; [`Stop::Fault`] for a line of another shape than its guard's.
pub fn lines(rules: &[Clause]) -> Result<Lines, Stop> {
    let fold = match guards::line(rules, Guard::Fold)?.map(|line| &line.bound) {
        None => None,
        Some(Bound::Length(length)) => Some(*length),
        Some(
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Share(_),
        ) => {
            return Err(Stop::Fault(Fault(
                "a guard's line of another shape than its own",
            )));
        }
    };
    Ok(Lines {
        wakes: guards::count(rules, Guard::Wakes)?,
        fold,
        share: caps::share(rules, Guard::WakesShare)?,
    })
}

/// Returns the key of each sum a wake at `to` asked by `principal` at `now` rests on: its address's
/// wakes in the day, which say when the last was answered too, and the principal's there.
fn keys(to: &Seat, principal: &Principal, now: Time) -> [(Measure, Vec<Grouped>, Window, Time); 2] {
    let (measure, at, window, now) = day(to, now);
    let mine = (measure.clone(), caps::mine(to, principal), window, now);
    [(measure, at, window, now), mine]
}

/// Returns the key of the sum of the wakes counted at `to` over the day to `now`.
fn day(to: &Seat, now: Time) -> (Measure, Vec<Grouped>, Window, Time) {
    let window = Window::Rolling(DAY);
    (guards::measure(Guard::Wakes), caps::at(to), window, now)
}

/// Names the reads a wake at `to` asked by `principal` at `now` rests on: each sum it is decided by.
pub fn reads(to: &Seat, principal: &Principal, now: Time, round: &mut Round<'_>) {
    for key in keys(to, principal, now) {
        round.read::<kind::Sum>(key);
    }
}

/// Returns what the plane decides at `now` of a wake at `to` that `principal` asked for, under
/// `lines` (§6.7; §8.4, rule 7), and when it may be called: a fold after a door last answered there,
/// and once the day's wakes there, and its principal's share of them, have room for it.
///
/// # Errors
///
/// [`Stop::Ask`] where a sum it rests on is not known.
pub fn decide(
    lines: &Lines,
    to: &Seat,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Wake, Time), Stop> {
    let [day, mine] = keys(to, principal, now).map(|key| times(round.need::<kind::Sum>(key)));
    let (day, mine) = (day?, mine?);
    let folds = ends(&day, lines, now);
    let (guard, share) = match lines.wakes.map(u64::from) {
        None => (now, now),
        Some(line) => (
            room(&day, now, |count| count <= line),
            room(&mine, now, |count| {
                !lines
                    .share
                    .is_some_and(|share| share.passed_by(count, line))
            }),
        ),
    };
    let wake = if folds > now {
        Wake::Folded
    } else if guard > now {
        Wake::Deferred(Deferral::Guard)
    } else if share > now {
        Wake::Deferred(Deferral::Share)
    } else {
        Wake::Ended
    };
    Ok((wake, folds.max(guard).max(share).max(now)))
}

/// Returns when a fold begun after `asked` ends, `day` being the times of the wakes counted at an
/// address: `now` where none runs. An older store counted each wake at its grant, when nobody was
/// woken yet, so a wake it kept waits for no fold of its own grant.
fn since(day: &[Time], asked: Time, lines: &Lines, now: Time) -> Time {
    if day.last().is_none_or(|last| *last <= asked) {
        return now;
    }
    ends(day, lines, now).max(now)
}

/// Returns when the fold after the last of `day`, the times of the wakes counted at an address, ends.
fn ends(day: &[Time], lines: &Lines, now: Time) -> Time {
    let fold = lines.fold.unwrap_or(Time(0));
    (day.last()).map_or(now, |last| Time(last.0.saturating_add(fold.0)))
}

/// Returns the time of each wake counted in `sum`, in order.
fn times(sum: Result<&Vec<(Time, i64)>, Stop>) -> Result<Vec<Time>, Stop> {
    let mut times: Vec<Time> = sum?.iter().map(|(at, _)| *at).collect();
    times.sort_unstable();
    Ok(times)
}

/// Returns when a line has room for one more beside those counted at `times`: `now`, where `fits`
/// says it holds as they stand, else once the oldest that must have left the day have; never, where
/// it holds none at all.
fn room(times: &[Time], now: Time, fits: impl Fn(u64) -> bool) -> Time {
    let gone = (0..=times.len()).find(|gone| {
        fits(
            u64::try_from(times.len().saturating_sub(*gone))
                .unwrap_or(u64::MAX)
                .saturating_add(1),
        )
    });
    match gone {
        Some(0) => now,
        Some(gone) => (times.get(gone.saturating_sub(1)))
            .map_or(now, |last| Time(last.0.saturating_add(DAY.0))),
        None => door::AWAITED,
    }
}

/// Returns the id what is owed of wakes at `to` is kept under.
#[must_use]
pub fn key(to: &Seat) -> Id {
    let role = &to.role.0;
    Id(format!("wakes {} {role} {}", role.len(), to.point.0))
}

/// Returns what is kept of wakes at `to` where nothing is owed there.
#[must_use]
pub fn none(to: &Seat) -> Wakes {
    Wakes {
        id: key(to),
        to: to.clone(),
        requests: Vec::new(),
        called: None,
        next: door::AWAITED,
        moved: Revision(0),
    }
}

/// Returns when the plane looks at `wakes` next: as `looked` says, what is kept beside it, where no
/// act moved it since.
#[must_use]
pub fn next(wakes: &Wakes, looked: Option<&Looked>) -> Time {
    (looked.filter(|looked| looked.over == wakes.moved)).map_or(wakes.next, |looked| looked.next)
}

/// Returns the latest `wakes` is looked at: once a day has passed since its newest request was asked.
#[must_use]
pub fn latest(wakes: &Wakes) -> Time {
    (wakes.requests.iter().map(|request| request.asked).max())
        .map_or(door::AWAITED, |asked| Time(asked.0.saturating_add(DAY.0)))
}

/// Returns when another call may begin at `wakes` where the last is outstanding at `now`: after the time
/// by which a reply to it counts, however soon it fails, and whatever becomes of its registration; none
/// where none is outstanding.
#[must_use]
pub fn outstanding(wakes: &Wakes, now: Time) -> Option<Time> {
    (wakes.called.as_ref())
        .filter(|called| called.until >= now)
        .map(|called| Time(called.until.0.saturating_add(1)))
}

/// What the next call at an address waits for, where none is outstanding there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coming {
    /// When it may be made: once the guard allows it for one of the requests that stand, and, for what
    /// the last call was made for, the schedule of retries does.
    pub at: Time,
    /// Whether the guard allows by now a request that no call was made for, so that the schedule starts
    /// again.
    pub anew: bool,
    /// Whom it is counted to, were it made now: who asked first among those the guard allows.
    pub charged: Option<Principal>,
}

/// Returns what the next call at `wakes` waits for at `now`, by the guard on wakes under `lines` and by
/// the last call there: each of its requests stands, and none is outstanding; none where the task of
/// none of them has started. A request that says nobody who asked, an older store's, was let and
/// counted as it was granted: it waits for its retry, and for a fold begun since, alone.
///
/// # Errors
///
/// [`Stop::Ask`] where a sum is not known, all asked together.
pub fn coming(
    wakes: &Wakes,
    lines: &Lines,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Coming>, Stop> {
    let mut allowed: BTreeMap<&Principal, Time> = BTreeMap::new();
    let mut asks = false;
    for principal in (wakes.requests.iter()).filter_map(|request| request.by.as_ref()) {
        if allowed.contains_key(principal) {
            continue;
        }
        match decide(lines, &wakes.to, principal, now, round) {
            Ok((_, at)) => drop(allowed.insert(principal, at)),
            Err(Stop::Ask) => asks = true,
            Err(stop) => return Err(stop),
        }
    }
    if asks {
        return Err(Stop::Ask);
    }
    let day = times(round.need::<kind::Sum>(day(&wakes.to, now)))?;
    let mut coming: Option<Coming> = None;
    for request in &wakes.requests {
        let Some(came) = request.came else { continue };
        let by = request.by.as_ref();
        let lets = (by.and_then(|by| allowed.get(by)).copied())
            .unwrap_or_else(|| since(&day, request.asked, lines, now));
        let retry = (wakes.called.as_ref())
            .filter(|called| came <= called.through)
            .map(|called| called.again);
        let at = retry.map_or(lets, |again| again.max(lets));
        let (anew, charged) = (
            retry.is_none() && lets <= now,
            by.filter(|_| lets <= now).cloned(),
        );
        let found = coming.get_or_insert(Coming {
            at,
            anew,
            charged: None,
        });
        found.at = found.at.min(at);
        found.anew |= anew;
        if found.charged.is_none() {
            found.charged = charged;
        }
    }
    Ok(coming)
}

/// Returns `facts` of an act at `at` with each address at which a wake is owed under any of `regions`
/// due at `now`, and what no longer stands there dropped.
///
/// # Errors
///
/// As [`left`]; [`Stop::Ask`] where what is owed there is not known.
pub fn due(
    mut facts: Vec<Fact>,
    regions: &[Region],
    (at, now): (Revision, Time),
    round: &mut Round<'_>,
) -> Result<Vec<Fact>, Stop> {
    for region in regions {
        round.read::<kind::Waking>(region.clone());
    }
    let mut owed: Vec<Wakes> = Vec::new();
    for region in regions {
        for wakes in round.need::<kind::Waking>(region.clone())? {
            let moved = (facts.iter().filter_map(of).chain(&owed)).any(|by| by.id == wakes.id);
            if !wakes.requests.is_empty() && !moved {
                owed.push(wakes.clone());
            }
        }
    }
    let mut asks = false;
    for wakes in &mut owed {
        match left(wakes, |id| among(&facts, id), now, round) {
            Ok(()) => {}
            Err(Stop::Ask) => asks = true,
            Err(stop) => return Err(stop),
        }
        wakes.moved = at;
        wakes.next = if wakes.requests.is_empty() {
            door::AWAITED
        } else {
            now
        };
    }
    if asks {
        return Err(Stop::Ask);
    }
    facts.extend(owed.into_iter().map(Fact::Wakes));
    Ok(facts)
}

/// Returns the task `id` as `facts` hold it, where one of them is it.
#[must_use]
pub fn among(facts: &[Fact], id: &Id) -> Option<Task> {
    (facts.iter().filter_map(task::of))
        .find(|found| task::id(found) == id)
        .cloned()
}

// jscpd:ignore-start: a projection of the closed sum of facts, matched in full as the workspace asks
/// What is owed of wakes at an address, where `fact` is that.
#[must_use]
pub const fn of(fact: &Fact) -> Option<&Wakes> {
    match fact {
        Fact::Wakes(wakes) => Some(wakes),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_) => None,
    }
}
// jscpd:ignore-end

/// Returns whether `request` lapsed by `now`: a day has passed since it was asked (§8.4, rule 7).
#[must_use]
pub const fn lapsed(request: &Request, now: Time) -> bool {
    request.asked.0.saturating_add(DAY.0) <= now.0
}

/// Leaves in `wakes` what stands there at `now` alone, a task being as `moved` holds it, where it does:
/// what is written of an address keeps no request that is met or a day old.
///
/// # Errors
///
/// As [`standing`].
pub fn left(
    wakes: &mut Wakes,
    moved: impl Fn(&Id) -> Option<Task>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let standing = standing(wakes.requests.iter(), &wakes.to, moved, now, round)?;
    wakes.requests = standing.into_iter().cloned().collect();
    Ok(())
}

/// Names the reads that say which of the requests of `wakes` stand at `now`: the task of each, and the
/// turns that fetched it.
pub fn stand(wakes: &Wakes, now: Time, round: &mut Round<'_>) {
    for request in (wakes.requests.iter()).filter(|request| !lapsed(request, now)) {
        let found = round.read::<kind::Task>(request.task.clone());
        if found.is_some_and(|found| found.as_ref().is_some_and(taken)) {
            round.read::<kind::Shown>(request.task.clone());
        }
    }
}

/// Returns each of `requests` for a wake at `to` that stands at `now`, in their order; a task is as
/// `moved` holds it, where it does.
///
/// # Errors
///
/// [`Stop::Ask`] where a task, or the turns that fetched one, are not known: all are asked together.
pub fn standing<'r>(
    requests: impl Iterator<Item = &'r Request>,
    to: &Seat,
    moved: impl Fn(&Id) -> Option<Task>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<&'r Request>, Stop> {
    let mut standing = Vec::new();
    let mut asks = false;
    for request in requests.filter(|request| !lapsed(request, now)) {
        match met(request, to, &moved, round) {
            Ok(true) => {}
            Ok(false) => standing.push(request),
            Err(Stop::Ask) => asks = true,
            Err(stop) => return Err(stop),
        }
    }
    if asks { Err(Stop::Ask) } else { Ok(standing) }
}

/// Returns whether a turn may have fetched `found`: a holder has it, or had it.
fn taken(found: &Task) -> bool {
    task::custody(found).is_some() || !task::history(found).formers.is_empty()
}

/// Returns whether `request`, for a wake at `to`, is met: what arrived is at its task's own seat, and
/// the task has ended, or a turn there fetched it after the request came. One a store kept before an
/// address kept what is owed at it does not say when it came, and only the task's end meets it.
fn met(
    request: &Request,
    to: &Seat,
    moved: impl Fn(&Id) -> Option<Task>,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    let found = match moved(&request.task) {
        Some(found) => found,
        None => match round.need::<kind::Task>(request.task.clone())? {
            Some(found) => found.clone(),
            None => return Ok(true),
        },
    };
    if task::to(&found) != to {
        return Ok(false);
    }
    if task::position(&found) == task::Position::Closed {
        return Ok(true);
    }
    let Some(came) = (request.came).filter(|came| taken(&found) && *came > Revision(0)) else {
        return Ok(false);
    };
    let turns = round.need::<kind::Shown>(request.task.clone())?;
    Ok((turns.iter().flat_map(turn::fetched))
        .any(|fetched| fetched.task == request.task && fetched.revision >= came))
}

/// Returns the request a wake a store kept on the task `found` stands for, named by `of` and granted as
/// `granted` says: asked at its grant and counted to nobody, since the guard let it and counted it then;
/// it does not say when it came.
#[must_use]
pub fn older(found: &Task, of: &Id, granted: &Granted) -> Request {
    Request {
        of: of.clone(),
        task: task::id(found).clone(),
        asked: granted.at,
        came: Some(Revision(0)),
        by: None,
    }
}

/// Returns what a door's answer at `to` appends, to a call counted to `principal`: one in the day's count
/// at the address, and one at the address and the principal, where it is counted to one.
#[must_use]
pub fn counted(to: &Seat, principal: Option<&Principal>) -> Vec<Appended> {
    (core::iter::once(caps::at(to)).chain(principal.map(|principal| caps::mine(to, principal))))
        .map(|group| Appended {
            measure: guards::measure(Guard::Wakes),
            group,
            amount: 1,
        })
        .collect()
}
