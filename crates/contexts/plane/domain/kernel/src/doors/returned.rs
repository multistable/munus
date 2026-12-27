// SPDX-License-Identifier: Apache-2.0
//! What an act does to the tasks at their seats, as its verdict shows it (§3.3, rule 5; §8.2, step
//! 10): each task as the act leaves it (`stepped`), those it leaves waiting (`back`), those it takes
//! out of waiting (`left`, `gone`), the registrations it ends, whose doors serve them no more
//! (`ends`), and a task moved once more among its facts (`put`). What becomes of them at a door is
//! `queue`'s.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::read;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id};
use crate::shape::seats::{Hold, Seat};
use crate::shape::task::Task;

/// Returns each task among `facts` as the step that wrote them leaves it: at the last value it is
/// given there. An act may write one twice, first as what fell due on it leaves it and then as the
/// act itself does (§8.1, step 4): a question's time to reply run out leaves it waiting, and the act
/// closes it. They come in the order each was first written there. Each is found by its id, and not
/// by a search of those before it: one act may open a task at each of thousands of seats.
pub(crate) fn stepped(facts: &[Fact]) -> Vec<&Task> {
    let written = || facts.iter().filter_map(task::of);
    let mut last: BTreeMap<&Id, &Task> = BTreeMap::new();
    for found in written() {
        last.insert(task::id(found), found);
    }
    written()
        .filter_map(|found| last.remove(task::id(found)))
        .collect()
}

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
    (stepped(&verdict.facts).into_iter())
        .filter(|found| task::position(found) == task::Position::Waiting)
        .filter(|found| !opened(found))
        .collect()
}

/// Returns each task of `stepped` that waited before the act and waits no longer: its id, its seat
/// and whether it held the time of a next hand.
///
/// # Errors
///
/// [`Stop::Ask`] where a task as it stood is not known.
pub(crate) fn gone(stepped: &[Task], round: &mut Round<'_>) -> Result<Vec<(Id, Seat, bool)>, Stop> {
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
pub(crate) fn left(stepped: &[Task]) -> Vec<&Task> {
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
