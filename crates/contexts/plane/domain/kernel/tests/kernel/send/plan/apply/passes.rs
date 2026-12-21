// SPDX-License-Identifier: Apache-2.0
//! A plan's pass that opens (§5): its author's `send` under the apply's id, stating its addresses,
//! its plan and its selection, opening its message and a task at each address; the guards on
//! messages read again, counting nothing; the turn and the parent its making fixed, not read again.

use munus_kernel::acts::{Stated, recorded_under};
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task;
use munus_kernel::shape::act::{Act, Gated};
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Fact, Id, Name, Outcome, Time};
use munus_kernel::shape::machine::{Receipt, Referred};
use munus_kernel::shape::seats::Waking;
use munus_kernel::shape::turn::{Item, Served};
use munus_kernel::time::gated as positions;

use super::{applied, ended, made_plan, to};
use crate::saying::acts::{AGENTS, send};
use crate::saying::world::{World, digest};
use crate::send::hops::chain;
use crate::send::messages::past;
use crate::send::plan::{planned, waiting};
use crate::send::selection::seats;
use crate::send::wakes::{card, registration};
use crate::talk::{lined, name, per, principal, seat};

/// The id the plane makes for the `n`-th fact of the kind `kind`, as `gated-act-1`.
fn id(kind: &str, n: u32) -> Id {
    Id::made(&Name(kind.to_owned()), u64::from(n))
}

/// A plan's pass is its author's `send` under the apply's id, stating the addresses in their
/// order, the plan's digest and the selection's, with the message and a task at each address,
/// each task's deadline counted from the plan's admission; the plan passed; and its answer names
/// the message, the tasks' root. It appends nothing to any guard.
///
/// Scenario: at 0 ana plans `the notice` to the selection of `agent/bo` and `agent/cy`, in that
/// order; at 100 she applies it (§4.2; §4.7; §5; §6.7).
///
/// Expected behavior:
/// - its entry is ana's `send` as `agent/ana` under the apply's id, admitted, stating the list of
///   `agent/bo` and `agent/cy`, then the pairs `plan` with the plan's digest and `selection` with
///   the selection's, naming `message-1`, `task-1` and `task-2`; nothing fell due before it and
///   nothing follows it;
/// - its facts are the plan passed at 100, the message, `task-1` at `agent/bo` and `task-2` at
///   `agent/cy`, each of `message-1`, under no parent at depth 1, due 14 days after 0;
/// - each task is served to its address's head;
/// - it appends nothing to the guards on messages;
/// - its answer names `message-1`, the root of `task-1` and `task-2` (§4.7), with no outcome.
#[test]
fn a_plans_pass_is_its_authors_send_of_what_the_plan_holds() {
    let mut world = World::new(&AGENTS, &[]);
    let plan = made_plan(&mut world, to(&["bo", "cy"], "the notice"));
    let made = waiting(&world, "gated-act-1");
    world.now = Time(100);
    let to = seats(&["bo", "cy"]);

    let verdict = applied(&mut world, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");

    let entry = verdict.act.as_ref().expect("an entry");
    assert_eq!(
        (
            entry.act,
            recorded_under(entry),
            entry.outcome,
            &entry.declared.said,
            &entry.declared.fields
        ),
        (
            Act::Send,
            Some((
                principal("ana"),
                Some(seat("agent", "ana")),
                Id(format!("act-{}", world.acts))
            )),
            Outcome::Admitted,
            &vec![Said::Seats(to.clone())],
            &vec![
                (name("plan"), Said::Digest(plan.clone())),
                (name("selection"), Said::Digest(digest(&to))),
            ]
        )
    );
    assert_eq!(
        entry.effects,
        [id("message", 1), id("task", 1), id("task", 2)].map(Effect::from)
    );
    assert!(verdict.due.is_empty() && verdict.follows.is_empty());
    assert_eq!(
        verdict.facts.first(),
        Some(&Fact::Gated(Gated::Passed(positions::passed(
            made,
            Time(100)
        ))))
    );
    assert_eq!(verdict.facts.len(), 4);
    for (n, at) in [(1, &to[0]), (2, &to[1])] {
        let found = world.task(&id("task", n)).expect("a task");
        assert_eq!(
            (
                task::to(found),
                task::message(found),
                &task::envelope(found).source.parent,
                task::history(found).stamp.depth,
                task::deadline(task::envelope(found))
            ),
            (at, &id("message", 1), &None, 1, Some(Time(1_209_600)))
        );
    }
    assert_eq!(
        verdict.heads,
        [(&to[0], 1), (&to[1], 2)].map(|(at, n)| Served {
            seat: at.clone(),
            word: Item::Task,
            fact: id("task", n),
        })
    );
    assert_eq!(verdict.measures, []);
    assert_eq!(
        verdict.receipt,
        Some(Receipt {
            refers: Referred::Message(id("message", 1)),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// The rate, the burst and the limit for a pair counted a plan when it was made, and its pass
/// reads them again counting nothing: a plan exactly at a line passes, while a message said
/// beside it is past it.
///
/// Scenario: under the burst's line of 2 a minute, ana plans `x` to the selection of `agent/bo` and
/// `agent/cy`, sends `y` to `agent/di`, and applies the plan; in another space, under the limit for
/// a pair of 1 a day, ana plans `x` to `agent/bo` and applies it (§5; §6.7).
///
/// Expected behavior:
/// - the send is refused `burst` at its line of 2 a minute, admitting it from 60;
/// - each apply is admitted, opening a task at each address of its plan, and appends nothing.
#[test]
fn a_plans_pass_reads_the_guards_on_messages_again_and_counts_nothing() {
    let mut burst = World::new(&AGENTS, &[]);
    burst.lines = vec![lined("burst", per(2, 60))];
    let plan = made_plan(&mut burst, to(&["bo", "cy"], "x"));
    let beside = Send {
        content: Digest("y".to_owned()),
        ..send(&seat("agent", "di"), Vec::new())
    };
    let mut pair = World::new(&AGENTS, &[]);
    pair.lines = vec![lined("limit for a pair", per(1, 86_400))];
    let paired = made_plan(&mut pair, to(&["bo"], "x"));

    let refused = burst.act("ana", Some(seat("agent", "ana")), Stated::Send(beside));
    let at_burst = applied(&mut burst, "ana", "ana", &plan);
    let at_pair = applied(&mut pair, "ana", "ana", &paired);

    assert_eq!(refused, Ok(Err(past("burst", (2, 60), Some(60)))));
    for (came, opened) in [(at_burst, 2), (at_pair, 1)] {
        let verdict = came.expect("built").expect("admitted");
        assert_eq!(
            (verdict.act.map(|entry| entry.act), verdict.measures.len()),
            (Ok(Act::Send), 0)
        );
        let tasks = (verdict.facts.iter())
            .filter(|fact| task::of(fact).is_some())
            .count();
        assert_eq!(tasks, opened);
    }
}

/// A plan's pass records the turn its making stated, under the parent its making fixed, and does
/// not read the turn again: a turn ended since stops nothing.
///
/// Scenario: ana sends `k1` to bo, opening `task-1`, which bo takes and pulls in his turn `u1`; bo
/// plans `onward` to the selection of `agent/cy` and `agent/di` in `u1`; he attends `u1`, ending it;
/// he applies the plan (§5; §10).
///
/// Expected behavior:
/// - the apply is admitted; its entry states the pair `turn` with `u1` after `plan` and
///   `selection`;
/// - each task it opens is under `task-1`, at depth 2.
#[test]
fn a_plans_pass_keeps_its_turn_and_parent_and_reads_the_turn_no_more() {
    let mut world = chain(1, Vec::new());
    let stated = Send {
        turn: Some(Turned::Turn(name("u1"))),
        ..planned(Addressed::Selection(seats(&["cy", "di"])), "onward")
    };
    let made = world.must("bo", Some(seat("agent", "bo")), Stated::Send(stated));
    let Some(Referred::Plan(plan)) = made.receipt.map(|receipt| receipt.refers) else {
        panic!("no plan's answer");
    };
    world.must("bo", Some(seat("agent", "bo")), Stated::Attend(name("u1")));

    let verdict = applied(&mut world, "bo", "bo", &plan.digest)
        .expect("built")
        .expect("admitted");

    let fields: Vec<_> = (verdict.act.iter())
        .flat_map(|entry| {
            entry
                .declared
                .fields
                .iter()
                .map(|(field, _)| field.0.clone())
        })
        .collect();
    assert_eq!(fields, ["plan", "selection", "turn"]);
    let parents: Vec<_> = (verdict.facts.iter())
        .filter_map(task::of)
        .map(|found| {
            (
                task::envelope(found).source.parent.clone(),
                task::history(found).stamp.depth,
            )
        })
        .collect();
    assert_eq!(parents, [0, 1].map(|_| (Some(id("task", 1)), 2)));
}

/// A plan to one seat is a plan of a selection of that seat: its pass opens one task there, due at
/// the deadline it stated, and answers with that task; past that deadline, its expiry, an apply is
/// refused.
///
/// Scenario: in one space ana plans `due` to `agent/bo`, stating a deadline of 500, and applies it
/// at 100; in another she applies the same plan at 600 (§4.7; §5).
///
/// Expected behavior:
/// - the first apply states the list of `agent/bo` alone, opens `task-1` there due at 500, and
///   answers with `task-1` alone, with no outcome;
/// - the second is refused `plan_ended`, carrying the state `expired`.
#[test]
fn a_plan_to_one_seat_passes_as_a_selection_of_it_and_its_task_carries_its_deadline() {
    let stated = || Send {
        deadline: Some(Time(500)),
        ..planned(Addressed::Seat(seat("agent", "bo")), "due")
    };
    let mut world = World::new(&AGENTS, &[]);
    let plan = made_plan(&mut world, stated());
    let mut late = World::new(&AGENTS, &[]);
    let late_plan = made_plan(&mut late, stated());
    world.now = Time(100);
    late.now = Time(600);

    let verdict = applied(&mut world, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");
    let refused = applied(&mut late, "ana", "ana", &late_plan);

    assert_eq!(
        verdict.act.map(|entry| entry.declared.said),
        Ok(vec![Said::Seats(vec![seat("agent", "bo")])])
    );
    let found = world.task(&id("task", 1)).expect("a task");
    assert_eq!(
        (task::to(found), task::deadline(task::envelope(found))),
        (&seat("agent", "bo"), Some(Time(500)))
    );
    assert_eq!(
        verdict
            .receipt
            .map(|receipt| (receipt.refers, receipt.outcome)),
        Some((Referred::One(id("task", 1)), None))
    );
    assert_eq!(refused, Ok(Err(ended("expired"))));
}

/// A plan's pass meets the wake a direct send to its selection meets: where a card at one of its
/// addresses says arrivals wake it, the wake owed there is not built, and the apply stops as not
/// built before anything opens, the plan still waiting; once that card is gone, it passes.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy`; bo's registration then
/// gives a card that says arrivals wake bo; ana applies the plan; bo's card is then taken away,
/// and ana applies it again (§4.7; §5; §8.4, rule 7: a wake owed at an address of a selection is
/// not built).
///
/// Expected behavior:
/// - the first apply stops as not built, a wake owed at an address of a selection; the plan still
///   waits, and nothing is appended;
/// - the second is ana's `send`, opening a task at each address.
#[test]
fn a_plans_pass_stops_where_a_card_at_an_address_says_arrivals_wake_it() {
    let mut world = World::new(&AGENTS, &[]);
    let plan = made_plan(&mut world, to(&["bo", "cy"], "x"));
    let made = waiting(&world, "gated-act-1");
    let bo = registration(&world, "bo");
    world
        .state
        .cards
        .insert(bo.clone(), card(Waking::OnArrival));
    let before = world.state.entries.len();

    let stopped = applied(&mut world, "ana", "ana", &plan);
    let entries = world.state.entries.len();
    let still = world.state.facts.get(&id("gated act", 1)).cloned();
    world.state.cards.remove(&bo);
    let passed = applied(&mut world, "ana", "ana", &plan);

    assert_eq!(
        stopped,
        Err(NotBuilt(
            "a wake owed at an address of a selection (§4.7; §8.4, rule 7)"
        ))
    );
    assert_eq!(entries, before);
    assert_eq!(still, Some(Fact::Gated(Gated::Waiting(made))));
    assert_eq!(
        passed.map(|came| came.map(|verdict| verdict.act.map(|entry| entry.act))),
        Ok(Ok(Ok(Act::Send)))
    );
    assert_eq!(world.tasks().len(), 2);
}
