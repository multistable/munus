// SPDX-License-Identifier: Apache-2.0
//! The doors at a send's addresses (§8.4): a task a send opens at a seat that a live door serves is
//! keyed at it, as `doors::queue` keeps a door's queue: first at a key whose next attempt is due
//! and which no hand there holds, it joins the door's queue, which the courier hands from at its
//! next pass (§8.2, step 10); first at a key that waits to be tried again, it falls due then;
//! behind another at its key, at a key with a hand outstanding, or where the door said `gone`
//! there (rule 2), it holds no due time of its own. A card at the address that says what
//! runs at its registration may be woken stops the send as not built: a wake is not.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::door::{self, Standing};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::hand::{Hands, Queued};
use crate::shape::ledger::{Bookmark, Fact, Id, Time};
use crate::shape::seats::{Hold, Seat, Waking};
use crate::shape::task::Task;

/// Names the reads the doors at `to`, whose holders are `holders`, rest on: for each registration
/// among them, its door, its card and the last hand ended at the key `to`, and, where it has a
/// door, its hands.
pub fn reads(to: &Seat, holders: &[Hold], round: &mut Round<'_>) {
    for registration in holders.iter().filter_map(super::registration) {
        let door = round.read::<kind::Door>(registration.clone());
        round.read::<kind::Card>(registration.clone());
        round.read::<kind::Keyed>((registration.clone(), to.clone()));
        if let Some(Some(_)) = door {
            round.read::<kind::Hands>(registration.clone());
        }
    }
}

/// How a task a send opens at an address is keyed at its doors.
#[derive(Clone, Debug)]
pub enum Served {
    /// One live door serves it: its registration, its hands, and where its key stands.
    Door(Id, Hands, Standing),
    /// Several do, a pool's: when the first of them may hand it (`door::when`), which the courier's
    /// pass meets and holds as not built.
    Pool(Option<Time>),
}

/// Returns each of `addresses` that a live door serves, with how a task opened there is keyed at
/// it (§8.4, rules 2, 4 and 9).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] where a card at a
/// door there says what runs at it may be woken.
pub fn served(
    addresses: &[Seat],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<(Seat, Served)>, Stop> {
    let mut served: Vec<(Seat, Served)> = Vec::new();
    for to in addresses {
        let holders = round.need::<kind::Holders>(to.clone())?;
        let mut doors = Vec::new();
        for registration in holders.iter().filter_map(super::registration) {
            let card = round.need::<kind::Card>(registration.clone())?;
            if card.is_some_and(|card| card.waking != Waking::Not) {
                return Err(Stop::NotBuilt(NotBuilt(
                    "a wake, where a registration's card at the address says it may be woken",
                )));
            }
            let Some(opened) = round.need::<kind::Door>(registration.clone())?.clone() else {
                continue;
            };
            let hands = round.need::<kind::Hands>(registration.clone())?.clone();
            let last = round
                .need::<kind::Keyed>((registration.clone(), to.clone()))?
                .clone();
            doors.push((registration.clone(), opened, hands, last));
        }
        match doors.as_slice() {
            [] => {}
            [(registration, _, hands, last)] => {
                let standing = door::standing(hands, to, last.as_ref(), now);
                served.push((
                    to.clone(),
                    Served::Door(registration.clone(), hands.clone(), standing),
                ));
            }
            [_, _, ..] => {
                let when = (doors.iter())
                    .filter_map(|(_, opened, hands, last)| {
                        door::when(opened, hands, to, last.as_ref(), now)
                    })
                    .min();
                served.push((to.clone(), Served::Pool(when)));
            }
        }
    }
    Ok(served)
}

/// Returns `verdict` with each task it opens waiting at an address of `served` keyed at its door
/// at `now`: the first at a key whose next attempt is due, and which no hand there holds, joins the
/// door's queue, in the order of its place among the send's effects, and holds no due time; one at
/// a key whose next attempt is still to come holds that attempt's time; one behind another at its
/// key, or at a key with a hand outstanding, or where the door said `gone`, holds none. A door's
/// hands are written only where a task joins its queue.
#[must_use]
pub fn handed(mut verdict: Verdict, served: &[(Seat, Served)], now: Time) -> Verdict {
    let made = verdict.act.as_ref().ok().map(|entry| {
        let place = Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        };
        (place, entry.effects.clone())
    });
    let mut doors: Vec<(Id, Hands)> = Vec::new();
    for fact in &mut verdict.facts {
        let Fact::Task(found @ Task::Waiting(_)) = fact else {
            continue;
        };
        let Some((to, how)) = served.iter().find(|(seat, _)| seat == task::to(found)) else {
            continue;
        };
        let when = match how {
            Served::Pool(when) => *when,
            Served::Door(_, _, Standing::Again(at)) => Some(*at),
            Served::Door(_, _, Standing::Busy | Standing::Gone) => None,
            Served::Door(registration, hands, Standing::Ready) => {
                let queued = (doors.iter())
                    .find(|(door, _)| door == registration)
                    .map_or(hands, |(_, hands)| hands);
                let joins = !queued.queue.iter().any(|queued| queued.key == *to);
                if let (true, Some((place, effects))) = (joins, made.as_ref()) {
                    let effect = effects
                        .iter()
                        .position(|effect| effect.fact == *task::id(found));
                    let joined = Queued {
                        task: task::id(found).clone(),
                        key: to.clone(),
                        made: *place,
                        effect: effect
                            .and_then(|at| u32::try_from(at).ok())
                            .unwrap_or(u32::MAX),
                        since: now,
                    };
                    if let Some((_, hands)) =
                        doors.iter_mut().find(|(door, _)| door == registration)
                    {
                        hands.queue.push(joined);
                    } else {
                        let mut hands = hands.clone();
                        hands.queue.push(joined);
                        doors.push((registration.clone(), hands));
                    }
                }
                None
            }
        };
        task::parts_mut(found).1.hands.next = when;
    }
    for (_, hands) in &mut doors {
        hands
            .queue
            .sort_by_key(|queued| (queued.made, queued.effect));
    }
    verdict.doors.extend(doors);
    verdict
}
