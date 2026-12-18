// SPDX-License-Identifier: Apache-2.0
//! The guards of the acts on a task that the walk and the acts' own tests reach seldom or never:
//! a task that waits at a cap or was set aside, an act in a capacity, a late answer by a holder of
//! the task's seat, a late act decided by the seat its author held the task as, a parent not held where a budget is stated, a draw on a budget overrun, the
//! conditions under which an attend completes, a sender's act as another seat or under a guard on
//! messages, and the owner's redrive (§1.5, §4.4 to §4.6, §7, §10).

use munus_kernel::acts::{Answering, Assigned, Canceling, Made, Stated, Taking, Witnessed};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Amount, Digest, Fact, Id, Meter, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::{Author, Capacity, Credential};
use munus_kernel::shape::task::{Gated, Task, Waiting};

use crate::saying::acts::{AGENTS, bare, by, one, refusal, send, sent, words};
use crate::saying::world::World;
use crate::talk::{name, seat, space};

/// Returns `world` with `task-1` put back as `change` makes it of the task waiting there.
fn changed(world: &mut World, change: impl FnOnce(Waiting) -> Task) {
    let task = match world.state.facts.get(&one()).cloned() {
        Some(Fact::Task(Task::Waiting(waiting))) => change(waiting),
        other => panic!("no task waiting: {other:?}"),
    };
    world.state.facts.insert(one(), Fact::Task(task));
}

/// Puts `task-1` back in `world` as waiting at a cap, as it waited.
pub fn at_a_cap(world: &mut World) {
    changed(world, |waiting| {
        Task::Gated(Gated {
            id: waiting.id,
            envelope: waiting.envelope,
            message: waiting.message,
            to: waiting.to,
            history: waiting.history,
        })
    });
}

/// An act on a task that waits at a cap is refused `gated` where its author may act on it, whose
/// before what state; and a take of one set aside stops as not built.
///
/// Scenario: ana sends `x` to bo, and the task is put as waiting at a cap of bo's seat (§4.4,
/// §4.5, §8.1); cy, holding neither the task nor its seat, takes it, reports on it and answers it;
/// then bo does each. Then it is put as set aside, and bo takes it.
///
/// Expected behavior:
/// - cy's take is refused `not_holder`, and its report and answer `not_custodian`;
/// - bo's take, report and answer are each refused `gated`;
/// - the take of the task set aside stops as not built.
#[test]
fn an_act_on_a_task_at_a_cap_is_refused_gated_and_a_take_of_one_set_aside_is_not_built() {
    let mut world = sent(&seat("agent", "bo"));
    at_a_cap(&mut world);
    let report = Stated::Report(Report {
        task: one(),
        completion: false,
    });
    let acts = || {
        [
            Stated::Take(Taking::Task(one())),
            report.clone(),
            Stated::Answer(Answering::Task(one())),
        ]
    };
    let stranger: Vec<_> = acts()
        .into_iter()
        .map(|stated| by(&mut world, "cy", stated))
        .collect();
    assert_eq!(
        stranger,
        ["not_holder", "not_custodian", "not_custodian"].map(|code| Ok(Err(refusal(code))))
    );
    for stated in acts() {
        assert_eq!(by(&mut world, "bo", stated), Ok(Err(refusal("gated"))));
    }
    let mut world = sent(&seat("agent", "bo"));
    changed(&mut world, |waiting| {
        Task::Waiting(Waiting {
            aside: Some(Time(0)),
            ..waiting
        })
    });
    assert_eq!(
        by(&mut world, "bo", Stated::Take(Taking::Task(one()))),
        Err(NotBuilt("a take of a task set aside"))
    );
}

/// An act on a task or a turn made in a capacity it names stops as not built.
///
/// Scenario: ana sends `x` to bo; bo takes `task-1` naming the capacity of `review/space`, a seat
/// its own seat holds (§2, §8.1, step 5).
///
/// Expected behavior:
/// - it stops as not built.
#[test]
fn an_act_on_a_task_in_a_capacity_it_names_stops_as_not_built() {
    let mut world = sent(&seat("agent", "bo"));
    let made = Made {
        credential: Credential("bo".to_owned()),
        space: space(),
        seat: Some(seat("agent", "bo")),
        capacity: Some(Capacity::Seat(seat("review", "space"))),
        under: None,
        id: Id("in-capacity".to_owned()),
        digest: Digest("in-capacity's".to_owned()),
        stated: Stated::Take(Taking::Task(one())),
    };
    assert_eq!(
        world.decided(&made),
        Err(NotBuilt(
            "an act in a capacity it names, on a task or a turn"
        ))
    );
}

/// A late answer is recorded of a holder of the task's seat that never held the task.
///
/// Scenario: cy sends `x` to `review/space`, which ana and bo hold; bo takes it and answers it;
/// then ana, which never held it, answers it (§4.5, §8.1).
///
/// Expected behavior:
/// - ana's answer is recorded as `late`.
#[test]
fn a_late_answer_by_a_holder_of_the_task_s_seat_is_recorded() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(Answering::Task(one())),
    );
    assert_eq!(
        words(&by(
            &mut world,
            "ana",
            Stated::Answer(Answering::Task(one()))
        )),
        [(Act::Answer, vec![bare("late")])]
    );
}

/// A late answer or completion report by a former custodian is decided by the seat it held the
/// task as, as every act on a custody is: made as another of its principal's seats it is refused
/// `not_custodian`, and made as that seat it is recorded as that seat.
///
/// Scenario: bo attends `agent/bo` and `agent/bo-2`; ana sends `x` to `agent/bo`, which bo takes
/// as `agent/bo` and reports on, and ana cancels it; bo then answers it, and reports its
/// completion, as `agent/bo-2`, then as `agent/bo` (§4.5: an act after the end is late; §8.1: of a
/// task its author held, as the seat it held it as; §2, §4.4).
///
/// Expected behavior:
/// - each act as `agent/bo-2` is refused `not_custodian`;
/// - each act as `agent/bo` is recorded `late`, by bo as `agent/bo`.
#[test]
fn a_late_act_is_decided_by_the_seat_its_author_held_the_task_as() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "bo",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "bo-2"),
            incarnation: None,
        })),
    );
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    for stated in [
        Stated::Take(Taking::Task(one())),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    ] {
        world.must("bo", Some(seat("agent", "bo")), stated);
    }
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Cancel(Canceling::Task(one())),
    );
    let late = [
        Stated::Answer(Answering::Task(one())),
        Stated::Report(Report {
            task: one(),
            completion: true,
        }),
    ];

    for stated in late {
        let other = world.act("bo", Some(seat("agent", "bo-2")), stated.clone());
        let own = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert_eq!(other, Ok(Err(refusal("not_custodian"))), "{stated:?}");
        assert!(matches!(own, Ok(Ok(_))), "{stated:?}: {own:?}");
        let entry = world.state.entries.last().expect("the late act's entry");
        assert_eq!(entry.declared.said, vec![bare("late")], "{stated:?}");
        assert!(
            matches!(&entry.author, Author::Principal { principal, seat: at, .. }
                if principal.0 == name("bo") && *at == seat("agent", "bo")),
            "{stated:?}: {:?}",
            entry.author
        );
    }
}

/// A send that states a budget under a parent its author does not hold is refused
/// `not_custodian`, and one that draws on a budget overrun is refused `overrun`.
///
/// Scenario: ana sends bo `x` with 10 on `money`; bo takes it, pulls it in its turn `u`, and
/// records a cost of 11 on it (§1.5, §10). bo then sends to cy under `u` with 0 on `money`. Apart,
/// the same with no cost, but the task is put back with the plane, as a release leaves it: bo, no
/// longer its custodian, sends under `u` with 1, and then with nothing on any meter.
///
/// Expected behavior:
/// - the send after the overrun is refused `overrun`, an amount of 0 included;
/// - the send under a parent bo no longer holds is refused `not_custodian`, and the same with no
///   budget is admitted.
#[test]
fn a_budgeted_send_under_a_parent_not_held_or_overrun_is_refused() {
    let money = || Meter(name("money"));
    let turned = || {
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
        world
    };
    let under = |budget: Option<i64>| {
        let mut stated = send(&seat("agent", "cy"), Vec::new());
        stated.turn = Some(Said::Turn(name("u")));
        stated.budget = budget.map_or_else(Vec::new, |amount| vec![(money(), Amount(amount))]);
        stated.content = Digest(format!("{budget:?}"));
        Stated::Send(stated)
    };
    let mut world = turned();
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: one(),
        meter: money(),
        amount: Amount(11),
    }));
    world.must("bo", Some(seat("agent", "bo")), cost);
    assert_eq!(
        by(&mut world, "bo", under(Some(0))),
        Ok(Err(refusal("overrun")))
    );

    let mut world = turned();
    let released = match world.task(&one()).cloned() {
        Some(Task::Taken(taken)) => Task::Waiting(Waiting {
            id: taken.id,
            envelope: taken.envelope,
            message: taken.message,
            to: taken.to,
            taken_on: None,
            aside: None,
            history: taken.history,
        }),
        other => panic!("no task taken: {other:?}"),
    };
    world.state.facts.insert(one(), Fact::Task(released));
    assert_eq!(
        by(&mut world, "bo", under(Some(1))),
        Ok(Err(refusal("not_custodian")))
    );
    assert!(matches!(by(&mut world, "bo", under(None)), Ok(Ok(_))));
}

/// An attend completes no task that its cursor has not shown, none another holds, and none its
/// seat took on under an earlier custody; and past its hour its turn is refused `turn_ended`.
///
/// Scenario: ana sends bo `x`; bo takes it and pulls it in `u`, and reports no cursor; bo attends
/// `u` (§4.4, §4.6). Then the same, the cursor shown, but the task put as taken on under an
/// earlier custody; bo attends. Then the same, shown, and an hour on bo attends.
///
/// Expected behavior:
/// - with no cursor, the attend ends the turn and completes nothing;
/// - taken on before, it completes nothing;
/// - an hour on, it is refused `turn_ended`.
#[test]
fn an_attend_completes_only_what_was_shown_and_never_taken_on_and_is_refused_past_its_hour() {
    let pulled = || {
        let mut world = sent(&seat("agent", "bo"));
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(one())),
        );
        world.pull("bo", &seat("agent", "bo"), "u", &[&one()]);
        world
    };
    let mut world = pulled();
    let attended = by(&mut world, "bo", Stated::Attend(name("u")));
    assert_eq!(words(&attended), [(Act::Attend, vec![bare("u")])]);
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Taken)
    );

    let mut world = pulled();
    world.shown_through("bo", &seat("agent", "bo"));
    match world.state.facts.get_mut(&one()) {
        Some(Fact::Task(Task::Taken(taken))) => taken.taken_on = Some(Time(0)),
        other => panic!("no task taken: {other:?}"),
    }
    let attended = by(&mut world, "bo", Stated::Attend(name("u")));
    assert_eq!(words(&attended), [(Act::Attend, vec![bare("u")])]);

    let mut world = pulled();
    world.shown_through("bo", &seat("agent", "bo"));
    world.now = Time(60 * 60);
    assert_eq!(
        by(&mut world, "bo", Stated::Attend(name("u"))),
        Ok(Err(refusal("turn_ended")))
    );
}

/// A sender's act made as a seat other than the one it sent as stops as not built.
///
/// Scenario: ana registers a second seat, `agent/ana2`; she sends `x` to bo as `agent/ana`, then
/// cancels it as `agent/ana2` (§7).
///
/// Expected behavior:
/// - the cancel as another seat stops as not built.
#[test]
fn a_sender_s_act_as_another_seat_is_not_built() {
    let mut world = sent(&seat("agent", "bo"));
    let take = munus_kernel::seats::take::Take {
        seat: seat("agent", "ana2"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    assert_eq!(
        world.act(
            "ana",
            Some(seat("agent", "ana2")),
            Stated::Cancel(Canceling::Task(one()))
        ),
        Err(NotBuilt(
            "an act on a task made as a seat other than the one it was sent as"
        ))
    );
}

/// The owner's redrive offers a task set aside again, its releases started again; a party that is
/// neither the owner nor the role's declarer, acting with no seat, is refused `not_holder`.
///
/// Scenario: ana sends `x` to bo, and the task is put as set aside after 3 releases (§4.5); ana,
/// acting with no seat, assigns it; then the owner does.
///
/// Expected behavior:
/// - ana's assign is refused `not_holder`;
/// - the owner's records `assign` stating `redrive`, and the task is waiting, no longer set aside,
///   redriven once, its releases 0.
#[test]
fn the_owner_s_redrive_offers_a_task_set_aside_again() {
    let mut world = sent(&seat("agent", "bo"));
    changed(&mut world, |mut waiting| {
        waiting.history.releases = 3;
        Task::Waiting(Waiting {
            aside: Some(Time(0)),
            ..waiting
        })
    });
    let redrive = || Stated::Assign(Assigned::Task(one()));
    assert_eq!(
        world.act("ana", None, redrive()),
        Ok(Err(refusal("not_holder")))
    );
    let redriven = world.act("owner", None, redrive());
    assert_eq!(words(&redriven), [(Act::Assign, vec![bare("redrive")])]);
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), task::Position::Waiting);
    assert_eq!(
        (
            task::history(&found).redrives,
            task::history(&found).releases
        ),
        (1, 0)
    );
}

/// A custody is acted under as the seat it was taken as: its taker acting as another seat of its
/// own is no custodian; and an act whose author's registration has lapsed records the lapse and
/// is refused.
///
/// Scenario: ana sends `x` to bo; bo, who also registers `agent/bo2`, takes `task-1` as
/// `agent/bo`, then reports on it as `agent/bo2` (§4.4). Then the role `agent` is put as stating
/// a lease of 90 seconds that work breaks, and bo reports on it as `agent/bo` at 0, and again at
/// 200, when its registration's silence has run out (§8.1, steps 3 and 4; §3.3, rule 5).
///
/// Expected behavior:
/// - the report as `agent/bo2` is refused `not_custodian`;
/// - under the lease, the report at 0 is admitted: nothing has fallen due on its chain;
/// - the report at 200 is refused `not_holder`, after the plane's `end` of bo's registration,
///   `lapsed`, due at 90;
/// - `task-1` is back with the plane at its seat.
#[test]
fn a_custody_is_acted_under_as_its_seat_and_a_lapsed_chain_is_recorded_first() {
    let mut world = sent(&seat("agent", "bo"));
    let take = munus_kernel::seats::take::Take {
        seat: seat("agent", "bo2"),
        incarnation: None,
    };
    world.must("bo", None, Stated::Take(Taking::Seat(take)));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let report = || {
        Stated::Report(Report {
            task: one(),
            completion: false,
        })
    };
    assert_eq!(
        world.act("bo", Some(seat("agent", "bo2")), report()),
        Ok(Err(refusal("not_custodian")))
    );
    if let Some(role) = world.state.roles.get_mut(&name("agent")) {
        role.lease = Some(munus_kernel::shape::seats::Lease {
            silence: Time(90),
            breaks: munus_kernel::shape::seats::Breaks::Work,
        });
    }
    assert!(matches!(by(&mut world, "bo", report()), Ok(Ok(_))));
    world.now = Time(200);
    let Ok(Err(refused)) = by(&mut world, "bo", report()) else {
        panic!("the report at 200 was not refused");
    };
    let ends: Vec<_> = world
        .state
        .entries
        .iter()
        .filter(|entry| entry.act == Act::Reaction(Reaction::End))
        .map(|entry| (entry.declared.said.clone(), entry.outcome))
        .collect();
    assert_eq!(refused, refusal("not_holder"));
    assert_eq!(
        ends,
        vec![(
            vec![bare("lapsed")],
            munus_kernel::shape::ledger::Outcome::Applied { due: Time(90) }
        )]
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Waiting)
    );
}

/// A task its seat took on under an earlier custody stays taken on when it is taken again, and an
/// amendment offered is taken by its custodian alone, while it stands.
///
/// Scenario: ana sends `x` to bo, and the task is put back with the plane as taken on at time 0, as
/// a release of work taken on leaves it (§4.4); bo takes it. Then ana amends it to an earlier
/// deadline, an offer, and cy takes the amendment while the offer stands (§7).
///
/// Expected behavior:
/// - after bo's take the task is `taken`, taken on at time 0, and not unattended;
/// - cy's take of the amendment is refused `no_offer`, and the offer still stands.
#[test]
fn a_task_taken_on_before_stays_so_and_an_offer_is_its_custodian_s_alone() {
    let mut world = sent(&seat("agent", "bo"));
    changed(&mut world, |waiting| {
        Task::Waiting(Waiting {
            taken_on: Some(Time(0)),
            ..waiting
        })
    });
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let taken = world.task(&one()).cloned().unwrap();
    assert!(matches!(&taken, Task::Taken(taken) if taken.taken_on == Some(Time(0))));
    assert!(!task::unattended(&taken));
    let earlier = Stated::Amend(Amend {
        task: one(),
        deadline: Time(500),
    });
    world.must("ana", Some(seat("agent", "ana")), earlier);
    assert_eq!(
        by(&mut world, "cy", Stated::Take(Taking::Amendment(one()))),
        Ok(Err(refusal("no_offer")))
    );
    let offer = world.task(&one()).map(|found| task::history(found).offer);
    assert_eq!(offer, Some(Some(Time(500))));
}

/// A custody is held by the principal that took it: another principal attending the same seat
/// later records no cost as its custodian, and an attend completes no task another holds.
///
/// Scenario: ana sends `x` to bo and bo takes it; bo's registration of `agent/bo` is then put as
/// ended and cy's put as live in its place, and cy, acting as `agent/bo`, records a cost of 1 on
/// `money` (§1.5). Apart, ana sends `x` to bo and `y` to cy, each takes its own, and bo's turn `u`
/// is put as fetching cy's task; bo's cursor is shown through, and bo attends `u` (§4.6).
///
/// Expected behavior:
/// - cy's cost is refused `no_power`;
/// - bo's attend completes nothing: cy's task stays `taken`.
#[test]
fn a_custody_is_its_taker_s_and_no_one_else_s() {
    use munus_kernel::shape::seats::{Hold, Holder, Live};
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let registration = Id("hold-2".to_owned());
    let Some(Fact::Hold(Hold::Live(live))) = world.state.facts.get(&registration).cloned() else {
        panic!("no registration of bo's");
    };
    world.state.facts.remove(&registration);
    let cy = Live {
        id: Id("cy's of bo".to_owned()),
        holder: Holder::Principal(munus_kernel::shape::parties::Principal(name("cy"))),
        ..live
    };
    world
        .state
        .facts
        .insert(cy.id.clone(), Fact::Hold(Hold::Live(cy)));
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: one(),
        meter: munus_kernel::shape::ledger::Meter(name("money")),
        amount: Amount(1),
    }));
    assert_eq!(
        world.act("cy", Some(seat("agent", "bo")), cost),
        Ok(Err(refusal("no_power")))
    );

    let mut world = sent(&seat("agent", "bo"));
    let mut other = send(&seat("agent", "cy"), Vec::new());
    other.content = Digest("y".to_owned());
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(other));
    let two = Id("task-2".to_owned());
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(two.clone())),
    );
    world.pull("bo", &seat("agent", "bo"), "u", &[&two]);
    world.shown_through("bo", &seat("agent", "bo"));
    by(&mut world, "bo", Stated::Attend(name("u")))
        .unwrap()
        .unwrap();
    assert_eq!(
        world.task(&two).map(task::position),
        Some(task::Position::Taken)
    );
}
