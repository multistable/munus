// SPDX-License-Identifier: Apache-2.0
//! A send's budget, decided by admission (§1.5, §8.1): each meter it names built in or
//! declared, and each budget given whole to its task where nothing above carries one.

use munus_kernel::acts::{Made, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::shape::ask::kind;
use munus_kernel::shape::envelope::{Declared, Said};
use munus_kernel::shape::ledger::{Amount, Budget, Carried, Digest, Fact, Id, Meter};
use munus_kernel::shape::task::Task;

use crate::talk::{converse, kinds, line, made, name, refused_whole, seat, sending};

/// ana's send of `x` to bo, under the id `s1`, giving its task `budget`.
fn budgeted(budget: &[(&str, i64)]) -> Made {
    made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        Stated::Send(Send {
            to: Addressed::Seat(seat("agent", "bo")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: budget
                .iter()
                .map(|(meter, amount)| (Meter(name(meter)), Amount(*amount)))
                .collect(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
    )
}

/// The budget of `amount` on `meter` that the task `task-1` carries, drawn on nothing.
fn drawn_on_nothing(meter: &str, amount: i64) -> Budget {
    Budget {
        meter: Meter(name(meter)),
        amount: Amount(amount),
        drawn_on: None,
    }
}

/// A send that names no turn gives its task each budget it states whole, drawn on nothing.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to `agent/bo` under no turn, stating 10 on
/// `money` and 3 on `tokens`, the two meters built in, in the world of a plain send, where the
/// repeats guard alone is in force (§1.5).
///
/// Expected behavior:
/// - it asks what a plain send asks, round by round, and no meter;
/// - its entry states the address alone, and no budget;
/// - its task `task-1` carries 10 on `money` and 3 on `tokens`, each drawn on nothing;
/// - the verdict gives each of the two budgets to `task-1`, open, with nothing allotted, nothing
///   used and no overrun, in the order the send states them.
#[test]
fn a_send_that_names_no_turn_gives_its_task_each_budget_whole_drawn_on_nothing() {
    let (verdict, rounds) = converse::<Admit>(
        &budgeted(&[("money", 10), ("tokens", 3)]),
        &sending(vec![line("repeats")], 0),
    );

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Holders Revision Made Made",
            "OpenTurn Door Card Keyed"
        ]
    );
    assert_eq!(
        verdict.act.map(|entry| entry.declared),
        Ok(Declared {
            said: vec![Said::Seat(seat("agent", "bo"))],
            ..Declared::default()
        })
    );
    let given = vec![drawn_on_nothing("money", 10), drawn_on_nothing("tokens", 3)];
    let [Fact::Message(_), Fact::Task(Task::Waiting(task))] = verdict.facts.as_slice() else {
        panic!("{:?}", verdict.facts);
    };
    assert_eq!(task.envelope.declared.budgets, given);
    assert_eq!(
        verdict.budgets,
        given
            .into_iter()
            .map(|budget| Carried {
                carrier: Id("task-1".to_owned()),
                budget,
                open: true,
                allotted: Amount(0),
                used: Amount(0),
                overrun: false,
            })
            .collect::<Vec<_>>()
    );
}

/// A budget on a meter that is neither built in nor declared is refused, and one the space
/// declares is given.
///
/// Scenario: ana's send of `x` to bo under no turn, stating 5 on `minutes`, which is no meter
/// built in, in the world of a plain send: once where the space declares no meter `minutes`,
/// once where it declares one that nobody may record against (§1.5, §6.6).
///
/// Expected behavior:
/// - the send asks for the meter `minutes` in the round that names its other reads;
/// - where it is not declared, the verdict is the refusal `undeclared_meter` whole, under no
///   rule, carrying nothing of its own;
/// - where it is declared, the send is admitted, and `task-1` is given 5 on it.
#[test]
fn a_budget_on_a_meter_neither_built_in_nor_declared_is_refused_and_a_declared_one_is_given() {
    let act = budgeted(&[("minutes", 5)]);
    let mut undeclared = sending(vec![line("repeats")], 0);
    undeclared.put::<kind::Meter>(Meter(name("minutes")), None);
    let mut declared = sending(vec![line("repeats")], 0);
    declared.put::<kind::Meter>(Meter(name("minutes")), Some(Vec::new()));

    let (refused, rounds) = converse::<Admit>(&act, &undeclared);
    let (given, _) = converse::<Admit>(&act, &declared);

    assert_eq!(
        kinds(&rounds).get(2).map(String::as_str),
        Some("Chain Role Holders Rules Measure Meter Holders Revision Made Made")
    );
    assert_eq!(refused, Ok(refused_whole("undeclared_meter", None)));
    let given = given.unwrap();
    assert!(given.act.is_ok());
    assert_eq!(
        given
            .budgets
            .iter()
            .map(|carried| (&carried.carrier, &carried.budget))
            .collect::<Vec<_>>(),
        [(&Id("task-1".to_owned()), &drawn_on_nothing("minutes", 5))]
    );
}
