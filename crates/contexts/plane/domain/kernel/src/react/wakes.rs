// SPDX-License-Identifier: Apache-2.0
//! Step 11 of a pass (§8.2): the wakes that are owed, and the folds that have ended (§8.4, rule 7).
//!
//! Each wake owed to a task the pass meets or moves, whatever the task's position, is read on the
//! task as the steps before, and each wake before it, left it, in the order of their grants: a wake
//! falls due by its own clock, and a task closed since its grant falls due for its wakes alone. A
//! task owes one for each arrival that owed it one, its send's and each joined message's, each
//! named by what arrived and called at the seat it came to. Where its wake was called and its
//! fold, counted from the grant, has ended, it is owed no more, and nothing is recorded: a wake is
//! called at least once, however late the pass. Else, where its next call has come, or it waits
//! for a door and a door now serves its address, the plane's `wake` is recorded on it, stating its
//! address and the call's number, before the call is made, as a hand is (rule 1); and it is called
//! again once the door's wait has run out and the schedule's wait after it (rule 9), until a door
//! answers `ok`. Where no door serves its address, it waits for one: a door opened over its address
//! brings it due at once (`doors::open`). A wake that stops as not built holds its task, and the
//! task's other wakes wait with it. It is called only at the door of the registration that
//! serves its address at the call (`acting::serving`), and only where that registration's own card
//! says what runs there may be woken; never at another's. One at an address that the registrations
//! of several principals serve, a pool's, one whose serving registration's card says it may not be
//! woken or gives none, one at a door that pushes, and one whose serving registration opens no door
//! where another registration over its address does, are held at every call, the first and each
//! again. The grant keeps no registration: where the one that serves changes after it, the card of
//! the one that serves at the call is the one read.

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::entry::named;
use crate::ledger::keys;
use crate::parties::acting;
use crate::react::doors::{PUSH, Rung};
use crate::saying::task;
use crate::seats::door::{self, wakeable};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::hand::{Call, Carries};
use crate::shape::ledger::{Fact, Id, Time};
use crate::shape::machine::Reaction;
use crate::shape::seats::{Door, Hold, Holder, Seat};
use crate::shape::task::{Granted, Owed, Task, Wake};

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

/// Names the reads step 11 rests on at `now`: for each wake owed to one of the due facts `due` that
/// may be called, the holders of its address, and the door and the card of each registration among
/// them.
pub fn reads(due: &[Fact], now: Time, round: &mut Round<'_>) {
    for found in due.iter().filter_map(task::of) {
        for (_, granted, owed) in door::owes(found) {
            match standing(granted, owed, now) {
                Some(Standing::Call) => {}
                Some(Standing::Ended) | None => continue,
            }
            let Some(holders) = round.read::<kind::Holders>(owed.to.clone()) else {
                continue;
            };
            for hold in holders {
                if let Hold::Live(live) = hold
                    && let Holder::Principal(_) = live.holder
                {
                    round.read::<kind::Door>(live.id.clone());
                    round.read::<kind::Card>(live.id.clone());
                }
            }
        }
    }
}

/// Where a wake owed stands at a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    /// Its fold ended after it was called: it is owed no more.
    Ended,
    /// It may be called: its next call has come, or it waits for a door.
    Call,
}

/// Returns where a wake owed, `granted` and `owed` of it, stands at `now`, whatever its task's
/// position, where either its fold has ended after a call or it may be called; none otherwise.
fn standing(granted: &Granted, owed: &Owed, now: Time) -> Option<Standing> {
    if owed.calls > 0 && now >= granted.ends {
        return Some(Standing::Ended);
    }
    owed.next
        .is_none_or(|next| next <= now)
        .then_some(Standing::Call)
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

/// Which of the wakes owed to what a pass meets it calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calls {
    /// Every one.
    Every,
    /// Those alone that wait for a door, which no clock of theirs brings due again. The rest fall
    /// due by their own, and are left to a pass of their own.
    Awaited,
}

/// Returns `rung` with step 11 recorded after what it holds: for each wake, of those `calls` says,
/// owed to a task the pass meets or moves, those it moved, `placed`, `slept`, the tasks gated at a
/// cap it met due and did not start, and `closed`, the closed tasks it met due, in the order of
/// their grants, each on its task as the steps and the wakes before it left it, its fold ended, or
/// its call recorded and its next set, as the module says. What each wake rests on is asked beside
/// what the others do, so that the rounds do not grow with the wakes.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of an address or a door is not known.
pub fn called(
    mut rung: Rung,
    (placed, slept, closed): (&[(Task, usize)], &[Task], &[Task]),
    calls: Calls,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let now = rung.now();
    let met: Vec<Task> = (rung.tasks().into_iter())
        .chain(placed.iter().map(|(found, _)| found.clone()))
        .chain(slept.iter().cloned())
        .chain(closed.iter().cloned())
        .collect();
    let mut tasks: Vec<Task> = Vec::new();
    let mut owed: Vec<(Time, Id, Id, Standing)> = Vec::new();
    for found in &met {
        let found = rung.task(task::id(found)).unwrap_or(found).clone();
        if tasks.iter().any(|was| task::id(was) == task::id(&found)) {
            continue;
        }
        for (of, granted, owing) in door::owes(&found) {
            if calls == Calls::Awaited && owing.next.is_some() {
                continue;
            }
            if let Some(standing) = standing(granted, owing, now) {
                owed.push((granted.at, task::id(&found).clone(), of.clone(), standing));
            }
        }
        tasks.push(found);
    }
    owed.sort_by_key(|(at, _, _, _)| *at);
    let mut held: Vec<Id> = Vec::new();
    let mut asks = false;
    for (_, id, of, standing) in owed {
        let was = rung
            .task(&id)
            .or_else(|| tasks.iter().find(|was| task::id(was) == &id));
        let (Some(mut found), false) = (was.cloned(), held.contains(&id)) else {
            continue;
        };
        let Some(owing) = owing(&found, &of) else {
            continue;
        };
        match standing {
            Standing::Ended => {
                if let Some(wake) = wake(&mut found, &of) {
                    *wake = Wake::Ended;
                }
            }
            Standing::Call => match door(&owing.to, round) {
                Ok(Some(at)) => call(&mut rung, &mut found, (&of, &owing), &at),
                Ok(None) if owing.next.is_none() => continue,
                Ok(None) => set(&mut found, &of, None, owing.calls),
                Err(Stop::NotBuilt(NotBuilt(words))) => {
                    rung.hold(&id, words);
                    held.push(id);
                    continue;
                }
                Err(Stop::Ask) => {
                    asks = true;
                    continue;
                }
                Err(stop) => return Err(stop),
            },
        }
        rung.moved(found);
    }
    if asks {
        return Err(Stop::Ask);
    }
    Ok(rung)
}

/// Returns what is owed of the wake `of` names on `found`, where it is owed.
fn owing(found: &Task, of: &Id) -> Option<Owed> {
    (door::owes(found))
        .find(|(named, _, _)| *named == of)
        .map(|(_, _, owed)| owed.clone())
}

/// Returns what was decided of the wake `of` names on `found`, where it names one.
fn wake<'a>(found: &'a mut Task, of: &Id) -> Option<&'a mut Wake> {
    (task::parts_mut(found).1.wakes.iter_mut())
        .find(|arrival| &arrival.of == of)
        .map(|arrival| &mut arrival.wake)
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
        [one] => one.id.clone(),
        [_, _, ..] => return Err(Stop::NotBuilt(NotBuilt(POOL))),
    };
    if let Some(at) = round.need::<kind::Door>(serving.clone())? {
        if !round
            .need::<kind::Card>(serving)?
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

/// Puts on `found` the wake `of` names, `owed` of it, called at `at`, the door that serves its
/// address: the plane's `wake` on the task, stating the address and the call's number, its id
/// derived from what names the wake, recorded in `rung`, and the call put there to be made, an
/// answer counting until the door's wait runs out; the call counted, and the next set after the
/// door's wait and the schedule's (rules 7 and 9).
fn call(rung: &mut Rung, found: &mut Task, (of, owed): (&Id, &Owed), at: &Door) {
    let calls = owed.calls.saturating_add(1);
    let declared = Declared {
        said: vec![Said::Seat(owed.to.clone()), Said::Number(i64::from(calls))],
        ..Declared::default()
    };
    let task = task::id(found).clone();
    let (_, id) =
        rung.record(|place, now| named(Reaction::Wake, declared, (place, now), (&task, of), calls));
    let now = rung.now();
    rung.call(Call {
        id,
        of: of.clone(),
        key: owed.to.clone(),
        door: at.clone(),
        attempt: calls,
        counts_until: Time(now.0.saturating_add(at.wait.0)),
    });
    set(found, of, Some(door::recalled(at, calls, now)), calls);
}

/// Puts the wake `of` names on `found` at `calls` calls, its next at `next`.
fn set(found: &mut Task, of: &Id, next: Option<Time>, calls: u32) {
    if let Some(Wake::Granted(granted)) = wake(found, of) {
        granted.owed.calls = calls;
        granted.owed.next = next;
    }
}
