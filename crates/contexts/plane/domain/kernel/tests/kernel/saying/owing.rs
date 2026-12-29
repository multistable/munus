// SPDX-License-Identifier: Apache-2.0
//! The acts of the party a task is owed to, a redrive, and a cost's record, decided by admission
//! over a space that answers from its own state (§1.5, §4.5, §7, §8.1); a cancel of the root of
//! several copies in `root`.

mod owner;
mod root;
mod seatless;

use munus_kernel::acts::{Assigned, Canceling, Stated, Taking, Witnessed};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Fact, Id, Meter, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Party;
use munus_kernel::shape::task::{Canceled, Ending, Task};

use crate::saying::acts::{AGENTS, bare, by, one, refusal, send, sent, words};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// The party a task is owed to cancels it and amends its deadline; no one else may, nothing is
/// done to a task that has ended, and an amendment that changes nothing is refused.
///
/// Scenario: ana sends `x` to bo with no deadline, so fourteen days (§4.2, §7). bo cancels it;
/// ana amends it to the same deadline, to a later one, to an earlier one; bo takes it and takes
/// the amendment offered; cy takes an amendment of it; then ana cancels it, and cancels it again,
/// and amends it.
///
/// Expected behavior:
/// - bo's cancel is refused `not_owed`, and ana's amendment to the same deadline `no_change`;
/// - the later deadline holds at once under generation 2, and leaves a message to bo about the
///   task; the earlier one is an offer, and the deadline stays;
/// - bo's take of the amendment makes it its deadline under generation 3, and cy's is refused
///   `no_offer`;
/// - ana's cancel records `cancel` stating `canceled` and the task ends `canceled`; her second
///   cancel and a later amendment are refused `closed`.
#[test]
fn the_party_a_task_is_owed_to_cancels_and_amends_it() {
    let mut world = sent(&seat("agent", "bo"));
    let fourteen = 14 * 24 * 60 * 60;
    let amend = |deadline| {
        Stated::Amend(Amend {
            task: one(),
            deadline: Time(deadline),
        })
    };
    let state = |world: &World| {
        let found = world.task(&one()).cloned().unwrap();
        let envelope = task::envelope(&found);
        (
            task::deadline(envelope),
            envelope.lifetime.generation.0,
            task::history(&found).offer,
        )
    };
    assert_eq!(
        by(&mut world, "bo", Stated::Cancel(Canceling::Task(one()))),
        Ok(Err(refusal("not_owed")))
    );
    assert_eq!(
        by(&mut world, "ana", amend(fourteen)),
        Ok(Err(refusal("no_change")))
    );
    let later = by(&mut world, "ana", amend(fourteen + 10))
        .unwrap()
        .unwrap();
    assert_eq!(state(&world), (Some(Time(fourteen + 10)), 2, None));
    let message = later.facts.iter().find_map(|fact| match fact {
        Fact::Message(message) => Some(message.clone()),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    });
    assert_eq!(
        message.map(|message| (message.to, message.envelope.about.map(|about| about.fact))),
        Some((
            munus_kernel::shape::parties::Party::Seat(seat("agent", "bo")),
            Some(one())
        ))
    );
    by(&mut world, "ana", amend(500)).unwrap().unwrap();
    assert_eq!(
        state(&world),
        (Some(Time(fourteen + 10)), 2, Some(Time(500)))
    );
    by(&mut world, "bo", Stated::Take(Taking::Task(one())))
        .unwrap()
        .unwrap();
    by(&mut world, "bo", Stated::Take(Taking::Amendment(one())))
        .unwrap()
        .unwrap();
    assert_eq!(state(&world), (Some(Time(500)), 3, None));
    assert_eq!(
        by(&mut world, "cy", Stated::Take(Taking::Amendment(one()))),
        Ok(Err(refusal("no_offer")))
    );
    assert_eq!(
        words(&by(
            &mut world,
            "ana",
            Stated::Cancel(Canceling::Task(one()))
        )),
        [(Act::Cancel, vec![bare("canceled")])]
    );
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed)) if closed.ending == Ending::Canceled(Canceled::Party))
    );
    assert_eq!(
        by(&mut world, "ana", Stated::Cancel(Canceling::Task(one()))),
        Ok(Err(refusal("closed")))
    );
    assert_eq!(by(&mut world, "ana", amend(9)), Ok(Err(refusal("closed"))));
}

/// A redrive is refused of a task that was not set aside, and of a party without the power.
///
/// Scenario: ana sends `x` to bo; bo assigns `task-1` again; then the owner does, acting with no
/// seat (§4.5, §12).
///
/// Expected behavior:
/// - bo's assign is refused `no_power`;
/// - the owner's is refused `not_set_aside`.
#[test]
fn a_redrive_is_refused_of_a_task_not_set_aside_and_by_a_party_without_the_power() {
    let mut world = sent(&seat("agent", "bo"));
    assert_eq!(
        by(&mut world, "bo", Stated::Assign(Assigned::Task(one()))),
        Ok(Err(refusal("no_power")))
    );
    assert_eq!(
        world.act("owner", None, Stated::Assign(Assigned::Task(one()))),
        Ok(Err(refusal("not_set_aside")))
    );
}

/// A cost is recorded by a party that held custody of its task, in §8.1's order, counts against
/// the nearest budget at or above the task, and records an overrun at a budget it passes.
///
/// Scenario: ana sends to bo with a budget of 10 on `money`, and bo takes the task (§1.5). bo
/// records costs on `money` of -5 and of 4; on `apples`, a meter not declared; on `task-9`, which
/// does not exist; cy records one, never having held it; then bo records 7.
///
/// Expected behavior:
/// - -5 is refused `negative_cost`, `apples` `undeclared_meter`, and `task-9` `no_power`, since bo
///   has no power over the meter but on a task it held, whose before what is there (§8.1); cy's
///   is refused `no_power`;
/// - bo's 4 records a `witness` stating `cost`, by `custodian`, and the budget has used 4;
/// - bo's 7 passes it: the plane's `overrun` stating `money` follows, and the budget has used 11
///   and records its overrun.
#[test]
fn a_cost_is_recorded_by_a_custodian_and_counts_against_its_task_s_budget() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let money = || Meter(name("money"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), vec![(money(), Amount(10))])),
    );
    by(&mut world, "bo", Stated::Take(Taking::Task(one())))
        .unwrap()
        .unwrap();
    let cost = |task: &str, meter: &str, amount: i64| {
        Stated::Witness(Witnessed::Cost(Cost {
            task: Id(task.to_owned()),
            meter: Meter(name(meter)),
            amount: Amount(amount),
        }))
    };
    assert_eq!(
        by(&mut world, "bo", cost("task-1", "money", -5)),
        Ok(Err(refusal("negative_cost")))
    );
    assert_eq!(
        by(&mut world, "bo", cost("task-1", "apples", 1)),
        Ok(Err(refusal("undeclared_meter")))
    );
    assert_eq!(
        by(&mut world, "bo", cost("task-9", "money", 1)),
        Ok(Err(refusal("no_power")))
    );
    assert_eq!(
        by(&mut world, "cy", cost("task-1", "money", 1)),
        Ok(Err(refusal("no_power")))
    );
    let recorded = by(&mut world, "bo", cost("task-1", "money", 4))
        .unwrap()
        .unwrap();
    let entry = recorded.act.as_ref().unwrap();
    assert_eq!(entry.declared.said, [bare("cost")]);
    assert!(
        entry
            .declared
            .fields
            .contains(&(name("by"), bare("custodian")))
    );
    let kept = |world: &World| {
        world
            .state
            .budgets
            .get(&(one(), money()))
            .map(|carried| (carried.used.0, carried.overrun))
    };
    assert_eq!(kept(&world), Some((4, false)));
    let passed = by(&mut world, "bo", cost("task-1", "money", 7));
    assert_eq!(
        words(&passed),
        [
            (Act::Witness, vec![bare("cost")]),
            (Act::Reaction(Reaction::Overrun), vec![bare("money")])
        ]
    );
    assert_eq!(kept(&world), Some((11, true)));
}

/// A cost on an id that names nothing tells only a party with power over the meter that nothing
/// is there: whose before what is there.
///
/// Scenario: the space declares the meter `minutes`, which `agent/cy` may record usage against
/// (§1.5, §8.1). di and cy each record a cost of 1 on `minutes` on `task-9`, which does not
/// exist.
///
/// Expected behavior:
/// - di's is refused `no_power`, and cy's `no_such_fact`.
#[test]
fn a_cost_on_an_id_that_names_nothing_is_no_such_fact_only_for_a_recorder() {
    let mut world = World::new(&AGENTS, &[]);
    let minutes = Meter(name("minutes"));
    world
        .meters
        .insert(minutes.clone(), vec![Party::Seat(seat("agent", "cy"))]);
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: Id("task-9".to_owned()),
        meter: minutes,
        amount: Amount(1),
    }));

    let stranger = by(&mut world, "di", cost.clone());
    let recorder = by(&mut world, "cy", cost);

    assert_eq!(stranger, Ok(Err(refusal("no_power"))));
    assert_eq!(recorder, Ok(Err(refusal("no_such_fact"))));
}

/// A custodian records a cost only as the seat it holds the task as: a cost made as another seat
/// its principal attends counts no custody, at an agent's seat or at a seat that parties hold.
///
/// Scenario: bo registers `agent/bo` and `agent/bo-2`, and `agent/bo` binds `review/space`. ana
/// sends `x` to `agent/bo` and `y` to `review/space`, and bo takes each as `agent/bo`. bo records
/// a cost of 2 on `money` on each, as `agent/bo-2` and then as `agent/bo` (§1.5: a cost is recorded
/// acting as the seat its author held the task as; §4.4).
///
/// Expected behavior:
/// - each cost made as `agent/bo-2` is refused `no_power`;
/// - each cost made as `agent/bo` is admitted.
#[test]
fn a_cost_counts_only_the_custody_held_as_the_seat_it_is_made_as() {
    let mut world = World::new(&["ana", "bo"], &["bo"]);
    world.must(
        "bo",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "bo-2"),
            incarnation: None,
        })),
    );
    for to in [seat("agent", "bo"), seat("review", "space")] {
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(send(&to, Vec::new())),
        );
    }
    let tasks = [one(), Id("task-2".to_owned())];
    for task in &tasks {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(task.clone())),
        );
    }
    let cost = |task: &Id| {
        Stated::Witness(Witnessed::Cost(Cost {
            task: task.clone(),
            meter: Meter(name("money")),
            amount: Amount(2),
        }))
    };

    let other: Vec<_> = tasks
        .iter()
        .map(|task| world.act("bo", Some(seat("agent", "bo-2")), cost(task)))
        .collect();
    let own: Vec<_> = tasks
        .iter()
        .map(|task| {
            world
                .act("bo", Some(seat("agent", "bo")), cost(task))
                .map(|came| came.is_ok())
        })
        .collect();

    assert_eq!(
        other,
        [Ok(Err(refusal("no_power"))), Ok(Err(refusal("no_power")))]
    );
    assert_eq!(own, [Ok(true), Ok(true)]);
}

/// A cost that passes a budget above its task carries that task in the verdict, whose overrun
/// entry names it.
///
/// Scenario: ana sends bo `x` with 10 on `money`; bo takes it, pulls it in its turn `u`, and sends
/// `y` to cy under `u` with no budget of its own, so its nearest budget is `task-1`'s (§1.5, §10).
/// cy takes `task-2` and records a cost of 11 on it.
///
/// Expected behavior:
/// - the plane's `overrun` stating `money` follows the witness;
/// - the verdict carries `task-1` as it stood, the task the overrun names.
#[test]
fn a_cost_that_passes_a_budget_above_carries_the_task_of_that_budget() {
    let money = || Meter(name("money"));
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
    let mut under = send(&seat("agent", "cy"), Vec::new());
    under.turn = Some(Said::Turn(name("u")));
    under.content = Digest("y".to_owned());
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(under));
    let two = Id("task-2".to_owned());
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(two.clone())),
    );
    let above = world.task(&one()).cloned().map(Fact::Task);

    let passed = by(
        &mut world,
        "cy",
        Stated::Witness(Witnessed::Cost(Cost {
            task: two,
            meter: money(),
            amount: Amount(11),
        })),
    );

    assert_eq!(
        words(&passed),
        [
            (Act::Witness, vec![bare("cost")]),
            (Act::Reaction(Reaction::Overrun), vec![bare("money")])
        ]
    );
    let carried = match &passed {
        Ok(Ok(verdict)) => above.is_some_and(|above| verdict.facts.contains(&above)),
        Ok(Err(_)) | Err(_) => false,
    };
    assert!(carried);
}

/// An entry of a verdict: its act, what it stated bare, and the facts it names.
type Written = (Act, Vec<munus_kernel::shape::envelope::Said>, Vec<Effect>);

/// The entries of di's completion of `task-3`, at the end of a chain whose middle budget was
/// stated on the meters of `middle`, in its order.
///
/// ana sends bo `x` with 5 on `tokens` and 5 on `money`, stated in that order; bo takes `task-1`
/// and, in his turn `u1`, sends cy `y` with 5 on each meter of `middle`, in its order, so that a
/// meter `middle` leaves out is drawn on `task-1`'s budget alone; cy takes
/// `task-2` and, in her turn `u2`, sends di `z` with 5 on `tokens` and 5 on `money`. di takes
/// `task-3` and records a cost of 9 on each meter; cy completes `task-2` while `task-3` is open;
/// then di completes `task-3`, and what it used reaches both budgets above it, past each (§1.5).
fn ending_below(middle: &[&str]) -> Vec<Written> {
    let meter = |named: &str| Meter(name(named));
    let budget = |meters: &[&str]| {
        meters
            .iter()
            .map(|named| (meter(named), Amount(5)))
            .collect()
    };
    let task = |number: u8| Id(format!("task-{number}"));
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), budget(&["tokens", "money"]))),
    );
    for (from, to, turn, number, meters) in [
        ("bo", "cy", "u1", 1, middle),
        ("cy", "di", "u2", 2, &["tokens", "money"]),
    ] {
        world.must(
            from,
            Some(seat("agent", from)),
            Stated::Take(Taking::Task(task(number))),
        );
        world.pull(from, &seat("agent", from), turn, &[&task(number)]);
        let mut part = send(&seat("agent", to), budget(meters));
        part.turn = Some(Said::Turn(name(turn)));
        part.content = Digest(format!("part {number}"));
        world.must(from, Some(seat("agent", from)), Stated::Send(part));
    }
    world.must(
        "di",
        Some(seat("agent", "di")),
        Stated::Take(Taking::Task(task(3))),
    );
    for named in ["tokens", "money"] {
        world.must(
            "di",
            Some(seat("agent", "di")),
            Stated::Witness(Witnessed::Cost(Cost {
                task: task(3),
                meter: meter(named),
                amount: Amount(9),
            })),
        );
    }
    let complete = |number: u8| {
        Stated::Report(Report {
            task: task(number),
            completion: true,
        })
    };
    world.must("cy", Some(seat("agent", "cy")), complete(2));
    world
        .must("di", Some(seat("agent", "di")), complete(3))
        .entries()
        .map(|entry| {
            (
                entry.act,
                entry.declared.said.clone(),
                entry.effects.clone(),
            )
        })
        .collect()
}

/// The overruns that one ending records follow their budgets in the order given, oldest first,
/// and each budget's meters in the order its own send stated them, not the ending task's.
///
/// Scenario: a chain of three tasks, each sent with 5 on `tokens` and on `money`, the last ending
/// past both budgets above it, as `ending_below` makes it (§1.5): once with every budget stated
/// `tokens, money`; once with the middle one, `task-2`'s, stated `money, tokens`.
///
/// Expected behavior:
/// - di's completion records its `report`, then the plane's `end` of `task-3`;
/// - then the overruns of `task-1` on `tokens` and on `money`, then of `task-2` on `tokens` and on
///   `money`;
/// - with `task-2`'s budget stated `money, tokens`, its overruns come on `money`, then on `tokens`.
#[test]
fn the_overruns_of_one_ending_follow_their_budgets_in_the_order_given_then_their_meters() {
    let task = |number: u8| Id(format!("task-{number}"));
    let overrun = |number: u8, named: &str| {
        (
            Act::Reaction(Reaction::Overrun),
            vec![bare(named)],
            vec![Effect::from(task(number))],
        )
    };
    let ended = || {
        vec![
            (
                Act::Report,
                vec![bare("report")],
                vec![Effect::from(task(3))],
            ),
            (
                Act::Reaction(Reaction::End),
                vec![bare("completed")],
                vec![Effect::from(task(3))],
            ),
            overrun(1, "tokens"),
            overrun(1, "money"),
        ]
    };

    let in_order = ending_below(&["tokens", "money"]);
    let reversed = ending_below(&["money", "tokens"]);

    let mut stated = ended();
    stated.extend([overrun(2, "tokens"), overrun(2, "money")]);
    assert_eq!(in_order, stated);
    let mut stated = ended();
    stated.extend([overrun(2, "money"), overrun(2, "tokens")]);
    assert_eq!(reversed, stated);
}

/// A budget that leaves out a meter keeps its place among the overruns of the meters it carries:
/// the chain on the meter it leaves out skips it, and its overrun on the one it carries still
/// follows the older budget's.
///
/// Scenario: a chain of three tasks, as `ending_below` makes it, whose middle budget, `task-2`'s,
/// is stated on `tokens` alone, so that `task-3`'s budget on `money` is drawn on `task-1`'s; the
/// last ends past every budget above it (§1.5).
///
/// Expected behavior:
/// - di's completion records its `report`, then the plane's `end` of `task-3`;
/// - then the overruns of `task-1` on `tokens` and on `money`, then of `task-2` on `tokens`, and
///   none of `task-2` on `money`.
#[test]
fn a_budget_that_leaves_out_a_meter_keeps_its_place_among_the_overruns() {
    let task = |number: u8| Id(format!("task-{number}"));
    let overrun = |number: u8, named: &str| {
        (
            Act::Reaction(Reaction::Overrun),
            vec![bare(named)],
            vec![Effect::from(task(number))],
        )
    };

    let skipped = ending_below(&["tokens"]);

    assert_eq!(
        skipped,
        [
            (
                Act::Report,
                vec![bare("report")],
                vec![Effect::from(task(3))],
            ),
            (
                Act::Reaction(Reaction::End),
                vec![bare("completed")],
                vec![Effect::from(task(3))],
            ),
            overrun(1, "tokens"),
            overrun(1, "money"),
            overrun(2, "tokens"),
        ]
    );
}
