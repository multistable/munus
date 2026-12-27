// SPDX-License-Identifier: Apache-2.0
//! What a door moves of the tasks under its registration's region (§8.4, rule 2): its opening
//! wakes each task there waiting to be handed, and its registration's end moves the next hand of
//! each, to when another door at its seat may hand it. Both find them by one read, by overlap of
//! regions, and the read answers waiting tasks alone: none that the seat's runtime has taken, none
//! that the plane set aside, and none at a seat the region does not cover. And an act that takes
//! many tasks out of waiting moves their doors in the order it writes the tasks.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Canceling, Releasing, Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::door::{Opening, due};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Signalled, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Hold, Holder, Places, Region, Seat};
use munus_kernel::shape::task::{Task, Waiting};

use crate::saying::acts::{AGENTS, send};
use crate::saying::world::World;
use crate::saying::world::facts::as_hold;
use crate::send::selection::selected;
use crate::send::wakes::registration;
use crate::talk::{declaration, name, principal, seat};

/// The id of the `n`th task opened.
pub fn numbered(n: u32) -> Id {
    Id(format!("task-{n}"))
}

/// Puts in `world` four tasks that ana sends, `task-1` to `task-4`: the first three to `at`, the
/// fourth to `agent/cy`. `taker`, acting as `at`, takes `task-2`, and `task-3` is put back set
/// aside, as the plane sets a task aside at its line (§4.5).
fn four(world: &mut World, at: &Seat, taker: &str) {
    let addresses = [at.clone(), at.clone(), at.clone(), seat("agent", "cy")];
    for (n, to) in addresses.iter().enumerate() {
        let mut stated = send(to, Vec::new());
        stated.content = Digest(format!("x {n}"));
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    world.must(
        taker,
        Some(at.clone()),
        Stated::Take(Taking::Task(numbered(2))),
    );
    let Some(Fact::Task(Task::Waiting(waiting))) = world.state.facts.get(&numbered(3)).cloned()
    else {
        panic!("task-3 does not wait");
    };
    let aside = Task::Waiting(Waiting {
        aside: Some(world.now),
        ..waiting
    });
    world.state.facts.insert(numbered(3), Fact::Task(aside));
}

/// The position each of the four tasks reads as.
fn positions(world: &World) -> Vec<Position> {
    (1..=4)
        .map(|n| task::position(world.task(&numbered(n)).expect("a task")))
        .collect()
}

/// When each of the four tasks is next to be handed.
fn nexts(world: &World) -> Vec<Option<Time>> {
    (1..=4)
        .map(|n| {
            task::history(world.task(&numbered(n)).expect("a task"))
                .hands
                .next
        })
        .collect()
}

/// `who`'s registration of `at`.
pub fn registered(world: &World, who: &str, at: &Seat) -> Id {
    let holder = Holder::Principal(principal(who));
    (world.state.facts.values())
        .filter_map(as_hold)
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live),
            Hold::Ended(_) => None,
        })
        .find(|live| live.region == Region::Seat(at.clone()) && live.holder == holder)
        .map(|live| live.id.clone())
        .expect("a registration")
}

/// A door opened over a registration wakes each task waiting under its region, and no other: the
/// opening wakes none that its seat's runtime has taken, none that the plane set aside, and none
/// at a seat its region does not cover.
///
/// Scenario: ana sends four tasks: three to `agent/bo`, one to `agent/cy`. bo takes the second,
/// and the third is set aside. At 10, bo opens a door over its registration of `agent/bo` (§8.4,
/// rule 2).
///
/// Expected behavior:
/// - the four read as waiting, taken, set aside and waiting;
/// - the opening wakes `task-1` alone, due at 10.
#[test]
fn a_door_s_opening_wakes_the_tasks_waiting_under_its_region_and_no_other() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    four(&mut world, &seat("agent", "bo"), "bo");
    world.now = Time(10);
    let at = registration(&world, "bo");
    world.doors.push(at.clone());
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: at,
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };

    let heard = world.signal::<Open>(&opening).expect("a door that rings");

    assert_eq!(
        positions(&world),
        [
            Position::Waiting,
            Position::Taken,
            Position::SetAside,
            Position::Waiting
        ]
    );
    match heard.kept {
        Ok(Some(Signalled::Door { wakes, .. })) => {
            assert_eq!(wakes, [(numbered(1), Time(10))]);
        }
        other => panic!("no door kept: {other:?}"),
    }
}

/// A registration's end puts each task waiting under its region in the queue of the door left at
/// its seat, which may hand it at once, and no other: none that the seat's runtime has taken, none
/// that the plane set aside, and none at a seat its region does not cover.
///
/// Scenario: `desk`, a role of two places, and bo and cy each register `desk/front`. ana sends
/// four tasks: three to `desk/front`, one to `agent/cy`. cy takes the second, and the third is set
/// aside. Then doors open on both registrations of `desk/front` and on cy's of `agent/cy`, and at
/// 20 bo releases its registration of `desk/front` (§3.3, rule 4; §8.4, rule 2).
///
/// Expected behavior:
/// - the four read as waiting, taken, set aside and waiting;
/// - before the release no task is due to be handed;
/// - after it cy's door at `desk/front` is due at 20, its queue holding `task-1` alone, and no other
///   door is moved;
/// - no task holds a time of its own: `task-1` falls due by its door, which knows whether its key may
///   be rung.
#[test]
fn a_registration_s_end_moves_the_next_hand_of_the_tasks_waiting_under_its_region_and_no_other() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let desk = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(2),
        }),
        ..declaration()
    };
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("desk"),
            declaration: desk,
        }),
    );
    let front = seat("desk", "front");
    for who in ["bo", "cy"] {
        let take = Take {
            seat: front.clone(),
            incarnation: None,
        };
        world.must(who, None, Stated::Take(Taking::Seat(take)));
    }
    four(&mut world, &front, "cy");
    let gone = registered(&world, "bo", &front);
    let kept = registered(&world, "cy", &front);
    world
        .doors
        .extend([gone.clone(), kept.clone(), registration(&world, "cy")]);

    let before = nexts(&world);
    world.now = Time(20);
    let verdict = world.must(
        "bo",
        Some(front.clone()),
        Stated::Release(Releasing::Hold(Release { hold: gone })),
    );
    let after = nexts(&world);
    let doors: Vec<(Id, Vec<Id>, Option<Time>)> = (verdict.doors.iter())
        .map(|(door, hands)| {
            let queue = hands.queue.iter().map(|queued| queued.task.clone());
            (door.clone(), queue.collect(), due(hands))
        })
        .collect();

    assert_eq!(
        positions(&world),
        [
            Position::Waiting,
            Position::Taken,
            Position::SetAside,
            Position::Waiting
        ]
    );
    assert_eq!(before, [None; 4]);
    assert_eq!(doors, [(kept, vec![numbered(1)], Some(Time(20)))]);
    assert_eq!(after, [None; 4]);
}

/// A cancel of every copy of a message keys the copies' doors again in the order it ends them.
///
/// Scenario: twelve agents, `s01` to `s12`, each with a door on its own seat; ana sends to the
/// selection of the twelve, which opens `task-1` to `task-12` in that order, and cancels the
/// message before the courier passes, so that each task waits in its own door's queue.
///
/// Expected behavior:
/// - the cancel ends the twelve and moves the twelve doors, from `s01`'s to `s12`'s: not in the
///   order of the tasks' ids, by which `task-10` comes before `task-2`;
/// - no door's queue holds a task.
#[test]
fn a_cancel_of_many_copies_moves_their_doors_in_the_order_it_ends_the_tasks() {
    let names: Vec<String> = (1..=12).map(|n| format!("s{n:02}")).collect();
    let agents: Vec<&str> = (names.iter().map(String::as_str)).chain(["ana"]).collect();
    let mut world = World::new(&agents, &[]);
    let seats: Vec<Seat> = names.iter().map(|who| seat("agent", who)).collect();
    world.doors = (names.iter().zip(&seats))
        .map(|(who, at)| registered(&world, who, at))
        .collect();
    let ana = Some(seat("agent", "ana"));
    let sent = selected(&seats, None, 0, None::<Turned>);
    world.must("ana", ana.clone(), sent);
    let queued = |world: &World| -> usize {
        let queues = world.state.hands.values().map(|hands| hands.queue.len());
        queues.sum()
    };
    let before = queued(&world);

    let message = task::message(world.task(&numbered(1)).expect("a copy")).clone();
    let verdict = world.must("ana", ana, Stated::Cancel(Canceling::Message(message)));

    let ended: Vec<Id> = (verdict.facts.iter().filter_map(task::of))
        .map(|found| task::id(found).clone())
        .collect();
    let moved: Vec<Id> = verdict.doors.iter().map(|(door, _)| door.clone()).collect();
    assert_eq!(ended, (1..=12).map(numbered).collect::<Vec<Id>>());
    assert_eq!(moved, world.doors);
    assert_eq!((before, queued(&world)), (12, 0));
}
