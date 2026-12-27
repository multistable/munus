// SPDX-License-Identifier: Apache-2.0
//! The tasks a read of a seat names (§13, the read `{seat}`), and the order it names them in: those
//! at the seat in the order of its head, and those it sent in the order they were opened. Its caller
//! reads the tasks and the head; which of them each list holds, and where each stands in it, is
//! decided here.

use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ledger::{Id, Name, Revision, Time};
use crate::shape::parties::Party;
use crate::shape::seats::Seat;
use crate::shape::task::Task;
use crate::shape::turn::{Item, Served};

/// When a task was opened, among the tasks of its space: at which second, at which entry of the
/// ledger, and which of those that entry opened, as the count in its id says. The entry is none for a
/// task that has not moved since a kernel older than its `positions` opened it, which so stands before
/// those opened in the same second.
pub type Opened = (Time, Option<Revision>, Option<u64>);

/// Returns when `found` was opened.
#[must_use]
pub fn opened(found: &Task) -> Opened {
    let first = task::history(found).positions.first();
    (
        task::envelope(found).lifetime.started,
        first.map(|noted| noted.at),
        task::id(found).count_of(&Name("task".into())),
    )
}

/// Returns those of `tasks` that the head `served` was served, each once, in the order it was first
/// served, with its place in the head.
#[must_use]
pub fn in_order<'a>(tasks: &[Id], served: &'a [Served]) -> Vec<(u64, &'a Id)> {
    let mut first: Vec<(u64, &Id)> = Vec::with_capacity(tasks.len());
    for (place, given) in (0..)
        .zip(served)
        .filter(|(_, given)| given.word == Item::Task)
    {
        if tasks.contains(&given.fact) && !first.iter().any(|(_, named)| **named == given.fact) {
            first.push((place, &given.fact));
        }
    }
    first
}

/// Returns the open tasks among `tasks` that `seat` sent, in the order they were opened.
#[must_use]
pub fn sent<'a>(tasks: impl IntoIterator<Item = &'a Task>, seat: &Seat) -> Vec<&'a Task> {
    let mut tasks_sent: Vec<&Task> = (tasks.into_iter())
        .filter(|found| {
            task::open(found)
                && matches!(task::sender(task::envelope(found)), Some(Party::Seat(by)) if by == seat)
        })
        .collect();
    tasks_sent.sort_by_key(|found| opened(found));
    tasks_sent
}
