// SPDX-License-Identifier: Apache-2.0
//! What falls due on an act's way on the facts an act on a task names, recorded before it is
//! decided (§8.1, step 4): its author's registrations, then the task, as §8.2 orders them after the
//! ends of holds: its question gone unanswered (§5), then its end at its deadline, or, for a copy
//! under a line, its set's.

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::entry::repeated;
use crate::admit::task::{Order, closing, covered, ended, set};
use crate::parties::acting::Attending;
use crate::saying::joined::{self, Clock};
use crate::saying::task;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Fact, Id, Name, Outcome, Revision, Time};
use crate::shape::machine::Reaction;
use crate::shape::task::{Ending, Task};
use crate::shape::turn::{Item, Served};
use crate::time::deadline;

/// Returns what fell due by `now` on every registration by which an act's author attends the seat
/// it acts as, the first of its chain among them, by `covered::brought` in the order of their
/// takes (§8.1, step 4), its entries taking the places after `at`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a seat whose role is not declared.
pub fn chained(
    attending: &Attending<'_>,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    if round
        .need::<kind::Role>(attending.seat().role.clone())?
        .is_none()
    {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    covered::brought(
        &attending.registrations(),
        Fallen::default(),
        at,
        now,
        round,
    )
}

/// Returns `fallen` once every live hold the seat `attending` acts as holds is brought up to date,
/// in the order of the takes that began them, its entries after those `fallen` holds; as it was
/// for an act made as no seat. A redrive records them whether or not the id it names is a task's,
/// so that one naming nothing and one naming a task its author may not see leave the same entries
/// (§8.1, step 4, and "Whose before what").
///
/// # Errors
///
/// As [`covered::held`] and [`covered::brought`].
pub fn held(
    attending: Option<&Attending<'_>>,
    fallen: Fallen,
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let Some(attending) = attending else {
        return Ok(fallen);
    };
    let lives = covered::held(attending.seat(), round)?;
    covered::brought(&lives, fallen, at, now, round)
}

/// Returns the task `id` as what fell due on the act's way leaves it, or as the store answers it.
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known; [`Stop::NotBuilt`] for a task that does not exist.
pub fn named(id: &Id, fallen: &Fallen, round: &mut Round<'_>) -> Result<Task, Stop> {
    let Some(found) = round.need::<kind::Task>(id.clone())? else {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a task that does not exist",
        )));
    };
    Ok(fallen.task(id).unwrap_or(found).clone())
}

/// Returns the task `id` as [`named`] does, or none for a task that does not exist: for an act that
/// answers a task it does not find as one its author may not see (§8.1, "Whose before what").
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known.
pub fn present(id: &Id, fallen: &Fallen, round: &mut Round<'_>) -> Result<Option<Task>, Stop> {
    let Some(found) = round.need::<kind::Task>(id.clone())? else {
        return Ok(None);
    };
    Ok(Some(fallen.task(id).unwrap_or(found).clone()))
}

/// Returns what fell due after `fallen` on the tasks `found`, with each question among them whose
/// time to reply has come by `now` recorded (§5; §8.2, step 3), in the order they were asked: the
/// plane's `unanswered` on its task, due at that time, at the place after what fell due before it,
/// its id counted among the task's questions gone so; the word served to the task's address, which
/// tells its custodian; and the task's clock running again from that time, so that its deadline
/// moves on by the time it stood. It comes for every task a step names before the deadline of any.
#[must_use]
pub fn unanswered<'t>(
    found: impl Iterator<Item = &'t Task>,
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
) -> Fallen {
    let mut asked: Vec<(Revision, Time, &Task)> = found
        .filter_map(|found| match joined::clock(found, now) {
            Clock::RanOut(by) => {
                (task::history(found).pause.reply).map(|open| (open.asked, by, found))
            }
            Clock::Runs | Clock::Stopped => None,
        })
        .collect();
    asked.sort_by_key(|(asked, _, _)| *asked);
    for (_, by, found) in asked {
        let resumed = joined::unanswered(found.clone(), by);
        let mut entry = repeated(
            Reaction::Unanswered,
            Declared {
                said: vec![Said::Name(Name(Reaction::Unanswered.word().into()))],
                ..Declared::default()
            },
            (Order(fallen.after(at)).next(), now),
            &[task::id(found)],
            task::history(&resumed).pause.unanswered,
        );
        entry.outcome = Outcome::Applied { due: by };
        fallen.due.push(entry);
        fallen.served.push(Served {
            seat: task::to(found).clone(),
            word: Item::Unanswered,
            fact: task::id(found).clone(),
        });
        fallen.resumed.push(resumed);
    }
    fallen
}

/// Returns `found` and what fell due, with its question gone unanswered recorded first where its
/// time to reply has come by `now` ([`unanswered`]), and then its end at its deadline where that
/// has (§5; §8.1, step 4): the plane's `end`, `expired`, due at the deadline, at the place
/// after what fell due before it, and what the ending moves, serves and records after it; the task
/// closed at its deadline (§4.5). While a question stops the task's clock its deadline does not run
/// (§4.3). A copy under a line names its set, whose deadline is the copy's and does not stop for a
/// question: where it has come, the set closes `expired` first, and the copy as its close leaves it
/// (`set::lapsed`, §4.7). The other copies' questions are not recorded first: the gap `set` names.
///
/// # Errors
///
/// [`Stop::Ask`] where a budget the ending moves, or the set of a copy, is not known;
/// [`Stop::NotBuilt`] for a set's close on which anything waits; [`Stop::Fault`]
/// for a budget its task carries, or a set, that the store does not keep.
pub fn expire(
    found: Task,
    fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Task, Fallen), Stop> {
    let mut fallen = unanswered(core::iter::once(&found), fallen, at, now);
    let found = fallen.running(task::id(&found)).cloned().unwrap_or(found);
    let stopped = match joined::clock(&found, now) {
        Clock::Stopped => true,
        Clock::Runs | Clock::RanOut(_) => false,
    };
    let Some(when) = deadline::come(&found, now).filter(|_| !stopped) else {
        return set::lapsed(found, fallen, at, now, round);
    };
    let mut order = Order(fallen.after(at));
    let mut end = ended(task::id(&found), Ending::Expired, now, &mut order);
    end.outcome = Outcome::Applied { due: when };
    let closed = deadline::expired(found.clone(), when).map_err(Stop::Fault)?;
    let ends = closing(&found, closed, now, &fallen.budgets, &mut order, round)?;
    fallen.due.push(end);
    fallen.due.extend(ends.follows);
    fallen.expired.push(Fact::Task(ends.task.clone()));
    fallen.expired.extend(ends.facts);
    fallen.served.extend(ends.served);
    fallen.budgets.extend(ends.budgets);
    Ok((ends.task, fallen))
}
