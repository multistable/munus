// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a task's budget (§1.5, §8.3): its task's stakeholders see it, as the
//! seat a reader attends or in the capacity it names, and nothing where the task carries none on
//! that meter or does not exist.

use munus_kernel::project::{Project, Seen, Thing};
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::ledger::{Amount, Budget, Carried, Id, Meter};

use super::{lending, lent_read, read, reading};
use crate::talk::{converse, kinds, name};

/// A meter by its name.
fn meter(named: &str) -> Meter {
    Meter(name(named))
}

/// The budget of 10 on `money` that `task-1` carries, 4 allotted and 1 used under it.
fn carried() -> Carried {
    Carried {
        carrier: Id("task-1".to_owned()),
        budget: Budget {
            meter: meter("money"),
            amount: Amount(10),
            drawn_on: None,
        },
        open: true,
        allotted: Amount(4),
        used: Amount(1),
        overrun: false,
    }
}

/// A task's stakeholder sees its budget, and nothing where it carries none or the task does not
/// exist; a reader that is no stakeholder stops as not built.
///
/// Scenario: the world of ana's send to bo, where `task-1` carries 10 on `money`, 4 allotted and
/// 1 used under it, and none on `tokens`, and `task-9` is neither a task nor a gated act; ana, its
/// sender, reads the budget of `task-1` on each meter and that of `task-9` on `money`, and cy, who is no
/// stakeholder of `task-1`, reads its budget on `money` (§1.5, §8.3).
///
/// Expected behavior:
/// - ana's read of `task-1` on `money` asks, by kind, `Principal`, then `Chain`, `Task`, `Budget`
///   and `Owner`, which a read of a gated act's draw asks, and sees the budget whole;
/// - she sees nothing of `task-1` on `tokens`, nor of `task-9`;
/// - cy's read stops as not built, as no stakeholder's.
#[test]
fn a_task_s_stakeholder_sees_its_budget_and_nothing_where_it_carries_none() {
    let mut world = reading();
    world.put::<kind::Budget>((Id("task-1".to_owned()), meter("money")), Some(carried()));
    world.put::<kind::Budget>((Id("task-1".to_owned()), meter("tokens")), None);
    world.put::<kind::Budget>((Id("task-9".to_owned()), meter("money")), None);
    world.put::<kind::Gated>(Id("task-9".to_owned()), None);
    let of = |task: &str, named: &str| Thing::Budget(Id(task.to_owned()), meter(named));

    let (money, rounds) = converse::<Project>(&read("ana", of("task-1", "money")), &world);
    let (tokens, _) = converse::<Project>(&read("ana", of("task-1", "tokens")), &world);
    let (missing, _) = converse::<Project>(&read("ana", of("task-9", "money")), &world);
    let (by_cy, _) = converse::<Project>(&read("cy", of("task-1", "money")), &world);

    assert_eq!(kinds(&rounds), ["Principal", "Chain Task Budget Owner"]);
    assert_eq!(money, Ok(Seen::Budget(carried())));
    assert_eq!((tokens, missing), (Ok(Seen::Nothing), Ok(Seen::Nothing)));
    assert_eq!(
        by_cy,
        Err(NotBuilt("a reader that is no stakeholder of what it reads"))
    );
}

/// A reader in a capacity sees the budget of a task that names the seat its capacity covers,
/// and is stopped at that of a task that names neither of its seats.
///
/// Scenario: ana reads as `agent/ana` in the capacity of `team/x`, which her seat binds, the
/// budgets on `money` of two tasks: `lent-task`, sent from `team/x` to bo, carrying 10; and
/// `other-task`, sent from cy's seat to `team/c`, which names neither of her seats (§1.5, §2,
/// §8.3).
///
/// Expected behavior:
/// - she sees the budget of `lent-task` whole;
/// - the read of the budget of `other-task` stops as not built, a reader that is no
///   stakeholder of what it reads.
#[test]
fn a_reader_in_a_capacity_sees_the_budget_of_a_task_naming_its_seats_and_no_other() {
    let mut world = lending();
    let lent = Carried {
        carrier: Id("lent-task".to_owned()),
        ..carried()
    };
    world.put::<kind::Budget>(
        (Id("lent-task".to_owned()), meter("money")),
        Some(lent.clone()),
    );
    world.put::<kind::Budget>((Id("other-task".to_owned()), meter("money")), None);
    let of = |task: &str| lent_read(Thing::Budget(Id(task.to_owned()), meter("money")));

    let (seen, _) = converse::<Project>(&of("lent-task"), &world);
    let (stopped, _) = converse::<Project>(&of("other-task"), &world);

    assert_eq!(seen, Ok(Seen::Budget(lent)));
    assert_eq!(
        stopped,
        Err(NotBuilt("a reader that is no stakeholder of what it reads"))
    );
}
