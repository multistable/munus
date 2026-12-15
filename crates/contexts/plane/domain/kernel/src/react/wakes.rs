// SPDX-License-Identifier: Apache-2.0
//! Step 11 of a pass (§8.2): the wakes that are owed, and the folds that have ended (§8.4, rule 7).
//!
//! Each task the pass meets or moves to which a wake is owed, whatever its position, is read as the
//! steps before left it, in the order of their grants: a wake falls due by its own clock, and a
//! task closed since its grant falls due for its wake alone. Where its wake was called and its
//! fold, counted from the grant, has ended, it is owed no more, and nothing is recorded: a wake is
//! called at least once, however late the pass. Else, where its next call has come, or it waits
//! for a door and a door now serves its address, the plane's `wake` is recorded on it, stating its
//! address and the call's number, before the call is made, as a hand is (rule 1); and it is called
//! again once the door's wait has run out and the schedule's wait after it (rule 9), until a door
//! answers `ok`. Where no door serves its address, it waits for one: a door opened over its address
//! brings it due at once (`doors::open`). It is called only at the door of the registration that
//! serves its address at the call (`acting::serving`), and only where that registration's own card
//! says what runs there may be woken; never at another's. One at an address that the registrations
//! of several principals serve, a pool's, one whose serving registration's card says it may not be
//! woken or gives none, one at a door that pushes, and one whose serving registration opens no door
//! where another registration over its address does, are held at every call, the first and each
//! again. The grant keeps no registration: where the one that serves changes after it, the card of
//! the one that serves at the call is the one read.

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::entry::repeated;
use crate::parties::acting;
use crate::react::doors::{PUSH, Rung};
use crate::saying::task;
use crate::seats::door::{self, wakeable};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::hand::{Call, Carries};
use crate::shape::ledger::{Fact, Time};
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

/// Names the reads step 11 rests on at `now`: for each of the due facts `due` to which a wake is
/// owed that may be called, the holders of its address, and the door and the card of each
/// registration among them.
pub fn reads(due: &[Fact], now: Time, round: &mut Round<'_>) {
    for found in due.iter().filter_map(task::of) {
        match standing(found, now) {
            Some(Standing::Call(_)) => {}
            Some(Standing::Ended(_)) | None => continue,
        }
        let Some(holders) = round.read::<kind::Holders>(task::to(found).clone()) else {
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

/// Where a wake owed to a task stands at a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    /// Its fold ended after it was called: it is owed no more.
    Ended(Granted),
    /// It may be called: its next call has come, or it waits for a door; with what is owed.
    Call(Owed),
}

/// Returns where the wake owed to `found` stands at `now`, whatever the task's position, where one
/// is owed and either its fold has ended after a call or it may be called; none otherwise.
fn standing(found: &Task, now: Time) -> Option<Standing> {
    let granted = door::owes(found)?;
    let owed = granted.owed?;
    if owed.calls > 0 && now >= granted.ends {
        return Some(Standing::Ended(granted));
    }
    owed.next
        .is_none_or(|next| next <= now)
        .then_some(Standing::Call(owed))
}

/// Returns `rung` with step 11 recorded after what it holds: for each task the pass meets or
/// moves, those it moved, `placed`, `slept`, the tasks gated at a cap it met due and did not
/// start, and `closed`, the closed tasks it met due, each read as the steps before left it, in the
/// order of their grants, to which a wake is owed, its fold ended, or its call recorded and its
/// next set, as the module says.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of an address or a door is not known.
pub fn called(
    mut rung: Rung,
    (placed, slept, closed): (&[(Task, usize)], &[Task], &[Task]),
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let now = rung.now();
    let met: Vec<Task> = (rung.tasks().into_iter())
        .chain(placed.iter().map(|(found, _)| found.clone()))
        .chain(slept.iter().cloned())
        .chain(closed.iter().cloned())
        .collect();
    let mut owed: Vec<(Task, Standing)> = Vec::new();
    for found in &met {
        let found = rung.task(task::id(found)).unwrap_or(found).clone();
        if owed
            .iter()
            .any(|(was, _)| task::id(was) == task::id(&found))
        {
            continue;
        }
        if let Some(standing) = standing(&found, now) {
            owed.push((found, standing));
        }
    }
    owed.sort_by_key(|(found, _)| granted(found));
    for (mut found, standing) in owed {
        match standing {
            Standing::Ended(mut ended) => {
                ended.owed = None;
                task::parts_mut(&mut found).1.wake = Some(Wake::Granted(ended));
            }
            Standing::Call(owed) => match door(task::to(&found), round) {
                Ok(Some(at)) => found = call(&mut rung, found, owed, &at),
                Ok(None) if owed.next.is_none() => continue,
                Ok(None) => set(&mut found, None, owed.calls),
                Err(Stop::NotBuilt(NotBuilt(words))) => {
                    rung.hold(task::id(&found), words);
                    continue;
                }
                Err(stop) => return Err(stop),
            },
        }
        rung.moved(found);
    }
    Ok(rung)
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

/// Returns when the wake owed to `found` was granted, which orders the calls of a pass.
fn granted(found: &Task) -> Option<Time> {
    match task::history(found).wake {
        Some(Wake::Granted(granted)) => Some(granted.at),
        Some(Wake::Folded | Wake::Deferred(_)) | None => None,
    }
}

/// Returns `found` with its wake called at `at`, the door that serves its address: the plane's
/// `wake` on it, stating its address and the call's number, recorded in `rung`, and the call put
/// there to be made, an answer counting until the door's wait runs out; the call counted, and the
/// next set after the door's wait and the schedule's (rules 7 and 9).
fn call(rung: &mut Rung, mut found: Task, owed: Owed, at: &Door) -> Task {
    let calls = owed.calls.saturating_add(1);
    let declared = Declared {
        said: vec![
            Said::Seat(task::to(&found).clone()),
            Said::Number(i64::from(calls)),
        ],
        ..Declared::default()
    };
    let task = task::id(&found).clone();
    let (_, id) =
        rung.record(|place, now| repeated(Reaction::Wake, declared, (place, now), &[&task], calls));
    let now = rung.now();
    rung.call(Call {
        id,
        task,
        key: task::to(&found).clone(),
        door: at.clone(),
        attempt: calls,
        counts_until: Time(now.0.saturating_add(at.wait.0)),
    });
    set(&mut found, Some(door::recalled(at, calls, now)), calls);
    found
}

/// Puts the wake owed to `found` at `calls` calls, its next at `next`.
fn set(found: &mut Task, next: Option<Time>, calls: u32) {
    if let Some(Wake::Granted(granted)) = task::parts_mut(found).1.wake.as_mut() {
        granted.owed = Some(Owed { calls, next });
    }
}
