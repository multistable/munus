// SPDX-License-Identifier: Apache-2.0
//! An `attend` (§4.6, §7): a runtime's end of a turn, naming it. Only the registration that
//! pulled the turn, at its incarnation, attends it, and once (`no_such_turn`); past its hour it
//! has ended unfinished (`turn_ended`). It completes, with the detail `attention`, each task the
//! turn fetched that a cursor names as shown under the custody it is in and that the seat has not
//! taken on, and the plane's `end` follows for each. It names those tasks, so what is due on them
//! is recorded first (§8.1, step 4), in §8.2's order, whether or not the courier passed: a task
//! past its deadline has ended `expired`, and a copy under a line whose set's deadline has passed
//! as the set's close ends it; the attend completes neither.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::Fallen;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::task::{self, Order};
use crate::saying::custody;
use crate::saying::on;
use crate::saying::set;
use crate::saying::task as read;
use crate::saying::turn;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Fact, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::Rest;
use crate::shape::seats::Seat;
use crate::shape::task::{By, Custodian, Ending, Task};
use crate::shape::turn::Turn;

/// Names every read an `attend` needs once its id is looked up: the chain at the seat it is made
/// as and its role, with what falls due on its registration, and the revision; then the turn its
/// registration pulled under the name, at its incarnation; then each task the turn fetched, with
/// the custody it was last reported as shown under, and what a copy under a line needs of its set.
pub fn reads(made: &Made, named: &Name, principal: &Principal, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    task::seat_reads(made, principal, round);
    crate::admit::due::chained(made, principal, round);
    round.read::<kind::Revision>(());
    let Some(Some(chain)) = round.read::<kind::Chain>((principal.clone(), seat.clone(), None))
    else {
        return;
    };
    let registration = &chain.registration;
    let key = (
        registration.id.clone(),
        registration.generation,
        named.clone(),
    );
    let Some(Some(found)) = round.read::<kind::Turn>(key) else {
        return;
    };
    for fetched in turn::fetched(found) {
        round.read::<kind::Reported>(fetched.task.clone());
        if let Some(Some(task)) = round.read::<kind::Task>(fetched.task.clone()) {
            task::set::reads(task, round);
        }
    }
}

/// Makes the attend's checks and returns its verdict: the seat it is made as, attended
/// (`not_holder`), as §2 has it, with no search for the seat whose turn it is; what falls due on
/// the registration by which its author attends it, recorded first, an author whose registration
/// ended on the way refused `not_holder` with that end (§8.1, step 4); a turn its
/// registration did not pull at this incarnation, or one already attended (`no_such_turn`); one
/// past its hour (`turn_ended`); then what is due on each task it would complete, which it names,
/// recorded first in §8.2's order (step 4; [`due_on_named`]). Its entry ends the turn at its
/// revision, and each task it completes by attention follows, in the order of the tasks' ids.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what it meets
/// that is not built.
pub fn checks(
    made: &Made,
    named: &Name,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let acting = task::acting(made, principal, round)?;
    let (attending, seat) = match acting {
        Ok(attending) => (attending, attending.seat()),
        Err(refusal) => return Ok(refusal),
    };
    let registration = attending.registration();
    let at = *round.need::<kind::Revision>(())?;
    let lapsed = task::fallen::chained(&attending, at, now, round)?;
    if let Err(code) = task::standing(&attending, &lapsed)? {
        return Ok(lapsed.carried(refused(code, None)));
    }
    let key = (
        registration.id.clone(),
        registration.generation,
        named.clone(),
    );
    let Some(found) = round.need::<kind::Turn>(key)? else {
        return Ok(refused("no_such_turn", None));
    };
    match found {
        Turn::Ended(_) => return Ok(refused("no_such_turn", None)),
        Turn::Open(_) if !turn::open(found, now) => return Ok(refused("turn_ended", None)),
        Turn::Open(_) => {}
    }
    let mut tasks: Vec<Id> = turn::fetched(found)
        .iter()
        .map(|fetched| fetched.task.clone())
        .collect();
    tasks.sort();
    tasks.dedup();
    let (completing, fallen) = due_on_named(tasks, (principal, seat), lapsed, (at, now), round)?;
    let mut order = Order(fallen.after(at));
    let entry = stating(
        made,
        attending.author(&crate::parties::capacity::InCapacity::Alone),
        made.stated.declared(),
        order.next(),
        now,
        &[],
    );
    let ended = turn::attended(found.clone(), entry.revision, now).map_err(Stop::Fault)?;
    let mut verdict = admitted(entry, Vec::new(), Vec::new(), None);
    verdict.turns.push(ended);
    for (id, standing) in completing {
        if !completes(&standing, principal, seat, round)? {
            continue;
        }
        let ending = Ending::Completed(By::Attention);
        verdict
            .follows
            .push(task::ended(&id, ending, now, &mut order));
        let ends = task::ends(&standing, ending, now, &mut order, round)?;
        verdict.follows.extend(ends.follows);
        verdict.facts.extend(ends.facts);
        verdict.facts.push(Fact::Task(ends.task));
        verdict.heads.extend(ends.served);
        verdict.budgets.extend(ends.budgets);
    }
    Ok(fallen.carried(verdict))
}

/// Tasks an attend names, each by its id, as the store or what fell due holds it.
type Named = Vec<(Id, Task)>;

/// Returns the tasks an attend completes, in the order of their ids, each as what fell due leaves
/// it, and what fell due: the attend names them, so what is due on each is recorded first (§8.1,
/// step 4), in §8.2's order, through the step every act on a task takes (`task::fallen::expire`):
/// the deadline of a task under no line first, then the deadline of each copy's set, whose close
/// ends its copies (items 4 and 5).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what
/// [`named`] stops, and where more than one task under no line falls due, which §8.2 orders by
/// the revisions that made them, which this does not read.
fn due_on_named(
    tasks: Vec<Id>,
    acting: (&Principal, &Seat),
    mut fallen: Fallen,
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
) -> Result<(Named, Fallen), Stop> {
    let (plain, lined) = named(tasks, acting, now, round)?;
    let mut completing = Vec::new();
    let mut ended = 0_usize;
    for (id, stored) in plain {
        let before = fallen.due.len();
        let (standing, after) = task::fallen::expire(stored, fallen, at, now, round)?;
        fallen = after;
        ended += usize::from(fallen.due.len() > before);
        completing.push((id, standing));
    }
    if ended > 1 {
        return Err(Stop::NotBuilt(NotBuilt(
            "an attend naming more than one task under no line whose deadline has come, which \
             §8.2 orders by the revisions that made them",
        )));
    }
    for (id, stored) in lined {
        let (standing, after) = task::fallen::expire(stored, fallen, at, now, round)?;
        fallen = after;
        completing.push((id, standing));
    }
    completing.sort_by(|one, other| one.0.cmp(&other.0));
    Ok((completing, fallen))
}

/// Returns the tasks an attend by `principal` as `seat` completes, as the store holds them: those
/// under no line, then the copies under a line.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a task the turn
/// showed held as another seat its registration covers, which the model completes and this does
/// not yet; and for copies of more than one set whose deadline has come, whose closes §8.2 orders
/// by the revisions that made them, which this does not read, and, where one detaches its rest,
/// apart from the detached copies' ends (items 5 and 6).
fn named(
    tasks: Vec<Id>,
    (principal, seat): (&Principal, &Seat),
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Named, Named), Stop> {
    let (mut plain, mut lined, mut sets, mut detaches) =
        (Vec::new(), Vec::new(), Vec::new(), false);
    for id in tasks {
        let Some(stored) = round.need::<kind::Task>(id.clone())? else {
            continue;
        };
        if elsewhere(stored, principal, seat) && was_shown(stored, round)? {
            return Err(Stop::NotBuilt(NotBuilt(
                "an attend of a turn that showed a task held as another seat its registration \
                 covers (§4.6)",
            )));
        }
        if !completes(stored, principal, seat, round)? {
            continue;
        }
        let Some(of) = read::history(stored).set.clone() else {
            plain.push((id, stored.clone()));
            continue;
        };
        let found = task::set::kept(&of, round)?;
        if set::due(&found, now).is_some() && !sets.contains(&of) {
            detaches |= match set::closing(&found).rest {
                Rest::Detach => true,
                Rest::Cancel => false,
            };
            sets.push(of);
        }
        lined.push((id, stored.clone()));
    }
    if sets.len() > 1 {
        return Err(Stop::NotBuilt(NotBuilt(if detaches {
            "an attend naming copies of more than one set whose deadline has come, one of which \
             detaches its rest (§8.2)"
        } else {
            "an attend naming copies of more than one set whose deadline has come, which §8.2 \
             orders by the revisions that made them"
        })));
    }
    Ok((plain, lined))
}

/// Returns whether `principal` holds `found`, open and not taken on, as a seat other than `seat`:
/// one its registration covers, at which its turn is open too (§4.6).
fn elsewhere(found: &Task, principal: &Principal, seat: &Seat) -> bool {
    untaken(found)
        && read::custody(found).is_some_and(|custody| {
            let (taker, held) = match &custody.custodian {
                Custodian::Runtime(runtime) => (&runtime.principal, &runtime.seat),
                Custodian::Seat {
                    seat: holder,
                    principal: taker,
                } => (taker, holder),
            };
            taker == principal && held != seat
        })
}

/// Returns whether an attend by `principal` as `seat` completes `found` (§4.4, §4.6): it is open
/// with that principal, as that seat, as its custodian; the seat has not taken it on, under this
/// custody or an earlier one; and it was reported as shown under this one.
fn completes(
    found: &Task,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    let custodian =
        read::custody(found).is_some_and(|custody| on::is(&custody.custodian, principal, seat));
    Ok(custodian && untaken(found) && was_shown(found, round)?)
}

/// Returns whether a holder has `found` and its seat has never taken it on.
const fn untaken(found: &Task) -> bool {
    match found {
        Task::Taken(taken) => taken.taken_on.is_none(),
        Task::Gated(_) | Task::Waiting(_) | Task::Working(_) | Task::Closed(_) => false,
    }
}

/// Returns whether `found` counts as shown (§4.6): a cursor named it under the custody it is in,
/// and not one that has ended since.
fn was_shown(found: &Task, round: &mut Round<'_>) -> Result<bool, Stop> {
    let reported = *round.need::<kind::Reported>(read::id(found).clone())?;
    Ok(reported == Some(custody::place(found)))
}
