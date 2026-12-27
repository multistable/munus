// SPDX-License-Identifier: Apache-2.0
//! Step 10 of a pass (§8.2), at doors that ring a bell (§8.4): what waits under a door is handed
//! from the door's own queue (`doors::queue`).
//!
//! First each key where what stands changed in the pass is keyed again, at its door: the key of a
//! hand whose wait ran out, of a task a deadline closed there, and of each task the pass meets due
//! or moved back to its seat. The task first at such a key joins the door's queue where the key's
//! next attempt is due and no hand there is outstanding, and holds the attempt's time where it is
//! still to come (`queue::requeue`). A task the pass meets due that falls due later by its own
//! clock was woken by its door's opening, and is written again, so that it falls due by its own
//! clock from then on and a door opened over a backlog builds its queue once. Then the courier
//! hands from the queue of each door it touched, and of each door due because it has room and a
//! queued task: oldest first, by the place of the entry that made each, as step 10 hands what is
//! due; never at a key that has a hand outstanding, nor past the hands a door has at once, nor
//! where it said `gone` at the key, nor before the key's next attempt is due (rules 2, 4 and 9);
//! nor a task whose deadline has come, which step 4 ends first, in a pass of its own where this one
//! was not given it (`apart`); at most [`super::HANDS`] of them, and one alone where the pass is over
//! one due thing, the rest left for the next pass. It reads only the tasks it may hand.
//! A queued task that has since left its key is dropped, however many have, in a fixed number of
//! rounds, the next still there handed, and its key keyed again; and a door that no longer hands
//! keeps no queue. A task several live doors serve, a pool's, and one at a door that pushes, are
//! held, and nothing is recorded of them.

use alloc::vec::Vec;

use crate::admit::entry::repeated;
use crate::doors::queue::{requeue, waits_at};
use crate::ledger::keys;
use crate::react::doors::{Rung, counted, named, serving};
use crate::saying::task;
use crate::seats::door::{self, Next, Standing};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::hand::{Hands, Outstanding, Queued};
use crate::shape::ledger::{Id, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::Principal;
use crate::shape::seats::{Door, Hold, Holder};
use crate::shape::task::Task;
use crate::time::deadline;

/// What step 10 reads of a door's queue: first as many of its tasks as the door has room for;
/// then, where one of those has left its key, every task left in the queue, so that the courier
/// hands the next still there however many have left, in a fixed number of rounds; and, once the
/// keys of those that left are keyed again, as many again of what joined the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// As many as the door has room for.
    Room,
    /// Every task left in the queue of a door one of whose tasks has left its key.
    Rest,
    /// As many as the door has room for, after the keys of those that left are keyed again: a task
    /// not ready is left in the queue, for the next pass.
    Rejoined,
    /// As many as the door has room for at the keys of what the pass met alone, just keyed again,
    /// whatever else its queue holds: a task not ready is left in the queue, for the door's turn.
    Own,
}

/// What step 10 has met so far: the tasks the pass meets due or moved, the queued tasks it found
/// had left their keys, each with its door's registration, the queued tasks it has tried, and how
/// many it has handed.
struct Drain {
    /// The tasks the pass meets due or moved.
    met: Vec<Task>,
    /// The queued tasks found to have left their keys.
    left: Vec<(Id, Queued)>,
    /// The queued tasks tried.
    tried: Vec<Id>,
    /// How many it has handed.
    handed: usize,
    /// The most it hands.
    most: usize,
}

/// Returns `rung` with each key touched so far keyed again at its door, after each of `placed`,
/// the tasks the pass meets due or moved, in the order of the places that made them, that waits at
/// its seat as the steps before left it, has touched its key at the live door that serves it; and
/// each of those the pass met due but did not move, though it falls due later by its own clock,
/// written again as it is, since its door's opening woke it. A task several live doors serve, and
/// one at a door that pushes, is held.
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
    let mut asks = false;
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
            Err(Stop::Ask) => asks = true,
            Err(stop) => return Err(stop),
        }
        met.push(found);
    }
    if asks {
        return Err(Stop::Ask);
    }
    let mut rung = rekeyed(rung, &met, round)?;
    let now = rung.now();
    for found in &met {
        if rung.task(task::id(found)).is_none() && keys::due(found).is_none_or(|due| due > now) {
            rung.moved(found.clone());
        }
    }
    Ok(rung)
}

/// Returns `rung` with the keys touched at each door keyed again (`queue::requeue`), the tasks
/// the pass moved as it left them, and each of `met`, the tasks it met that it did not move, as
/// they are. What each door rests on is asked beside what the others do, so that the rounds do not
/// grow with the doors: nothing is returned until all of it is known.
///
/// # Errors
///
/// As `queue::requeue`, and [`Stop::Ask`] where a door's hands are not known.
fn rekeyed(mut rung: Rung, met: &[Task], round: &mut Round<'_>) -> Result<Rung, Stop> {
    let now = rung.now();
    for registration in rung.touched() {
        rung.read_hands(&registration, round);
    }
    let mut asks = false;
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
        let requeued = match requeue(
            &registration,
            (hands, &ended),
            &keys,
            (&stepped, &[]),
            now,
            round,
        ) {
            Ok(requeued) => requeued,
            Err(Stop::Ask) => {
                asks = true;
                continue;
            }
            Err(stop) => return Err(stop),
        };
        rung.put(&registration, requeued.hands);
        for found in requeued.moved {
            rung.moved(found);
        }
    }
    if asks {
        return Err(Stop::Ask);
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
/// oldest tasks the doors have room for, at most `most` in all, each the plane's `hand` stating
/// the door's registrant (§8.4, rules 1, 2, 4 and 9): the task, counted as handed there, and the
/// hand outstanding at its door. A queued task that has left its key, or whose key is no longer
/// ready, leaves the queue, however many have, and its key is keyed again; the next still there
/// is handed in its stead ([`Stage`]).
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its registration, its hands, a task it would hand, the last hand at
/// a key, or what `queue::requeue` rests on, is not known.
pub fn drained(
    rung: Rung,
    (placed, due): (&[(Task, usize)], &[Id]),
    most: usize,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let (rung, doors) = doors(rung, due, round)?;
    let met = placed.iter().map(|(found, _)| found.clone()).collect();
    let mut drain = Drain::over(met, most);
    let mut rung = drain.stage(rung, &doors, Stage::Room, round)?;
    if drain.left.is_empty() {
        return Ok(rung);
    }
    rung = drain.stage(rung, &doors, Stage::Rest, round)?;
    for (registration, queued) in &drain.left {
        rung.touch_key(registration, &queued.key);
    }
    let rung = rekeyed(rung, &drain.met, round)?;
    drain.stage(rung, &doors, Stage::Rejoined, round)
}

/// Returns `rung` with step 10 recorded after what it holds for `placed` alone, the task a pass
/// over one due thing is over: the first at its key handed where its door has room, and nothing
/// else read of the door's queue, which is the door's own turn ([`drained`]).
///
/// # Errors
///
/// As [`drained`].
pub fn own(rung: Rung, placed: &[(Task, usize)], round: &mut Round<'_>) -> Result<Rung, Stop> {
    let (rung, doors) = doors(rung, &[], round)?;
    let met = placed.iter().map(|(found, _)| found.clone()).collect();
    Drain::over(met, 1).stage(rung, &doors, Stage::Own, round)
}

impl Drain {
    /// A drain that has met `met` and done nothing yet, and hands at most `most`.
    const fn over(met: Vec<Task>, most: usize) -> Self {
        Self {
            met,
            left: Vec::new(),
            tried: Vec::new(),
            handed: 0,
            most,
        }
    }

    /// Returns `rung` with what `stage` reads of the queues of `doors` handed where it is ready,
    /// oldest first, and, but at [`Stage::Rejoined`] and [`Stage::Own`], each queued task that has
    /// left its key, or whose key is no longer ready, out of its queue and kept in `left`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where a door's hands, a task it would hand or the last hand at a key is not
    /// known.
    fn stage(
        &mut self,
        mut rung: Rung,
        doors: &[Handing],
        stage: Stage,
        round: &mut Round<'_>,
    ) -> Result<Rung, Stop> {
        let most = self.most.saturating_sub(self.handed);
        let picked = picked(doors, &rung, (stage, self), most, round)?;
        for (registration, queued) in &picked {
            if self.known(&rung, &queued.task).is_none() {
                round.read::<kind::Task>(queued.task.clone());
            }
            round.read::<kind::Keyed>((registration.clone(), queued.key.clone()));
        }
        for (registration, queued) in picked {
            self.tried.push(queued.task.clone());
            let Some(handing) = doors.iter().find(|door| door.registration == registration) else {
                continue;
            };
            let mut hands = rung.hands_of(&registration, round)?;
            let room = usize::try_from(handing.door.at_once).unwrap_or(usize::MAX);
            if hands.outstanding.len() >= room || self.handed >= self.most {
                continue;
            }
            let found = match self.known(&rung, &queued.task) {
                Some(found) => Some(found),
                None => round.need::<kind::Task>(queued.task.clone())?.clone(),
            };
            let last = rung.last(&registration, &queued.key, round)?;
            let standing = door::standing(&hands, &queued.key, last.as_ref(), rung.now());
            let ready = standing == Standing::Ready
                && (found.as_ref()).is_some_and(|found| {
                    waits_at(found, &queued.key) && deadline::come(found, rung.now()).is_none()
                });
            match (found, ready) {
                (Some(found), true) => {
                    hands.queue.retain(|was| was.task != queued.task);
                    let attempt = match door::next(last.as_ref()) {
                        Next::Again { n, at: _ } => n,
                        Next::First | Next::Never => 1,
                    };
                    rung = handed(rung, (handing, hands), &found, attempt);
                    self.handed += 1;
                }
                _ if matches!(stage, Stage::Rejoined | Stage::Own) => {}
                _ => {
                    hands.queue.retain(|was| was.task != queued.task);
                    rung.put(&registration, hands);
                    self.left.push((registration, queued));
                }
            }
        }
        Ok(rung)
    }

    /// Whether what it met waits at the key of `queued`, or did.
    fn meets(&self, queued: &Queued) -> bool {
        (self.met.iter()).any(|found| *task::to(found) == queued.key)
    }

    /// The task `id` as the pass left it, else as it met it, where it did either.
    fn known(&self, rung: &Rung, id: &Id) -> Option<Task> {
        (rung.task(id))
            .or_else(|| self.met.iter().find(|found| task::id(found) == id))
            .cloned()
    }
}

/// Returns `rung`, and each door the courier may hand from: each it touched, and each of `due` it
/// did not, whose door is open and registration live. A door of these that is not, the door
/// closed or its registration ended, hands no more, and keeps no queue.
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its registration or its hands are not known.
fn doors(mut rung: Rung, due: &[Id], round: &mut Round<'_>) -> Result<(Rung, Vec<Handing>), Stop> {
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
        let door = round.need::<kind::Door>(registration.clone())?.clone();
        let principal = match round.need::<kind::Hold>(registration.clone())? {
            Some(Hold::Live(live)) => match &live.holder {
                Holder::Principal(principal) => Some(principal.clone()),
                Holder::Seat(_) => None,
            },
            Some(Hold::Ended(_)) | None => None,
        };
        let (Some(door), Some(principal)) = (door, principal) else {
            let mut hands = rung.hands_of(&registration, round)?;
            if !hands.queue.is_empty() {
                hands.queue.clear();
                rung.put(&registration, hands);
            }
            continue;
        };
        doors.push(Handing {
            registration,
            door,
            principal,
        });
    }
    Ok((rung, doors))
}

/// Returns the queued tasks the doors may hand at `stage` of `drain`, each with its door's
/// registration, all in the order of the places that made them, none that it tried: at
/// [`Stage::Room`] and [`Stage::Rejoined`], the oldest of each door's queue, as many as it has room
/// for, at most `most` in all; at [`Stage::Own`], the same of the keys of what it met; at
/// [`Stage::Rest`], every task left in the queue of each door of which a task has left its key.
///
/// # Errors
///
/// [`Stop::Ask`] where a door's hands are not known.
fn picked(
    doors: &[Handing],
    rung: &Rung,
    (stage, drain): (Stage, &Drain),
    most: usize,
    round: &mut Round<'_>,
) -> Result<Vec<(Id, Queued)>, Stop> {
    let mut picked: Vec<(Id, Queued)> = Vec::new();
    for handing in doors {
        let hands = rung.hands_of(&handing.registration, round)?;
        let at_once = usize::try_from(handing.door.at_once).unwrap_or(usize::MAX);
        let room = at_once.saturating_sub(hands.outstanding.len());
        let queued = (hands.queue.iter())
            .filter(|queued| !drain.tried.contains(&queued.task))
            .filter(|queued| stage != Stage::Own || drain.meets(queued));
        let take = match stage {
            Stage::Room | Stage::Rejoined | Stage::Own => room,
            Stage::Rest if (drain.left.iter()).any(|(door, _)| *door == handing.registration) => {
                usize::MAX
            }
            Stage::Rest => 0,
        };
        picked.extend(
            (queued.take(take)).map(|queued| (handing.registration.clone(), queued.clone())),
        );
    }
    picked.sort_by_key(|(_, queued)| (queued.made, queued.effect));
    if stage != Stage::Rest {
        picked.truncate(most);
    }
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
