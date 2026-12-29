// SPDX-License-Identifier: Apache-2.0
//! A pull made as the agent's seat it names (§2, §4.6): its turn is that seat's registration's,
//! it fetches only what that registration holds at the seat pulled at, in the order of the seat's
//! head, and a chain answered for another principal is a fault.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::turn::{self, Pull};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, Fault, Question, decide, kind};
use munus_kernel::shape::ledger::{Fact, Generation, Id};
use munus_kernel::shape::seats::{Hold, Holder, Region, Seat};
use munus_kernel::shape::turn::Turn;

use super::{code, pull};
use crate::saying::acts::{AGENTS, one, send, sent};
use crate::saying::world::World;
use crate::talk::{name, principal, seat};

/// `who`'s pull of the turn `named` at `review/space`, made as `made_as`, fetching `fetch`.
fn at_review(who: &str, made_as: &Seat, named: &str, fetch: &[&str]) -> Pull {
    Pull {
        seat: made_as.clone(),
        at: seat("review", "space"),
        ..pull(who, named, fetch)
    }
}

/// A space where ana registered `agent/ana`, cy `agent/cy`, and bo both `agent/bo` and
/// `agent/bo-2`, each of bo's binding `review/space`, a seat with two places.
fn two_seats() -> World {
    let mut world = World::new(&["ana", "bo", "cy"], &["bo"]);
    world.must(
        "bo",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "bo-2"),
            incarnation: None,
        })),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo-2")),
        Stated::Take(Taking::Seat(Take {
            seat: seat("review", "space"),
            incarnation: None,
        })),
    );
    world
}

/// The id of `who`'s live registration of exactly `at`.
fn registration(world: &World, who: &str, at: &Seat) -> Id {
    world
        .state
        .facts
        .values()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live))
                if live.holder == Holder::Principal(principal(who))
                    && live.region == Region::Seat(at.clone()) =>
            {
                Some(live.id.clone())
            }
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .expect("a registration")
}

/// The tasks the turn `named` of `registration`, at incarnation 1, fetched, in its order.
fn fetched(world: &World, registration: &Id, named: &str) -> Vec<Id> {
    let key = (registration.clone(), Generation(1), name(named));
    world.state.turns.get(&key).map_or_default(|found| {
        turn::fetched(found)
            .iter()
            .map(|fetched| fetched.task.clone())
            .collect()
    })
}

/// A pull is made as the agent's seat it names, whose registration's its turn is, and fetches a
/// task at the seat it pulls at only where its author holds it as a seat that registration covers;
/// one made as a seat that parties hold is made under no registration.
///
/// Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`; ana sends `x` there, and bo
/// takes it as `agent/bo-2` (§4.4, §4.6). At `review/space`, bo pulls `u` fetching it made as
/// `agent/bo`, then made as `review/space`; cy pulls it made as `agent/cy`; then bo pulls it made
/// as `agent/bo-2`.
///
/// Expected behavior:
/// - the pull made as `agent/bo` is refused `not_held`, the one made as `review/space`
///   `not_holder`, and cy's `not_held`, and none keeps a turn;
/// - the pull made as `agent/bo-2` keeps the turn `u`, open, under bo's registration of
///   `agent/bo-2`, fetching the task.
#[test]
fn a_pull_is_made_as_the_agent_s_seat_it_names_and_fetches_what_that_seat_s_registration_holds() {
    let mut world = two_seats();
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo-2")),
        Stated::Take(Taking::Task(one())),
    );

    let other = world.signal::<Fetch>(&at_review("bo", &seat("agent", "bo"), "u", &["task-1"]));
    let parties =
        world.signal::<Fetch>(&at_review("bo", &seat("review", "space"), "u", &["task-1"]));
    let stranger = world.signal::<Fetch>(&at_review("cy", &seat("agent", "cy"), "u", &["task-1"]));
    let turns = world.state.turns.len();
    world
        .signal::<Fetch>(&at_review("bo", &seat("agent", "bo-2"), "u", &["task-1"]))
        .unwrap();

    assert_eq!(code(&other), Some("not_held".to_owned()));
    assert_eq!(code(&parties), Some("not_holder".to_owned()));
    assert_eq!(code(&stranger), Some("not_held".to_owned()));
    assert_eq!(turns, 0);
    let held_as = registration(&world, "bo", &seat("agent", "bo-2"));
    let key = (held_as.clone(), Generation(1), name("u"));
    assert!(matches!(world.state.turns.get(&key), Some(Turn::Open(_))));
    assert_eq!(fetched(&world, &held_as, "u"), [one()]);
}

/// A pull of tasks held as two of its author's seats is refused whole, whatever the order it names
/// them in, and whether or not the turn of one of the seats has ended.
///
/// Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`; ana sends `x` and `y`
/// there, and bo takes `task-1` as `agent/bo` and `task-2` as `agent/bo-2` (§4.6, §8.1). bo pulls
/// both at `review/space` in each order, made as each seat; then pulls `task-1` in `u` made as
/// `agent/bo` and attends `u` as `agent/bo`, and pulls both again in each order, made as each seat.
///
/// Expected behavior:
/// - before the turn ends, each pull is refused `not_held`;
/// - once `agent/bo`'s `u` has ended, each made as `agent/bo` is refused `turn_ended`, and each
///   made as `agent/bo-2` `not_held`.
#[test]
fn a_pull_of_tasks_held_as_two_of_its_author_s_seats_is_refused_whatever_the_order() {
    let mut world = two_seats();
    for content in ["x", "y"] {
        let mut stated = send(&seat("review", "space"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for (id, held_as) in [("task-1", "bo"), ("task-2", "bo-2")] {
        world.must(
            "bo",
            Some(seat("agent", held_as)),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    let orders = [["task-1", "task-2"], ["task-2", "task-1"]];
    let pulled = |world: &mut World| -> Vec<Option<String>> {
        orders
            .iter()
            .flat_map(|fetch| [("bo", fetch), ("bo-2", fetch)])
            .map(|(made_as, fetch)| {
                code(&world.signal::<Fetch>(&at_review("bo", &seat("agent", made_as), "u", fetch)))
            })
            .collect()
    };

    let before = pulled(&mut world);
    world
        .signal::<Fetch>(&at_review("bo", &seat("agent", "bo"), "u", &["task-1"]))
        .unwrap();
    world.must("bo", Some(seat("agent", "bo")), Stated::Attend(name("u")));
    let after = pulled(&mut world);

    let held = Some("not_held".to_owned());
    let ended = Some("turn_ended".to_owned());
    assert_eq!(before, vec![held.clone(); 4]);
    assert_eq!(after, [ended.clone(), held.clone(), ended, held]);
}

/// A pull names the seat its tasks are at: a task its puller holds at its own agent's seat is not
/// held by a pull at a seat that parties hold.
///
/// Scenario: bo's `agent/bo` holds `review/space`; ana sends `x` to `agent/bo`, and bo takes it
/// (§4.6). bo pulls it at `review/space` made as `agent/bo`, then at `agent/bo`.
///
/// Expected behavior:
/// - the pull at `review/space` is refused `not_held`, and keeps no turn;
/// - the pull at `agent/bo` is heard and keeps the turn.
#[test]
fn a_task_its_puller_holds_at_its_own_agent_s_seat_is_not_held_by_a_pull_at_another_seat() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );

    let elsewhere = world.signal::<Fetch>(&at_review("bo", &seat("agent", "bo"), "u", &["task-1"]));
    let turns = world.state.turns.len();
    world
        .signal::<Fetch>(&pull("bo", "u", &["task-1"]))
        .unwrap();

    assert_eq!(code(&elsewhere), Some("not_held".to_owned()));
    assert_eq!(turns, 0);
    let held_as = registration(&world, "bo", &seat("agent", "bo"));
    assert_eq!(fetched(&world, &held_as, "u"), [one()]);
}

/// A pull fetches its tasks in the order of the seat's head, each once, whatever the order it
/// names them in, and that order is not the order of their ids.
///
/// Scenario: ana sends bo ten tasks, `task-1` to `task-10`, and bo takes `task-9`, then
/// `task-10`, so its head holds `task-9` first, and by id `task-10` comes first (§4.6). bo pulls
/// `u` naming `task-10` then `task-9`, and `v` naming `task-9`, `task-10` and `task-9`.
///
/// Expected behavior:
/// - each turn fetched `task-9` then `task-10`.
#[test]
fn a_pull_fetches_its_tasks_in_the_order_of_the_seat_s_head_whatever_the_order_it_names() {
    let mut world = World::new(&AGENTS, &[]);
    for n in 1..=10 {
        let mut stated = send(&seat("agent", "bo"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(format!("task {n}"));
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-9", "task-10"] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }

    world
        .signal::<Fetch>(&pull("bo", "u", &["task-10", "task-9"]))
        .unwrap();
    world
        .signal::<Fetch>(&pull("bo", "v", &["task-9", "task-10", "task-9"]))
        .unwrap();

    let held_as = registration(&world, "bo", &seat("agent", "bo"));
    let in_head = [Id("task-9".to_owned()), Id("task-10".to_owned())];
    assert!(in_head[1] < in_head[0]);
    assert_eq!(fetched(&world, &held_as, "u"), in_head);
    assert_eq!(fetched(&world, &held_as, "v"), in_head);
}

/// A chain at the agent's seat a pull is made as, answered with another principal's
/// registration, is a fault of whoever answered.
///
/// Scenario: ana sends `x` to `review/space`, which ana and bo each hold by a binding of their
/// agent's seat, and bo takes it as `agent/bo`; bo pulls at `review/space` made as `agent/bo`, and
/// the chain asked at `agent/bo` is answered with ana's registration (§4.6, §2).
///
/// Expected behavior:
/// - the pull is the fault of a chain whose registration is another principal's.
#[test]
fn a_chain_of_another_principal_answered_to_a_pull_is_a_fault() {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let made = at_review("bo", &seat("agent", "bo"), "u", &["task-1"]);
    let ana = world.state.facts.get(&Id("hold-1".to_owned())).cloned();
    let Some(Fact::Hold(Hold::Live(ana))) = ana else {
        panic!("no registration of ana: {ana:?}");
    };

    let mut known = Answers::default();
    let mut handed = std::collections::BTreeMap::new();
    let mut fault = None;
    for _ in 0..16 {
        match decide::<Fetch>(&made, world.now, &known) {
            Ok(Asked::Questions(questions)) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                    if let Question::Chain(key) = question
                        && key.1 == seat("agent", "bo")
                        && let Some(Some(mut chain)) = known.get::<kind::Chain>(key).cloned()
                    {
                        chain.registration = ana.clone();
                        known.put::<kind::Chain>(key.clone(), Some(chain));
                    }
                }
            }
            Ok(Asked::Output(_) | Asked::NotBuilt(_) | Asked::Missed(_)) => break,
            Err(found) => {
                fault = Some(found);
                break;
            }
        }
    }

    assert_eq!(
        fault,
        Some(Fault("a chain whose registration is another principal's"))
    );
}
