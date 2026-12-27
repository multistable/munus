// SPDX-License-Identifier: Apache-2.0
//! The tasks a read of a seat names, and their order (§13, the read `{seat}`): those the seat sent
//! that are open, in the order they were opened, and those at the seat in the order of its head.

use munus_kernel::project::seat::{in_order, sent as sent_by};
use munus_kernel::saying::ending::closed;
use munus_kernel::saying::task::{Position, id, parts_mut};
use munus_kernel::shape::ledger::{Id, Revision, Time};
use munus_kernel::shape::task::{Canceled, Ending, Noted, Task};
use munus_kernel::shape::turn::{Item, Served};

use super::sent;
use crate::talk::seat;

/// The task `name` that ana sent bo, opened at second `started` by the entry `entry`, where a kernel
/// that keeps it opened it.
fn task(name: &str, started: u64, entry: Option<u64>) -> Task {
    let mut task = sent("x", &seat("agent", "ana"), &seat("agent", "bo")).task;
    if let Task::Waiting(waiting) = &mut task {
        waiting.id = Id(name.to_owned());
    }
    let (envelope, history) = parts_mut(&mut task);
    envelope.lifetime.started = Time(started);
    history.positions = (entry.into_iter())
        .map(|entry| Noted {
            position: Position::Waiting,
            at: Revision(entry),
        })
        .collect();
    task
}

/// What a seat sent is named in the order it was opened: by the second, then the entry, then the
/// count in the id, and never by the id's letters.
///
/// Scenario: seven tasks that ana sent bo, given in no order: two of one entry, `task-9` and
/// `task-10`; one of the same second and an earlier entry, `task-70`; one of an earlier second and a
/// later id, `task-80`; two of that second whose entry is not kept, `task-3` and `task-20`; and
/// `task-4`, which she canceled.
///
/// Expected behavior:
/// - they are named `task-3`, `task-20`, `task-80`, `task-70`, `task-9`, `task-10`, and the one
///   that ended is not;
/// - of bo, who sent none of them, none is named.
#[test]
fn what_a_seat_sent_is_named_in_the_order_it_was_opened() {
    let tasks = [
        task("task-10", 5, Some(9)),
        task("task-20", 1, None),
        task("task-9", 5, Some(9)),
        task("task-80", 1, Some(2)),
        task("task-70", 5, Some(8)),
        task("task-3", 1, None),
        closed(
            task("task-4", 1, None),
            Ending::Canceled(Canceled::Party),
            Time(2),
        )
        .unwrap(),
    ];

    let ana = sent_by(&tasks, &seat("agent", "ana"));
    let bo = sent_by(&tasks, &seat("agent", "bo"));

    let named: Vec<&str> = ana.iter().map(|task| id(task).0.as_str()).collect();
    assert_eq!(
        named,
        [
            "task-3", "task-20", "task-80", "task-70", "task-9", "task-10"
        ]
    );
    assert!(bo.is_empty(), "{bo:?}");
}

/// The tasks at a seat are named in the order its head was first served each, once, and one the head
/// was not served is not named.
///
/// Scenario: a head served `task-2`, a message, `task-1`, `task-2` again and `task-5`; the tasks to
/// name are `task-1`, `task-2` and `task-7`.
///
/// Expected behavior:
/// - `task-2` is named at the place 0 and `task-1` at the place 2, and nothing else is.
#[test]
fn the_tasks_at_a_seat_are_named_in_the_order_its_head_was_served_them() {
    let head = [
        (Item::Task, "task-2"),
        (Item::Joined, "message-1"),
        (Item::Task, "task-1"),
        (Item::Task, "task-2"),
        (Item::Task, "task-5"),
    ]
    .map(|(word, fact)| Served {
        seat: seat("agent", "bo"),
        word,
        fact: Id(fact.to_owned()),
    });
    let ids = ["task-1", "task-2", "task-7"].map(|id| Id(id.to_owned()));

    let named = in_order(&ids, &head);

    assert_eq!(named, [(0, &ids[1]), (2, &ids[0])]);
}
