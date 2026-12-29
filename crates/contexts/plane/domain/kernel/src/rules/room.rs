// SPDX-License-Identifier: Apache-2.0
//! What wakes a task gated at a cap (§6.7; §8.2, step 7). A gated task starts at the courier's
//! pass once its address and its principal's share have room for it, and it falls due only when
//! room may have come, never at every pass: it sleeps from its opening, where its address or its
//! principal's share had none, and again at each pass that finds none for it (`react::gated`).
//!
//! A step that frees a place at an address, a task there unattended before it and not after, closed
//! or taken on, wakes the tasks gated there where the address, or the share of the principal whose
//! task it freed, had no room before the step and has room after it: each is due at once, as the
//! step leaves it, found within its seat by one read ([`kind::Capped`]). A place freed where there
//! was room already wakes nothing, since no task gated there waited for it; and a step that frees
//! a place at an address with no task gated there reads no more than that count. A step that puts
//! a clause, which may raise a cap or a share, wakes every task gated in its space. So a pass reads
//! a gated task once for each time room may have come for it.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::rules::caps;
use crate::rules::guards::{self, Guard};
use crate::rules::wakes;
use crate::saying::task;
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Fact, Grouped, Revision, Space, Time};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;
use crate::shape::seats::{Region, Seat};
use crate::shape::task::Task;

/// Returns each task gated at a cap of a seat `region` covers among `facts`, in their order: what
/// the store's read by overlap of regions finds within those seats.
#[must_use]
pub fn capped<'a>(facts: impl Iterator<Item = &'a Fact>, region: &Region) -> Vec<Task> {
    facts
        .filter_map(task::of)
        .filter(|found| task::position(found) == task::Position::Gated)
        .filter(|found| crate::seats::region::covers(region, task::to(found)))
        .cloned()
        .collect()
}

/// Names, in a decider's first half, the one read a step that may free a place at `seat` rests on
/// before any other: the count of tasks gated there at `now`, so that a step that frees a place
/// takes no round more for it.
pub fn reads(seat: &Seat, now: Time, round: &mut Round<'_>) {
    round.read::<kind::Measure>((guards::measure(Guard::Gated), caps::at(seat), now));
}

/// Returns each task of a step's `facts` that it takes out of its address's unattended tasks, as it
/// stood before the step: one unattended then, and neither unattended nor gated now, closed or
/// taken on.
///
/// # Errors
///
/// [`Stop::Ask`] where such a task as it stood is not known.
pub fn freed<'a>(facts: &[Fact], round: &mut Round<'a>) -> Result<Vec<&'a Task>, Stop> {
    let moved: Vec<&Task> = (facts.iter().filter_map(task::of))
        .filter(|found| !task::unattended(found))
        .filter(|found| task::position(found) != task::Position::Gated)
        .collect();
    for found in &moved {
        round.read::<kind::Task>(task::id(found).clone());
    }
    let mut freed = Vec::new();
    for found in moved {
        if let Some(was) = round.need::<kind::Task>(task::id(found).clone())?
            && task::unattended(was)
        {
            freed.push(was);
        }
    }
    Ok(freed)
}

/// Returns a step's `facts` with each task gated at an address where the tasks `freed`, as they
/// stood before the step, bring room ([`roomed`]) woken at `now`: each that sleeps is due at once,
/// unless the step moved it already.
///
/// # Errors
///
/// As [`roomed`].
pub fn woken(
    freed: &[&Task],
    facts: Vec<Fact>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<Fact>, Stop> {
    let gated = roomed(freed, now, round)?;
    Ok(awake(facts, &gated, now))
}

/// Returns the regions of `space`: every seat of each role it declares.
///
/// # Errors
///
/// [`Stop::Ask`] where the roles the space declares are not known.
pub fn regions(space: &Space, round: &mut Round<'_>) -> Result<Vec<Region>, Stop> {
    Ok((round.need::<kind::Roles>(())?.iter())
        .map(|role| Region::All {
            space: space.clone(),
            role: role.clone(),
        })
        .collect())
}

/// Returns a step's `facts` with every task gated in `space` woken at `now`, where the step puts a
/// clause: a line it puts may raise a cap or a share, and bring room at any address, so each task
/// gated at a seat of any role the space declares that sleeps is due at once, unless the step moved
/// it already; and, where it is a line on wakes, so is each address at which a wake is owed
/// (§8.4, rule 7).
///
/// # Errors
///
/// [`Stop::Ask`] where the roles the space declares, the tasks gated at their seats, or what is owed
/// there, are not known.
pub fn ruled(
    facts: Vec<Fact>,
    space: &Space,
    (at, now): (Revision, Time),
    round: &mut Round<'_>,
) -> Result<Vec<Fact>, Stop> {
    if !facts.iter().any(|fact| matches!(fact, Fact::Clause(_))) {
        return Ok(facts);
    }
    let regions = regions(space, round)?;
    let waking = facts.iter().any(|fact| {
        matches!(fact, Fact::Clause(clause) if matches!(
            Guard::named(&clause.name.0),
            Some(Guard::Wakes | Guard::Fold | Guard::WakesShare)
        ))
    });
    let gated = gated_in(&regions, round)?;
    let facts = awake(facts, &gated, now);
    if waking {
        return wakes::due(facts, &regions, (at, now), round);
    }
    Ok(facts)
}

/// Returns a step's `facts` with each of the tasks `gated` that sleeps woken at `now`, due at once,
/// unless the step moved it already.
fn awake(mut facts: Vec<Fact>, gated: &[&Task], now: Time) -> Vec<Fact> {
    for found in gated {
        let id = task::id(found);
        let moved = (facts.iter().filter_map(task::of)).any(|was| task::id(was) == id);
        if moved || task::history(found).hands.next.is_some() {
            continue;
        }
        let mut woken = (*found).clone();
        task::parts_mut(&mut woken).1.hands.next = Some(now);
        facts.push(Fact::Task(woken));
    }
    facts
}

/// Returns each task gated at an address where the tasks `freed`, as they stood before a step,
/// free places and so bring room where there was none: where the address, or the share of the
/// principal whose task freed one, had no room before the step and has room after it, as the
/// store's counts at `now` say, each task gated there, as the store holds it.
///
/// # Errors
///
/// [`Stop::Ask`] where a count, the clauses that bound a send, or the tasks gated at an address are
/// not known; [`Stop::Fault`] for a count below 0.
pub fn roomed<'a>(
    freed: &[&Task],
    now: Time,
    round: &mut Round<'a>,
) -> Result<Vec<&'a Task>, Stop> {
    let mut places: BTreeMap<(&Seat, Option<&Principal>), i64> = BTreeMap::new();
    for found in freed {
        let principal = crate::parties::principal(&task::envelope(found).source.author);
        let place = places.entry((task::to(found), principal)).or_default();
        *place = place.saturating_add(1);
    }
    let gated = guards::measure(Guard::Gated);
    let mut seats: Vec<&Seat> = places.keys().map(|(seat, _)| *seat).collect();
    seats.dedup();
    for seat in &seats {
        reads(seat, now, round);
    }
    let mut waiting = Vec::new();
    for seat in seats {
        if *round.need::<kind::Measure>((gated.clone(), caps::at(seat), now))? > 0 {
            waiting.push(seat);
        }
    }
    let rooms: Vec<Room<'_>> = (waiting.into_iter())
        .map(|seat| Room::of(seat, &places, now, round))
        .collect();
    let mut came = Vec::new();
    for room in rooms {
        let seat = room.seat;
        if room.came(now, round)? {
            came.push(seat);
        }
    }
    let regions: Vec<Region> = (came.into_iter().cloned()).map(Region::Seat).collect();
    gated_in(&regions, round)
}

/// Returns each task gated at a cap of a seat one of `regions` covers, as the store holds it.
///
/// # Errors
///
/// [`Stop::Ask`] where the tasks gated in a region are not known.
fn gated_in<'a>(regions: &[Region], round: &mut Round<'a>) -> Result<Vec<&'a Task>, Stop> {
    for region in regions {
        round.read::<kind::Capped>(region.clone());
    }
    let mut gated = Vec::new();
    for region in regions {
        gated.extend(round.need::<kind::Capped>(region.clone())?);
    }
    Ok(gated)
}

/// The room a step makes at an address where tasks wait gated: what each principal whose tasks it
/// frees there frees, and the reads that say whether that brings room where there was none.
struct Room<'s> {
    /// The address.
    seat: &'s Seat,
    /// The group of each principal's share of its cap, where the task freed has a principal, with
    /// how many places that principal's tasks free.
    mine: Vec<(Option<Vec<Grouped>>, i64)>,
}

impl<'s> Room<'s> {
    /// Returns the room the step makes at `seat`, `places` saying how many places each principal's
    /// tasks free at each address, and names its reads at `now`: the clauses that bound a send in
    /// the seat's space, and the count of unattended tasks at the seat and each such principal's.
    fn of(
        seat: &'s Seat,
        places: &BTreeMap<(&Seat, Option<&Principal>), i64>,
        now: Time,
        round: &mut Round<'_>,
    ) -> Self {
        let mine: Vec<(Option<Vec<Grouped>>, i64)> = (places.iter())
            .filter(|((at, _), _)| *at == seat)
            .map(|((_, principal), freed)| {
                (
                    principal.map(|principal| caps::mine(seat, principal)),
                    *freed,
                )
            })
            .collect();
        let unattended = guards::measure(Guard::Unattended);
        round.read::<kind::Rules>((Scope::Space(seat.space.clone()), Act::Send));
        round.read::<kind::Measure>((unattended.clone(), caps::at(seat), now));
        for group in mine.iter().filter_map(|(group, _)| group.clone()) {
            round.read::<kind::Measure>((unattended.clone(), group, now));
        }
        Self { seat, mine }
    }

    /// Returns whether the step brings room to the seat for a task like one of the principals'
    /// whose tasks it frees there, where there was none: under the clauses, its count of
    /// unattended tasks, and each such principal's, as the store answers them, has none, and
    /// that count less what the step frees has. Where those clauses hold a line the kernel has not
    /// built, it says no: the pass holds what is gated there.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where a count or the clauses are not known; [`Stop::Fault`] for a count below
    /// 0.
    fn came(self, now: Time, round: &mut Round<'_>) -> Result<bool, Stop> {
        let unattended = guards::measure(Guard::Unattended);
        let scope = (Scope::Space(self.seat.space.clone()), Act::Send);
        let lines = match caps::lines(round.need::<kind::Rules>(scope)?) {
            Ok(lines) => lines,
            Err(Stop::NotBuilt(NotBuilt(_))) => return Ok(false),
            Err(other) => return Err(other),
        };
        let at = caps::at(self.seat);
        let count = *round.need::<kind::Measure>((unattended.clone(), at, now))?;
        let all: i64 = self.mine.iter().map(|(_, freed)| freed).sum();
        for (group, freed) in self.mine {
            let own = match group {
                Some(group) => {
                    Some(*round.need::<kind::Measure>((unattended.clone(), group, now))?)
                }
                None => None,
            };
            let before = caps::room(&lines, count, own)?;
            let after = caps::room(
                &lines,
                count.saturating_sub(all).max(0),
                own.map(|own| own.saturating_sub(freed).max(0)),
            )?;
            if !before && after {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
