// SPDX-License-Identifier: Apache-2.0
//! Step 10 of a pass (§8.2), at doors that ring a bell (§8.4): what waits under a door is handed
//! from the door's own queue (`doors::queue`).
//!
//! First each key where what stands changed in the pass is keyed again, at its door: the key of a
//! hand whose wait ran out, of a task a deadline closed first there, and of each task the pass
//! meets due or moved back to its seat. The task first at such a key joins the door's queue where
//! the key's next attempt is due and no hand there is outstanding, and holds the attempt's time
//! where it is still to come (`queue::requeue`). Then the courier hands from the queue of each door
//! it touched, and of each door due because it has room and a queued task: oldest first, by the
//! place of the entry that made each, as step 10 hands what is due; never at a key that has a hand
//! outstanding, nor past the hands a door has at once, nor where it said `gone` at the key, nor
//! before the key's next attempt is due (rules 2, 4 and 9); at most [`HANDS`] of them, the rest
//! left for the next pass. It reads only the tasks it hands. A queued task that has since left its
//! key is dropped, and its key keyed again, before the courier hands on. A task several live doors
//! serve, a pool's, and one at a door that pushes, are held, and nothing is recorded of them.

use alloc::vec::Vec;

use crate::admit::entry::repeated;
use crate::doors::queue::requeue;
use crate::react::doors::{HANDS, Rung, counted, named, serving};
use crate::saying::task;
use crate::seats::door::{self, Next, Standing};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::hand::{Hands, Outstanding, Queued};
use crate::shape::ledger::{Id, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::Principal;
use crate::shape::seats::{Door, Hold, Holder};
use crate::shape::task::Task;

/// How often step 10 keys again the keys of the queued tasks it finds have left them, and hands on,
/// before it leaves the rest for the next pass.
const AGAIN: usize = 3;

/// Returns `rung` with each key touched so far keyed again at its door, after each of `placed`,
/// the tasks the pass meets due or moved, in the order of the places that made them, that waits at
/// its seat as the steps before left it, has touched its key at the live door that serves it. A
/// task several live doors serve, and one at a door that pushes, is held.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of a seat, a door, its hands, or what `queue::requeue` rests on
/// is not known.
pub fn queued(
    placed: &[(Task, usize)],
    mut rung: Rung,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let mut met = Vec::new();
    for (found, _) in placed {
        let found = rung.task(task::id(found)).unwrap_or(found).clone();
        if task::position(&found) != task::Position::Waiting {
            continue;
        }
        let seat = task::to(&found).clone();
        match serving(&seat, round) {
            Ok(Some((door, _))) => rung.touch_key(&door.registration, &seat),
            Ok(None) => {}
            Err(Stop::NotBuilt(NotBuilt(words))) => rung.hold(task::id(&found), words),
            Err(stop) => return Err(stop),
        }
        met.push(found);
    }
    rekeyed(rung, &met, round)
}

/// Returns `rung` with the keys touched at each door keyed again (`queue::requeue`), the tasks
/// the pass moved as it left them, and each of `met`, the tasks it met that it did not move, as
/// they are.
///
/// # Errors
///
/// As `queue::requeue`, and [`Stop::Ask`] where a door's hands are not known.
fn rekeyed(mut rung: Rung, met: &[Task], round: &mut Round<'_>) -> Result<Rung, Stop> {
    let now = rung.now();
    for registration in rung.touched() {
        rung.read_hands(&registration, round);
    }
    for registration in rung.touched() {
        let keys = rung.take_keys(&registration);
        if keys.is_empty() {
            continue;
        }
        let hands = rung.hands_of(&registration, round)?;
        let mut stepped = rung.tasks();
        for found in met {
            if !(stepped.iter()).any(|was| task::id(was) == task::id(found)) {
                stepped.push(found.clone());
            }
        }
        let ended = rung.ended();
        let requeued = requeue(&registration, (hands, &ended), &keys, &stepped, now, round)?;
        rung.put(&registration, requeued.hands);
        for found in requeued.moved {
            rung.moved(found);
        }
    }
    Ok(rung)
}

/// A door the courier hands from: its registration, the door, and its registrant.
struct Handing {
    /// The registration.
    registration: Id,
    /// The door.
    door: Door,
    /// Its registrant.
    principal: Principal,
}

/// Returns `rung` with step 10 recorded after what it holds: from the queue of each door it
/// touched, and of each door `due`, by its registration, that has room and a queued task, each
/// task read as the pass left it, else as `placed` has it, else as the store holds it, the
/// oldest tasks the doors have room for, at most [`HANDS`] in all, each the plane's `hand` stating
/// the door's registrant (§8.4, rules 1, 2, 4 and 9): the task, counted as handed there, and the
/// hand outstanding at its door. A queued task that has left its key, or whose key is no longer
/// ready, leaves the queue, and its key is keyed again.
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its registration, its hands, a task it would hand, the last hand at
/// a key, or what `queue::requeue` rests on, is not known.
pub fn drained(
    mut rung: Rung,
    (placed, due): (&[(Task, usize)], &[Id]),
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let met: Vec<Task> = placed.iter().map(|(found, _)| found.clone()).collect();
    let known = |rung: &Rung, id: &Id| {
        (rung
            .task(id)
            .or_else(|| met.iter().find(|found| task::id(found) == id)))
        .cloned()
    };
    let mut handed_so_far = 0;
    for _ in 0..AGAIN {
        let doors = doors(&rung, due, round)?;
        let picked = picked(&doors, &rung, HANDS.saturating_sub(handed_so_far), round)?;
        for (registration, queued) in &picked {
            if known(&rung, &queued.task).is_none() {
                round.read::<kind::Task>(queued.task.clone());
            }
            round.read::<kind::Keyed>((registration.clone(), queued.key.clone()));
        }
        let mut left = false;
        for (registration, queued) in picked {
            let Some(handing) = doors.iter().find(|door| door.registration == registration) else {
                continue;
            };
            let found = match known(&rung, &queued.task) {
                Some(found) => Some(found),
                None => round.need::<kind::Task>(queued.task.clone())?.clone(),
            };
            let mut hands = rung.hands_of(&registration, round)?;
            let last = rung.last(&registration, &queued.key, round)?;
            let standing = door::standing(&hands, &queued.key, last.as_ref(), rung.now());
            let ready = found.as_ref().is_some_and(|found| {
                task::position(found) == task::Position::Waiting && *task::to(found) == queued.key
            }) && standing == Standing::Ready;
            hands.queue.retain(|was| was.task != queued.task);
            let (Some(found), true) = (found, ready) else {
                rung.put(&registration, hands);
                rung.touch_key(&registration, &queued.key);
                left = true;
                continue;
            };
            let attempt = match door::next(last.as_ref()) {
                Next::Again { n, at: _ } => n,
                Next::First | Next::Never => 1,
            };
            rung = handed(rung, (handing, hands), &found, attempt);
            handed_so_far += 1;
        }
        if !left {
            break;
        }
        rung = rekeyed(rung, &met, round)?;
    }
    Ok(rung)
}

/// Returns each door the courier may hand from: each it touched, and each of `due` it did not,
/// whose door is open and registration live.
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its registration or its hands are not known.
fn doors(rung: &Rung, due: &[Id], round: &mut Round<'_>) -> Result<Vec<Handing>, Stop> {
    let mut registrations = rung.touched();
    for registration in due {
        if !registrations.contains(registration) {
            registrations.push(registration.clone());
        }
    }
    for registration in &registrations {
        round.read::<kind::Door>(registration.clone());
        round.read::<kind::Hold>(registration.clone());
        rung.read_hands(registration, round);
    }
    let mut doors = Vec::new();
    for registration in registrations {
        let Some(door) = round.need::<kind::Door>(registration.clone())?.clone() else {
            continue;
        };
        let principal = match round.need::<kind::Hold>(registration.clone())? {
            Some(Hold::Live(live)) => match &live.holder {
                Holder::Principal(principal) => principal.clone(),
                Holder::Seat(_) => continue,
            },
            Some(Hold::Ended(_)) | None => continue,
        };
        doors.push(Handing {
            registration,
            door,
            principal,
        });
    }
    Ok(doors)
}

/// Returns the queued tasks the doors have room for, each with its door's registration: the oldest
/// of each door's queue first, all in the order of the places that made them, at most `most`.
///
/// # Errors
///
/// [`Stop::Ask`] where a door's hands are not known.
fn picked(
    doors: &[Handing],
    rung: &Rung,
    most: usize,
    round: &mut Round<'_>,
) -> Result<Vec<(Id, Queued)>, Stop> {
    let mut picked: Vec<(Id, Queued)> = Vec::new();
    for handing in doors {
        let hands = rung.hands_of(&handing.registration, round)?;
        let at_once = usize::try_from(handing.door.at_once).unwrap_or(usize::MAX);
        let room = at_once.saturating_sub(hands.outstanding.len());
        picked.extend(
            (hands.queue.iter().take(room))
                .map(|queued| (handing.registration.clone(), queued.clone())),
        );
    }
    picked.sort_by_key(|(_, queued)| (queued.made, queued.effect));
    picked.truncate(most);
    Ok(picked)
}

/// Returns `rung` with `found` handed at the door of `handing`, whose hands are `hands`, as attempt
/// `attempt` at its key: the plane's `hand` stating the door's registrant, the task counted as
/// handed there and due at no time of its own, and the hand outstanding until its wait runs out.
fn handed(
    mut rung: Rung,
    (handing, mut hands): (&Handing, Hands),
    found: &Task,
    attempt: u32,
) -> Rung {
    let now = rung.now();
    let mut moved = found.clone();
    let counts = &mut task::parts_mut(&mut moved).1.hands;
    let count = counted(&mut counts.counts, &handing.principal);
    counts.next = None;
    let (place, id) = rung.record(|at, now| {
        let said = named(&handing.principal.0.0);
        repeated(Reaction::Hand, said, (at, now), &[task::id(found)], count)
    });
    hands.outstanding.push(Outstanding {
        id,
        at: place,
        task: task::id(found).clone(),
        key: task::to(found).clone(),
        door: handing.door.clone(),
        attempt,
        carries: handing.door.carries,
        counts_until: Time(now.0.saturating_add(handing.door.wait.0)),
    });
    rung.put(&handing.registration, hands);
    rung.moved(moved);
    rung
}
