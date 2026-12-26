// SPDX-License-Identifier: Apache-2.0
//! What an act puts back to wait at its seat, as its verdict shows it (§3.3, rule 5; §8.2, step 10):
//! the tasks (`back`, `put_back`), the registrations the same act ends, whose doors serve them no more
//! (`ends`), and a task moved once more among the act's facts (`put`). What becomes of them at a
//! door is `queue`'s.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::read;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id};
use crate::shape::seats::Hold;
use crate::shape::task::Task;

/// Returns the tasks of `stepped` that wait at their seats and that someone has had in hand: each
/// the act puts back to wait is among them, given back, its question answered once it was given
/// back, or sent again after it was set aside; and none that the act opens, which its send keys.
pub(crate) fn back(stepped: &[Task]) -> Vec<&Task> {
    (stepped.iter())
        .filter(|found| task::position(found) == task::Position::Waiting)
        .filter(|found| !task::history(found).formers.is_empty())
        .collect()
}

/// Returns the tasks of `stepped` that the act puts back to wait at their seats: those of [`back`]
/// that did not wait there before it.
///
/// # Errors
///
/// [`Stop::Ask`] where a task as it stood before the act is not known.
pub(crate) fn put_back<'t>(
    stepped: &'t [Task],
    round: &mut Round<'_>,
) -> Result<Vec<&'t Task>, Stop> {
    let mut returned = Vec::new();
    for found in back(stepped) {
        let was = round.need::<kind::Task>(task::id(found).clone())?.as_ref();
        if was.is_some_and(|was| task::position(was) != task::Position::Waiting) {
            returned.push(found);
        }
    }
    Ok(returned)
}

/// Whether the act of `verdict` ends the hold `registration`.
pub(crate) fn ends(verdict: &Verdict, registration: &Id) -> bool {
    (verdict.facts.iter().filter_map(read::hold)).any(|hold| match hold {
        Hold::Ended(ended) => ended.id == *registration,
        Hold::Live(_) => false,
    })
}

/// Puts `moved` among `facts`, in the place of the same task where the act moved it already.
pub(crate) fn put(facts: &mut Vec<Fact>, moved: Task) {
    let was = (facts.iter_mut().rev())
        .find(|fact| task::of(fact).is_some_and(|was| task::id(was) == task::id(&moved)));
    match was {
        Some(was) => *was = Fact::Task(moved),
        None => facts.push(Fact::Task(moved)),
    }
}
