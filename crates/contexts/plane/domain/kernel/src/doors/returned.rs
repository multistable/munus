// SPDX-License-Identifier: Apache-2.0
//! What an act leaves waiting at its seat, as its verdict shows it (§3.3, rule 5; §8.2, step 10):
//! the tasks (`back`), the registrations the same act ends, whose doors serve them no more
//! (`ends`), and a task moved once more among the act's facts (`put`). What becomes of them at a
//! door is `queue`'s.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::read;
use crate::shape::ask::Verdict;
use crate::shape::ledger::{Fact, Id};
use crate::shape::seats::Hold;
use crate::shape::task::Task;

/// Returns the tasks of `verdict` that its act leaves waiting at their seats and did not open: each
/// the act puts back to wait, given back, its question answered once it was given back, or sent
/// again after it was set aside; and each that waited there before, which the act writes again, as
/// a message about it does; and none that the act opens, which its send keys. The act that opens a
/// task says its message.
pub(crate) fn back(verdict: &Verdict) -> Vec<&Task> {
    let opened = |found: &Task| {
        (verdict.facts.iter())
            .any(|fact| matches!(fact, Fact::Message(said) if said.id == *task::message(found)))
    };
    (verdict.facts.iter().filter_map(task::of))
        .filter(|found| task::position(found) == task::Position::Waiting)
        .filter(|found| !opened(found))
        .collect()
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
