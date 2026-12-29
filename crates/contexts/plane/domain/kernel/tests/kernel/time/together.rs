// SPDX-License-Identifier: Apache-2.0
//! What an act records where two things fall due together on its way (§8.1, step 4; §8.2): the
//! end of a hold that gives back the task the act names, then that task's end at its deadline, or
//! the question on it that nobody replied to; and a task's expiry that passes the budget of the task
//! above it.

use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Fact, Id, Meter, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Principal;
use munus_kernel::shape::seats::{Hold, Holder, Region, Seat};
use munus_kernel::shape::task::{Changed, Task};

use super::react::leased;
use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::{name, seat};

/// The task `task-2`.
fn two() -> Id {
    Id("task-2".to_owned())
}

/// The meter `money`.
fn money() -> Meter {
    Meter(name("money"))
}

/// Returns a space in which bo registered `agent/bo` and bound `review/space`, ana sent `x` to
/// `review/space` and `y` to `agent/bo`, each with a deadline of 5, and bo took both at 0, `task-1`
/// under his binding and `task-2` under his registration; then the role `term` states a term of 5.
fn both_due_at_five(term: &str) -> World {
    let mut world = World::new(&AGENTS, &["bo"]);
    for (to, said) in [(seat("review", "space"), "x"), (seat("agent", "bo"), "y")] {
        let mut stated = send(&to, Vec::new());
        stated.deadline = Some(Time(5));
        stated.content = Digest(said.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in [one(), two()] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(id)),
        );
    }
    if let Some(role) = world.state.roles.get_mut(&name(term)) {
        role.term = Some(Time(5));
    }
    world
}

/// The id of the live hold of exactly `at` that `holder` holds.
fn live_hold(world: &World, holder: &Holder, at: &Seat) -> Id {
    world
        .state
        .facts
        .values()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live))
                if live.holder == *holder && live.region == Region::Seat(at.clone()) =>
            {
                Some(live.id.clone())
            }
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .unwrap()
}

/// The plane's `end`s from the entry `from` on, each as its word, its outcome and what it names.
fn ends_from(world: &World, from: usize) -> Vec<(Said, Outcome, Vec<Effect>)> {
    world.state.entries[from..]
        .iter()
        .filter(|entry| entry.act == Act::Reaction(Reaction::End))
        .map(|entry| {
            (
                entry.declared.said[0].clone(),
                entry.outcome,
                entry.effects.clone(),
            )
        })
        .collect()
}

/// A take refused records the end of its author's own registration and gives back no task that
/// another's hold of its place held: the task that hold's end returns is what the take acts on,
/// left to the plane with the end (§8.1, "Whose before what").
///
/// Scenario: cy bound `review/space` as `agent/cy`, and took `task-1`, which ana sent there, under
/// that binding, at 0; `agent` and `review` then each state a term of 5. At 5, when bo's
/// registration and cy's binding have both run out, bo takes `review/space` as `agent/bo` (§3.3,
/// rule 5; §8.1, step 4).
///
/// Expected behavior:
/// - the take is refused `not_holder`, bo's registration having ended on its way;
/// - the plane records the end of bo's registration alone, `expired` and due at 5;
/// - `task-1` is still in cy's hand, taken on, under a binding still live.
#[test]
fn a_refused_take_gives_back_no_task_that_another_s_hold_of_its_place_held() {
    let mut world = World::new(&AGENTS, &["cy"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(one())),
    );
    for role in ["agent", "review"] {
        if let Some(role) = world.state.roles.get_mut(&name(role)) {
            role.term = Some(Time(5));
        }
    }
    let registration = live_hold(
        &world,
        &Holder::Principal(Principal(name("bo"))),
        &seat("agent", "bo"),
    );
    let binding = live_hold(
        &world,
        &Holder::Seat(seat("agent", "cy")),
        &seat("review", "space"),
    );
    world.now = Time(5);
    let before = world.state.entries.len();

    let came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Seat(Take {
            seat: seat("review", "space"),
            incarnation: None,
        })),
    );

    assert!(
        matches!(&came, Ok(Err(refusal)) if refusal.code == name("not_holder")),
        "{came:?}"
    );
    assert_eq!(
        ends_from(&world, before),
        vec![(
            bare("expired"),
            Outcome::Applied { due: Time(5) },
            vec![Effect::from(registration)]
        )]
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(Position::Working)
    );
    assert_eq!(
        live_hold(
            &world,
            &Holder::Seat(seat("agent", "cy")),
            &seat("review", "space")
        ),
        binding
    );
}

/// An act on a task whose hold ends on its way, refused, records the hold's end, its author's own
/// fact, which gives the task back, and not the task's end at its deadline, which is what it acts
/// on.
///
/// Scenario: bo took `task-1` at `review/space` under his binding, and `task-2` at `agent/bo` under
/// his registration, both at 0, each task with a deadline of 5; a role then states a term of 5. At
/// 5 bo acts on a task whose hold is of that role: a report on `task-2` and a cost of 1 on
/// `money` on it, where `agent` states the term; a report on `task-1`, where `review` does (§3.3,
/// rule 5; §5; §8.1, step 4; §8.2: a hold's end comes before a task's deadline). What varies is the
/// act and the role. A refused act commits only what fell due on its author's own facts (§8.1,
/// "Whose before what").
///
/// Expected behavior:
/// - the reports and the cost on `task-2` are refused `not_holder`, the report on `task-1`
///   `not_custodian`;
/// - the plane records the end of the hold by its term alone, `expired` and due at 5;
/// - the task has not closed, and its last custody ended as returned at 5, when the hold's end
///   gave it back.
#[test]
fn a_refused_act_on_a_task_whose_hold_ends_on_its_way_records_the_return_and_not_the_expiry() {
    let bo = || Holder::Principal(Principal(name("bo")));
    let report = |task| {
        Stated::Report(Report {
            task,
            completion: false,
        })
    };
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: two(),
        meter: money(),
        amount: Amount(1),
    }));
    let cases = [
        (
            "agent",
            report(two()),
            two(),
            bo(),
            seat("agent", "bo"),
            "not_holder",
        ),
        (
            "agent",
            cost,
            two(),
            bo(),
            seat("agent", "bo"),
            "not_holder",
        ),
        (
            "review",
            report(one()),
            one(),
            Holder::Seat(seat("agent", "bo")),
            seat("review", "space"),
            "not_custodian",
        ),
    ];

    for (term, stated, named, holder, held, code) in cases {
        let mut world = both_due_at_five(term);
        let hold = live_hold(&world, &holder, &held);
        world.now = Time(5);
        let before = world.state.entries.len();

        let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert!(
            matches!(&came, Ok(Err(refusal)) if refusal.code == name(code)),
            "{stated:?}: {came:?}"
        );
        let due = Outcome::Applied { due: Time(5) };
        assert_eq!(
            ends_from(&world, before),
            vec![(bare("expired"), due, vec![Effect::from(hold)])],
            "{stated:?}"
        );
        let standing = world.task(&named).map(|found| {
            let closed = match found {
                Task::Closed(closed) => Some((closed.ending, closed.ended)),
                Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
            };
            let last = task::history(found).formers.last();
            (closed, last.map(|former| (former.changed, former.ended)))
        });
        assert_eq!(
            standing,
            Some((None, Some((Changed::Returned, Time(5))))),
            "{stated:?}"
        );
    }
}

/// An act on a task whose holder's hold ends on its way, refused, records that end, which gives the
/// task back, and leaves the question on it open, with nothing recorded of its time to reply.
///
/// Scenario: under a lease of 30 that work breaks, ana and bo registered at 0, and ana sent bo
/// `task-1` with a deadline of 100; bo takes it, and at 10 asks ana about it, to be replied to by
/// 20, which is the last work under its hold. At 50 bo reports on it (§3.3, rule 5; §5; §8.1, step
/// 4, and "What a refused act commits").
///
/// Expected behavior:
/// - the report is refused `not_holder`, and the plane records one entry, the end of bo's hold;
/// - the task waits at its seat, its question open as bo left it and its deadline 100.
#[test]
fn a_refused_act_on_a_task_whose_hold_ends_on_its_way_leaves_its_question_open() {
    let mut world = leased(30, None, &["ana", "bo"]);
    let (ana, bo) = (seat("agent", "ana"), seat("agent", "bo"));
    let sent = Send {
        deadline: Some(Time(100)),
        ..send(&bo, Vec::new())
    };
    world.must("ana", Some(ana.clone()), Stated::Send(sent));
    world.must("bo", Some(bo.clone()), Stated::Take(Taking::Task(one())));
    world.now = Time(10);
    let question = Send {
        reply_by: Some(Time(20)),
        ..about(&ana, "task-1")
    };
    world.must("bo", Some(bo.clone()), Stated::Send(question));
    let pause = |world: &World| task::history(world.task(&one()).expect("task-1")).pause;
    let (before, asked) = (world.state.entries.len(), pause(&world));
    world.now = Time(50);

    let came = world.act(
        "bo",
        Some(bo),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );

    assert!(matches!(&came, Ok(Err(refusal)) if refusal.code == name("not_holder")));
    let recorded: Vec<Act> = (world.state.entries[before..].iter())
        .map(|entry| entry.act)
        .collect();
    assert_eq!(recorded, [Act::Reaction(Reaction::End)]);
    let standing = world.task(&one()).expect("task-1");
    assert!(matches!(standing, Task::Waiting(_)));
    assert!(asked.reply.is_some());
    assert_eq!(pause(&world), asked);
    assert_eq!(task::deadline(task::envelope(standing)), Some(Time(100)));
}

/// An expiry that passes the budget above its task carries that task among what fell due, in the
/// verdict of the act that recorded it.
///
/// Scenario: ana sent bo `x` with 10 on `money`; bo took `task-1` and, in his turn `u`, sent cy
/// `part` with 4 on `money` and a deadline of 5, allotted under `task-1`; cy took `task-2` and
/// recorded a cost of 12 on it, past its own budget. At 6 cy records a cost of 1 on `task-2`, on
/// whose way it expires, and what it used then counts at `task-1` (§1.5; §5; §8.1, step 4; §1.1:
/// an entry's effects name every fact it moves, and a verdict carries each).
///
/// Expected behavior:
/// - the cost is admitted, after the plane's `end` of `task-2` and its `overrun` on `money`, which
///   names `task-1`;
/// - its verdict carries `task-2` closed and `task-1` as it stands, in that order, then the cost's
///   own `task-2`.
#[test]
fn an_expiry_that_passes_the_budget_above_carries_its_task_among_what_fell_due() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), vec![(money(), Amount(10))])),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.pull("bo", &seat("agent", "bo"), "u", &[&one()]);
    let mut part = send(&seat("agent", "cy"), vec![(money(), Amount(4))]);
    part.turn = Some(Turned::Turn(name("u")));
    part.content = Digest("part".to_owned());
    part.deadline = Some(Time(5));
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(part));
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(two())),
    );
    let spend = |amount| {
        Stated::Witness(Witnessed::Cost(Cost {
            task: two(),
            meter: money(),
            amount: Amount(amount),
        }))
    };
    world.must("cy", Some(seat("agent", "cy")), spend(12));
    world.now = Time(6);

    let verdict = world.must("cy", Some(seat("agent", "cy")), spend(1));

    assert_eq!(
        verdict
            .entries()
            .map(|entry| (entry.act, entry.effects.clone()))
            .collect::<Vec<_>>(),
        [
            (Act::Reaction(Reaction::End), vec![Effect::from(two())]),
            (Act::Reaction(Reaction::Overrun), vec![Effect::from(one())]),
            (Act::Witness, vec![Effect::from(two())]),
        ]
    );
    let carried: Vec<(Id, Position)> = verdict
        .facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Task(found) => Some((task::id(found).clone(), task::position(found))),
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .collect();
    assert_eq!(
        carried,
        [
            (two(), Position::Closed),
            (one(), Position::Taken),
            (two(), Position::Closed),
        ]
    );
}
