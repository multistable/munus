// SPDX-License-Identifier: Apache-2.0
//! Whether a task still waits for a door's reply (§8.4, rule 2): the door's registration is live
//! and covers the task's seat, the task is open and nobody has it, once what is due on either is
//! counted (§8.1, step 4). What is due is counted and never recorded here: the end of a hold or of
//! a task that a reply finds due is the plane's own step to record (§8.2).

use crate::admit::due;
use crate::admit::task::covered;
use crate::admit::task::set::kept;
use crate::saying::joined::{self, Clock};
use crate::saying::{set, task};
use crate::seats::region;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::seats::Hold;
use crate::shape::task::Task;

/// Names the reads that [`moved_on`] rests on, as what is known so far tells them: the role of the
/// door's registration and what its lease rests on, and the set of a copy under a line.
pub fn reads(registration: &Id, found: &Task, round: &mut Round<'_>) {
    if let Some(Some(hold @ Hold::Live(live))) = round.read::<kind::Hold>(registration.clone())
        && let Some(Some(role)) = round.read::<kind::Role>(region::of(&live.region).1.clone())
    {
        due::reads(role, core::slice::from_ref(hold), round);
    }
    if let Some(id) = &task::history(found).set {
        round.read::<kind::Set>(id.clone());
    }
}

/// Returns why `found` no longer waits at `now` for the door of `registration`, as the code its
/// take there is refused with; none while it waits. `not_holder` where the registration has ended,
/// or its lease has run out, or it does not cover the task's seat; else `closed` where the task has
/// ended, or its deadline has come; else `taken` where a holder has it, or `gated` where it has not
/// started.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; as `covered::brought` for the
/// registration, and [`Stop::Fault`] for a copy whose set the store does not keep.
pub fn moved_on(
    registration: &Id,
    found: &Task,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<&'static str>, Stop> {
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) if region::covers(&live.region, task::to(found)) => live,
        Some(Hold::Live(_) | Hold::Ended(_)) | None => return Ok(Some("not_holder")),
    };
    if covered::brought(&[live], due::Fallen::default(), at, now, round)?.ended(&live.id) {
        return Ok(Some("not_holder"));
    }
    Ok(match found {
        Task::Waiting(_) => past(found, now, round)?.then_some("closed"),
        Task::Closed(_) => Some("closed"),
        Task::Taken(_) | Task::Working(_) => Some("taken"),
        Task::Gated(_) => Some("gated"),
    })
}

/// Returns whether the deadline of `found` has come by `now`: its own, which stands still while a
/// question stops its clock (§4.3), or for a copy under a line its set's, which does not (§4.7).
///
/// # Errors
///
/// As [`moved_on`], for a copy's set.
fn past(found: &Task, now: Time, round: &mut Round<'_>) -> Result<bool, Stop> {
    if let Some(id) = &task::history(found).set {
        return Ok(set::deadline(&kept(id, round)?) <= now);
    }
    let deadline = |found: &Task| task::deadline(task::envelope(found));
    let at = match joined::clock(found, now) {
        Clock::Runs => deadline(found),
        Clock::Stopped => None,
        Clock::RanOut(by) => deadline(&joined::unanswered(found.clone(), by)),
    };
    Ok(at.is_some_and(|at| at <= now))
}
