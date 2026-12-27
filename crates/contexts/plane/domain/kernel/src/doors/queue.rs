// SPDX-License-Identifier: Apache-2.0
//! A door's own queue (§8.2, step 10; §8.4, rules 2, 4 and 9): which task a door hands next, kept
//! so that what a door decides costs it no more for every key it covers.
//!
//! A door hands a key's tasks one at a time, in the order of the key's head, so only the task first
//! at a key may be handed next, and only once the key's next attempt is due and no hand there is
//! outstanding. Such a task is in the door's queue, ordered as the courier orders what it hands,
//! by the place of the entry that made it, and holds no due time of its own: the door's row falls
//! due at once while the door has room and its queue holds a task (`seats::door::due`), and the
//! courier hands from the queue, oldest first, reading only what it hands. The task first at a key
//! whose next attempt is still to come holds that attempt's time; the one at a key with a hand
//! outstanding, or where the door said `gone`, and each task behind the first, hold none.
//!
//! A step that changes where a key stands keys that key again, and that key alone (`requeue`),
//! by one read of what waits within its seat: a hand made, ended or run out there, a reply, a take,
//! an act that takes the first task out of its key's queue ([`moved`]), a deadline, or a task back
//! at its seat. What the door's capacity holds back is never keyed again at a hand: when a hand
//! ends, the door's room makes the door, not every task it holds back, due. So a bell reads and
//! writes the same whatever the number of keys the door covers. A task in the queue that has since
//! left its key is dropped where the courier meets it, and its key is keyed again then.
//!
//! The queue is scheduling alone: which task a door hands, and when, is what §8.2's step 10 and
//! §8.4 say, and no reading shows the queue.

use alloc::vec::Vec;

use crate::doors::returned::{back, ends, put};
use crate::saying::task;
use crate::seats::door::{self, Standing};
use crate::shape::ask::{Fault, Round, Stop, Verdict, kind};
use crate::shape::hand::{Ended, Hands, Queued};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::seats::{Hold, Holder, Region, Seat};
use crate::shape::task::Task;

/// Returns `verdict` with each key from which its act took a task first there at a door, closing
/// it, taking it or setting it aside, keyed again at each door that serves the key (`requeue`): the
/// task's entry leaves the door's queue in the act's own step, the next first there joins it where
/// it may, and the tasks the act moved stand as it left them. A task is first at its key where the
/// door's queue holds it, or where it held the time of its key's next attempt. A door whose hands
/// the act moved already, a hand of a task it took ended there (`taken`), is keyed again from them.
/// A task behind another at its key, or at a seat no door serves, moves nothing there.
///
/// A key at which the act leaves a task waiting that it did not open (`returned::back`) is keyed
/// again too, whether the act puts it back to wait or writes again one that waited, and whether or
/// not a door has handed it before: the courier hands each task that waits at its seat where one is
/// due (§8.2, step 10). The act writes the task with the due time it keeps, so what a door's
/// opening made due before the courier passed (`open`) would be lost, were it not keyed here. It is
/// keyed at the one door that serves it once the act has landed, so not at a door whose
/// registration the act ends. Where none does, the task is due no hand, until a door opens over it
/// (`open`); where several do, a pool, or where the act says itself when it is next due, it is left
/// as the act left it.
///
/// One act may put tasks back at many doors, as a registration's end does: what each door rests on
/// is asked beside what the others do, so that the rounds do not grow with the doors.
///
/// # Errors
///
/// [`Stop::Ask`] where a task as it stood, the holders of a key, a door, its hands, or what
/// `requeue` rests on is not known.
pub fn moved(mut verdict: Verdict, now: Time, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    if verdict.act.is_err() || verdict.retried {
        return Ok(verdict);
    }
    let stepped: Vec<Task> = (verdict.facts.iter().filter_map(task::of))
        .cloned()
        .collect();
    asked(&verdict, round);
    let gone = gone(&stepped, round)?;
    let mut returned: Vec<Task> = back(&verdict).into_iter().cloned().collect();
    let mut keys: Vec<Seat> = Vec::new();
    for key in (gone.iter().map(|(_, key, _)| key)).chain(returned.iter().map(task::to)) {
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }
    let mut doors = serving(&keys, round)?;
    doors.retain(|(registration, _)| !ends(&verdict, registration));
    let over = |key: &Seat| (doors.iter().filter(|(_, served)| served.contains(key))).count();
    for found in returned.iter().filter(|found| over(task::to(found)) == 0) {
        if let Some(undue) = rekeyed_to((*found).clone(), None) {
            put(&mut verdict.facts, undue);
        }
    }
    returned
        .retain(|found| over(task::to(found)) == 1 && task::history(found).hands.next.is_none());
    for (registration, _) in &doors {
        if !verdict.doors.iter().any(|(door, _)| door == registration) {
            round.read::<kind::Hands>(registration.clone());
        }
    }
    let ended = verdict.ended.clone();
    let mut asks = false;
    for (registration, served) in doors {
        let at = (verdict.doors.iter()).position(|(door, _)| *door == registration);
        let hands = match at.and_then(|at| verdict.doors.get(at)) {
            Some((_, hands)) => hands.clone(),
            None => round.need::<kind::Hands>(registration.clone())?.clone(),
        };
        let first = |key: &Seat| {
            (gone.iter()).any(|(id, was, due)| {
                was == key && (*due || hands.queue.iter().any(|queued| queued.task == *id))
            })
        };
        let rekey: Vec<Seat> = (served.into_iter())
            .filter(|key| first(key) || returned.iter().any(|found| task::to(found) == key))
            .collect();
        if rekey.is_empty() {
            continue;
        }
        let requeued = match requeue(&registration, (hands, &ended), &rekey, &stepped, now, round) {
            Ok(requeued) => requeued,
            Err(Stop::Ask) => {
                asks = true;
                continue;
            }
            Err(stop) => return Err(stop),
        };
        for waiting in requeued.moved {
            put(&mut verdict.facts, waiting);
        }
        match at.and_then(|at| verdict.doors.get_mut(at)) {
            Some((_, hands)) => *hands = requeued.hands,
            None => verdict.doors.push((registration, requeued.hands)),
        }
    }
    if asks {
        return Err(Stop::Ask);
    }
    Ok(verdict)
}

/// Returns the one door that serves the seat of `found`, by its registration, with its hands as
/// they stand once `found`, a task a step that is no act writes again and leaves waiting, is keyed
/// again there, and each task whose due time that moved; none where `found` does not wait or says
/// itself when it is next due, or where no door or several serve its seat ([`moved`]).
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of its seat, a door, its hands, or what `requeue` rests on is
/// not known.
pub(crate) fn kept(
    found: &Task,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<(Id, Requeued)>, Stop> {
    let key = task::to(found).clone();
    if !waits_at(found, &key) || task::history(found).hands.next.is_some() {
        return Ok(None);
    }
    let keys = [key];
    let doors = serving(&keys, round)?;
    let [(registration, _)] = doors.as_slice() else {
        return Ok(None);
    };
    let hands = round.need::<kind::Hands>(registration.clone())?.clone();
    let stepped = core::slice::from_ref(found);
    let requeued = requeue(registration, (hands, &[]), &keys, stepped, now, round)?;
    Ok(Some((registration.clone(), requeued)))
}

/// Names the reads [`moved`] rests on that `verdict` shows already: each task the act takes out of
/// waiting, as it stood, and the holders of its seat and of each it leaves waiting; so that an act
/// asks them beside its own last reads, before a door's hands it ends a hand at.
pub fn asked(verdict: &Verdict, round: &mut Round<'_>) {
    if verdict.act.is_err() || verdict.retried {
        return;
    }
    let stepped: Vec<Task> = (verdict.facts.iter().filter_map(task::of))
        .cloned()
        .collect();
    let left = left(&stepped);
    for found in &left {
        round.read::<kind::Task>(task::id(found).clone());
    }
    for found in left.into_iter().chain(back(verdict)) {
        round.read::<kind::Holders>(task::to(found).clone());
    }
}

/// Returns each task of `stepped` that waited before the act and waits no longer: its id, its seat
/// and whether it held the time of a next hand.
///
/// # Errors
///
/// [`Stop::Ask`] where a task as it stood is not known.
fn gone(stepped: &[Task], round: &mut Round<'_>) -> Result<Vec<(Id, Seat, bool)>, Stop> {
    let mut gone = Vec::new();
    for found in left(stepped) {
        let Some(was) = round.need::<kind::Task>(task::id(found).clone())? else {
            continue;
        };
        if task::position(was) == task::Position::Waiting {
            let due = task::history(was).hands.next.is_some();
            gone.push((task::id(was).clone(), task::to(was).clone(), due));
        }
    }
    Ok(gone)
}

/// Returns the tasks of `stepped` that no longer wait: taken, worked on, closed or set aside.
fn left(stepped: &[Task]) -> Vec<&Task> {
    (stepped.iter())
        .filter(|found| {
            matches!(
                task::position(found),
                task::Position::Taken
                    | task::Position::Working
                    | task::Position::Closed
                    | task::Position::SetAside
            )
        })
        .collect()
}

/// Returns each registration whose door may serve one of `keys`, once, with the keys it serves
/// among them: a live hold among a key's holders, held by a principal, whose door is open. The
/// holders of every key are asked together, then every such registration's door, so that the
/// rounds do not grow with the keys.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of a key or a door is not known.
pub(crate) fn serving(keys: &[Seat], round: &mut Round<'_>) -> Result<Vec<(Id, Vec<Seat>)>, Stop> {
    for key in keys {
        round.read::<kind::Holders>(key.clone());
    }
    let mut registrations: Vec<(Id, Vec<Seat>)> = Vec::new();
    for key in keys {
        for hold in round.need::<kind::Holders>(key.clone())? {
            if let Hold::Live(live) = hold
                && let Holder::Principal(_) = &live.holder
            {
                match registrations.iter_mut().find(|(id, _)| *id == live.id) {
                    Some((_, served)) if !served.contains(key) => served.push(key.clone()),
                    Some(_) => {}
                    None => registrations.push((live.id.clone(), alloc::vec![key.clone()])),
                }
            }
        }
    }
    for (id, _) in &registrations {
        round.read::<kind::Door>(id.clone());
    }
    let mut serving = Vec::new();
    for (id, served) in registrations {
        if round.need::<kind::Door>(id.clone())?.is_some() {
            serving.push((id, served));
        }
    }
    Ok(serving)
}

/// What [`requeue`] makes of a door: its hands, its queue keyed again, and each task whose due
/// time moved.
#[derive(Clone, Debug)]
pub(crate) struct Requeued {
    /// The door's hands.
    pub hands: Hands,
    /// Each task whose due time moved, at its new value.
    pub moved: Vec<Task>,
}

/// Returns the door of `registration`, whose hands are `hands`, with each of `keys` keyed again at
/// `now`, the tasks waiting there as `stepped`, the tasks the step moved, leave them, and `ended`
/// the hands the step ended, at this door or another, the last at each key: the task first at a
/// key, by the order of its head, is in the door's queue where the key's next attempt is due and no
/// hand there is outstanding, and holds no due time; holds the attempt's time where it is still to
/// come; and holds none where a hand there is outstanding or the door said `gone`. Each behind it
/// holds none, and no other task of the key stays in the queue. Nothing moves where the door is not
/// open or its registration not live: what waits there falls due otherwise (`released`). Each key's
/// reads are asked together, so that the rounds do not grow with the keys: what waits within each
/// seat and the last hand at each key, then each crowded key's head, then the entries that made
/// each task that joins the queue.
///
/// # Errors
///
/// [`Stop::Ask`] where what waits within a key's seat, a key's head, the last hand at a key or the
/// entries that made a task are not known; [`Stop::Fault`] where none of those made it.
pub(crate) fn requeue(
    registration: &Id,
    (mut hands, ended): (Hands, &[Ended]),
    keys: &[Seat],
    stepped: &[Task],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Requeued, Stop> {
    let last_of = |key: &Seat| door::last_ended(ended, registration, key);
    if !handing(registration, round)? {
        return Ok(Requeued {
            hands,
            moved: Vec::new(),
        });
    }
    for key in keys {
        if last_of(key).is_none() {
            round.read::<kind::Keyed>((registration.clone(), key.clone()));
        }
    }
    let waiting = waiting_at(keys, stepped, round)?;
    let firsts = firsts(&waiting, round)?;
    let mut standing = Vec::new();
    for key in keys {
        let last = match last_of(key) {
            Some(last) => Some(last.clone()),
            None => round
                .need::<kind::Keyed>((registration.clone(), key.clone()))?
                .clone(),
        };
        standing.push((key, door::standing(&hands, key, last.as_ref(), now)));
    }
    let ready = |found: &Task| {
        firsts.contains(task::id(found))
            && (standing.iter()).any(|(key, at)| *key == task::to(found) && *at == Standing::Ready)
    };
    let joining: Vec<&Task> = (waiting.iter())
        .filter(|found| ready(found))
        .filter(|found| !(hands.queue.iter()).any(|queued| queued.task == *task::id(found)))
        .collect();
    let joined = joined(&joining, now, round)?;
    hands.queue.retain(|queued| {
        !keys.contains(&queued.key)
            || (waiting.iter()).any(|found| *task::id(found) == queued.task && ready(found))
    });
    hands.queue.extend(joined);
    hands
        .queue
        .sort_by_key(|queued| (queued.made, queued.effect));
    let mut moved = Vec::new();
    for found in waiting {
        let when = match (standing.iter()).find(|(key, _)| *key == task::to(&found)) {
            Some((_, Standing::Again(at))) if firsts.contains(task::id(&found)) => Some(*at),
            Some(_) | None => None,
        };
        moved.extend(rekeyed_to(found, when));
    }
    Ok(Requeued { hands, moved })
}

/// Whether the door of `registration` hands what waits under it: it is open, and the registration
/// live.
///
/// # Errors
///
/// [`Stop::Ask`] where the door or the registration is not known.
fn handing(registration: &Id, round: &mut Round<'_>) -> Result<bool, Stop> {
    round.read::<kind::Door>(registration.clone());
    round.read::<kind::Hold>(registration.clone());
    let open = round.need::<kind::Door>(registration.clone())?.is_some();
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(_)) => true,
        Some(Hold::Ended(_)) | None => false,
    };
    Ok(open && live)
}

/// Returns the tasks that wait at each of `keys`, each as `stepped`, the tasks the step moved,
/// leave it: those a read within each key's seat finds, the reads asked together, and those of
/// `stepped` that the step left waiting there.
///
/// # Errors
///
/// [`Stop::Ask`] where what waits within a key's seat is not known.
fn waiting_at(keys: &[Seat], stepped: &[Task], round: &mut Round<'_>) -> Result<Vec<Task>, Stop> {
    for key in keys {
        round.read::<kind::Under>(Region::Seat(key.clone()));
    }
    let mut waiting: Vec<Task> = Vec::new();
    for key in keys {
        for found in round.need::<kind::Under>(Region::Seat(key.clone()))? {
            let found = (stepped.iter())
                .find(|was| task::id(was) == task::id(found))
                .unwrap_or(found);
            if waits_at(found, key) && !waiting.iter().any(|was| task::id(was) == task::id(found)) {
                waiting.push(found.clone());
            }
        }
    }
    for found in stepped {
        let waits = keys.iter().any(|key| waits_at(found, key));
        if waits && !waiting.iter().any(|was| task::id(was) == task::id(found)) {
            waiting.push(found.clone());
        }
    }
    Ok(waiting)
}

/// Whether `found` waits at `key` to be handed there: it waits at its seat, `key`, and is not set
/// aside, so that a door may queue it and hand it (§4.5; §8.4, rule 4).
#[must_use]
pub fn waits_at(found: &Task, key: &Seat) -> bool {
    task::position(found) == task::Position::Waiting && task::to(found) == key
}

/// Returns each of `joining` as it joins its door's queue at `now`, by the place of the entry that
/// made it, those entries read together.
///
/// # Errors
///
/// As [`made`].
fn joined(joining: &[&Task], now: Time, round: &mut Round<'_>) -> Result<Vec<Queued>, Stop> {
    for found in joining {
        round.read::<kind::Entries>(task::envelope(found).source.act.clone());
    }
    let mut joined = Vec::new();
    for found in joining {
        let (made, effect) = made(found, round)?;
        joined.push(Queued {
            task: task::id(found).clone(),
            key: task::to(found).clone(),
            made,
            effect: u32::try_from(effect).unwrap_or(u32::MAX),
            since: now,
        });
    }
    Ok(joined)
}

/// Returns where `found` was made: the place of the entry under its source's act whose effects
/// name it, and its place among those effects (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the entries are not known; [`Stop::Fault`] where none names it.
pub(crate) fn made(found: &Task, round: &mut Round<'_>) -> Result<(Bookmark, usize), Stop> {
    let id = task::id(found);
    let entries = round.need::<kind::Entries>(task::envelope(found).source.act.clone())?;
    entries
        .iter()
        .find_map(|entry| {
            let place = entry.effects.iter().position(|effect| effect.fact == *id)?;
            Some((
                Bookmark {
                    generation: entry.generation,
                    revision: entry.revision,
                },
                place,
            ))
        })
        .ok_or(Stop::Fault(Fault(
            "a task that no entry under its source's act made",
        )))
}

/// Returns `found` due at `when` where that is not when it was due: a task whose due time a door's
/// hands moved, to be written.
pub(crate) fn rekeyed_to(mut found: Task, when: Option<Time>) -> Option<Task> {
    if task::history(&found).hands.next == when {
        return None;
    }
    task::parts_mut(&mut found).1.hands.next = when;
    Some(found)
}

/// Names the head of each key at which more than one of `waiting` waits: what [`firsts`] orders
/// them by.
pub(crate) fn heads(waiting: &[Task], round: &mut Round<'_>) {
    for key in crowded(waiting) {
        round.read::<kind::Head>(key.clone());
    }
}

/// Returns the first task waiting at each key among `waiting`, in the order of the key's head
/// (`door::first`): the one a door may hand next there. Each behind it falls due once it is first
/// there, which the end of the hand before it makes so (§8.4, rule 4), so that nothing behind is
/// moved at each hand. A key at which one task alone waits reads no head; one the head has not
/// served yet is ordered by the entry that made it, read then.
///
/// # Errors
///
/// [`Stop::Ask`] where the head of a key at which more than one task waits is not known.
pub(crate) fn firsts(waiting: &[Task], round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    heads(waiting, round);
    let mut unserved: Vec<&Task> = Vec::new();
    for key in crowded(waiting) {
        let head = round.need::<kind::Head>(key.clone())?;
        for found in waiting.iter().filter(|found| task::to(found) == key) {
            if !(head.iter()).any(|item| item.fact == *task::id(found)) {
                round.read::<kind::Entries>(task::envelope(found).source.act.clone());
                unserved.push(found);
            }
        }
    }
    let mut placed = Vec::new();
    for found in unserved {
        placed.push((task::id(found).clone(), made(found, round)?));
    }
    let mut firsts = Vec::new();
    for key in keys(waiting) {
        let at: Vec<&Task> = (waiting.iter())
            .filter(|found| task::to(found) == key)
            .collect();
        let first = match at.as_slice() {
            [one] => Some(*one),
            _ => door::first(&at, round.need::<kind::Head>(key.clone())?, &placed),
        };
        firsts.extend(first.map(|found| task::id(found).clone()));
    }
    Ok(firsts)
}

/// Returns each key at which one of `waiting` waits, once, in the order met.
fn keys(waiting: &[Task]) -> Vec<&Seat> {
    let mut keys: Vec<&Seat> = Vec::new();
    for key in waiting.iter().map(task::to) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// Returns each key at which more than one of `waiting` waits, once.
fn crowded(waiting: &[Task]) -> Vec<&Seat> {
    (keys(waiting).into_iter())
        .filter(|key| {
            waiting
                .iter()
                .filter(|found| task::to(found) == *key)
                .count()
                > 1
        })
        .collect()
}
