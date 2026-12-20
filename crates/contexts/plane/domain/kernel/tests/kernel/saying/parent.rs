// SPDX-License-Identifier: Apache-2.0
//! A send under a turn (§10, §1.5): §10's table row by row, the parent a named turn gives, the
//! stamp of the task it opens, and the budget it draws from the nearest one above.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter, Name, Time};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::task::Stamp;

use crate::saying::world::World;
use crate::talk::{name, seat};

/// A space in which ana sent bo `x` with 10 on `money` and `y` with nothing, and bo took both and
/// opened its turn `u` fetching both, and its turn `w` fetching `task-1` alone.
fn turned() -> World {
    let mut world = World::new(&["ana", "bo", "cy"], &[]);
    let bo = seat("agent", "bo");
    for (content, budget) in [("x", 10), ("y", 0)] {
        let stated = Send {
            to: Addressed::Seat(bo.clone()),
            content: Digest(content.to_owned()),
            deadline: None,
            expires: None,
            budget: if budget > 0 {
                vec![(Meter(name("money")), Amount(budget))]
            } else {
                Vec::new()
            },
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        };
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-1", "task-2"] {
        world.must(
            "bo",
            Some(bo.clone()),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    world.pull(
        "bo",
        &bo,
        "u",
        &[&Id("task-1".to_owned()), &Id("task-2".to_owned())],
    );
    world.pull("bo", &bo, "w", &[&Id("task-1".to_owned())]);
    world
}

/// bo's send to cy, saying `turn` of its turn, naming `parent`, with `budget` on `money`.
fn under(turn: Option<Said>, parent: Option<&str>, budget: i64) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(seat("agent", "cy")),
        content: Digest(format!("part {turn:?} {parent:?} {budget}")),
        deadline: None,
        expires: None,
        budget: if budget > 0 {
            vec![(Meter(name("money")), Amount(budget))]
        } else {
            Vec::new()
        },
        turn,
        parent: parent.map(|parent| Id(parent.to_owned())),
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    })
}

/// `who` takes `task`, pulls it in a turn of its own, and sends to `to` under that turn, with
/// nothing on any meter.
fn relay(world: &mut World, who: &str, task: &str, to: &str) {
    let at = seat("agent", who);
    world.must(
        who,
        Some(at.clone()),
        Stated::Take(Taking::Task(Id(task.to_owned()))),
    );
    let turn = format!("{who}'s");
    world.pull(who, &at, &turn, &[&Id(task.to_owned())]);
    let mut stated = under(Some(named(&turn)), None, 0);
    if let Stated::Send(send) = &mut stated {
        send.to = Addressed::Seat(seat("agent", to));
    }
    world.must(who, Some(at), stated);
}

/// A turn named.
fn named(turn: &str) -> Said {
    Said::Turn(Name(turn.to_owned()))
}

/// §10's table is decided row by row in its order, each refused row with its code.
///
/// Scenario: in a space where bo holds `task-1` and `task-2` and has two turns open, `u`, which
/// fetched both, and `w`, which fetched `task-1` (§10); bo sends to cy saying, in turn: nothing;
/// nothing, naming a parent; `turn: none` naming a parent; a turn never pulled; `u` naming no
/// parent; `u` naming a task it did not fetch; and, after the clock moves past `w`'s hour, `w`.
/// What varies is what the send says of its turn and its parent.
///
/// Expected behavior:
/// - saying nothing is refused `turn_unnamed`, with a parent `parent_without_turn`;
/// - `turn: none` with a parent is refused `parent_without_turn`;
/// - a turn never pulled is refused `no_such_turn`;
/// - `u` with no parent is refused `parent_unnamed`, and with `task-3` `not_fetched`;
/// - `w` past its hour is refused `turn_ended`.
#[test]
fn each_row_of_the_table_of_a_send_s_turn_refuses_with_its_code() {
    let mut world = turned();
    let refused = |code: &str| {
        Ok(Err(Refusal {
            code: Name(code.to_owned()),
            rule: None,
            values: Values::None,
        }))
    };
    let bo = || Some(seat("agent", "bo"));
    let cases = [
        (under(None, None, 0), "turn_unnamed"),
        (under(None, Some("task-1"), 0), "parent_without_turn"),
        (
            under(Some(Said::None), Some("task-1"), 0),
            "parent_without_turn",
        ),
        (under(Some(named("never")), None, 0), "no_such_turn"),
        (under(Some(named("u")), None, 0), "parent_unnamed"),
        (under(Some(named("u")), Some("task-3"), 0), "not_fetched"),
    ];
    for (stated, code) in cases {
        assert_eq!(world.act("bo", bo(), stated), refused(code), "{code}");
    }
    world.now = Time(60 * 60);
    assert_eq!(
        world.act("bo", bo(), under(Some(named("w")), None, 0)),
        refused("turn_ended")
    );
}

/// A send under a named turn has the task it names among those the turn fetched as its parent,
/// one deeper, stamped with the nearest budget above, and draws its budget there; `turn: none`
/// has no parent.
///
/// Scenario: in the space where bo's turn `u` fetched `task-1`, which carries 10 on `money`, and
/// `task-2`, which carries none (§1.5, §10); bo sends to cy under `u` naming `task-1` with 4 on
/// `money`; then naming `task-2` with nothing; then under `u` naming `task-1` with 7; cy takes
/// `task-3`, pulls it in a turn of its own and sends to ana under it; ana takes that task, pulls
/// it in a turn of its own and sends to bo under it; then bo says `turn: none`.
///
/// Expected behavior:
/// - the first opens `task-3`, whose parent is `task-1`, at depth 2, the nearest budget on `money`
///   `task-1`'s; it carries 4 drawn on `task-1`, under which 4 is allotted;
/// - the second opens `task-4` under `task-2`, at depth 2, with no budget above it, since
///   `task-2` carries none and nothing above it does;
/// - 7 is more than the 6 left, and is refused `over_budget` with 6 left;
/// - a send by cy under a turn that fetched `task-3` opens `task-5` at depth 3, whose nearest
///   budget on `money` is `task-3`'s own; and a send by ana under a turn that fetched `task-5`,
///   which carries none, opens `task-6` at depth 4 whose nearest is still `task-3`'s, read off its
///   parent's stamp;
/// - `turn: none` opens a task with no parent, at depth 1.
#[test]
fn a_send_under_a_turn_has_its_parent_its_stamp_and_draws_its_budget() {
    let mut world = turned();
    let bo = || Some(seat("agent", "bo"));
    let money = || Meter(name("money"));
    world.must("bo", bo(), under(Some(named("u")), Some("task-1"), 4));
    let three = world.task(&Id("task-3".to_owned())).cloned().unwrap();
    assert_eq!(
        task::envelope(&three).source.parent,
        Some(Id("task-1".to_owned()))
    );
    assert_eq!(
        task::history(&three).stamp,
        Stamp {
            depth: 2,
            nearest: vec![(money(), Id("task-1".to_owned()))],
        }
    );
    let carried = world
        .state
        .budgets
        .get(&(Id("task-3".to_owned()), money()))
        .cloned()
        .unwrap();
    assert_eq!(carried.budget.drawn_on, Some(Id("task-1".to_owned())));
    let above = world
        .state
        .budgets
        .get(&(Id("task-1".to_owned()), money()))
        .cloned()
        .unwrap();
    assert_eq!(above.allotted, Amount(4));
    world.must("bo", bo(), under(Some(named("u")), Some("task-2"), 0));
    let four = world.task(&Id("task-4".to_owned())).cloned().unwrap();
    assert_eq!(
        task::history(&four).stamp,
        Stamp {
            depth: 2,
            nearest: Vec::new(),
        }
    );
    assert_eq!(
        world.act("bo", bo(), under(Some(named("u")), Some("task-1"), 7)),
        Ok(Err(Refusal {
            code: Name("over_budget".to_owned()),
            rule: None,
            values: Values::Left(Amount(6)),
        }))
    );
    relay(&mut world, "cy", "task-3", "ana");
    let five = world.task(&Id("task-5".to_owned())).cloned().unwrap();
    assert_eq!(
        task::history(&five).stamp,
        Stamp {
            depth: 3,
            nearest: vec![(money(), Id("task-3".to_owned()))],
        }
    );
    relay(&mut world, "ana", "task-5", "bo");
    let six = world.task(&Id("task-6".to_owned())).cloned().unwrap();
    assert_eq!(
        task::history(&six).stamp,
        Stamp {
            depth: 4,
            nearest: vec![(money(), Id("task-3".to_owned()))],
        }
    );
    world.must("bo", bo(), under(Some(Said::None), None, 0));
    let seven = world.task(&Id("task-7".to_owned())).cloned().unwrap();
    assert_eq!(task::envelope(&seven).source.parent, None);
    assert_eq!(task::history(&seven).stamp.depth, 1);
}
