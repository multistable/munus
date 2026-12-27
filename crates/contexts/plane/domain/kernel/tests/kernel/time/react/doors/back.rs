// SPDX-License-Identifier: Apache-2.0
//! What an act that puts a task back to wait at its seat moves of the door there (§3.3, rule 5;
//! §8.2, step 10; §8.4, rule 2): the task joins the queue of the one door that serves the seat once
//! the act has landed, whether or not a door had handed it before, and is due no time of its own.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Assigned, Releasing, Stated, Taking};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::seats::{Match, Places, Seat};

use super::reopened::{desk, opened, out, sends};
use super::waiting::{numbered, registered};
use crate::saying::acts::{AGENTS, one, send, sent};
use crate::saying::world::World;
use crate::talk::{declaration, live_hold, name, seat};

/// `bo`'s own seat.
fn bo() -> Seat {
    seat("agent", "bo")
}

/// A space in which bo has taken `task-1`, which ana sent him, before a door opened on his
/// registration, and that registration; it is 10.
fn held() -> (World, Id) {
    let mut world = sent(&bo());
    world.must("bo", Some(bo()), Stated::Take(Taking::Task(one())));
    let registration = registered(&world, "bo", &bo());
    world.doors.push(registration.clone());
    world.now = Time(10);
    (world, registration)
}

/// bo gives `task` back.
fn given_back(world: &mut World, task: &Id) {
    let release = Stated::Release(Releasing::Task(task.clone()));
    world.must("bo", Some(bo()), release);
}

/// `who`'s send to `to` about `task-1`, with `by` its time to reply by.
fn about(world: &mut World, who: &str, to: &str, by: Option<Time>) {
    let stated = Send {
        content: Digest(format!("{who} on it")),
        about: Some(Topic::Task(one())),
        reply_by: by,
        ..send(&seat("agent", to), Vec::new())
    };
    world.must(who, Some(seat("agent", who)), Stated::Send(stated));
}

/// The tasks in the queue of `registration`'s door, each with since when.
fn queue(world: &World, registration: &Id) -> Vec<(Id, Time)> {
    (world.state.hands.get(registration).into_iter())
        .flat_map(|hands| &hands.queue)
        .map(|queued| (queued.task.clone(), queued.since))
        .collect()
}

/// When `task` is next to be handed by a time of its own.
fn next(world: &World, task: &Id) -> Option<Time> {
    task::history(world.task(task).expect("a task")).hands.next
}

/// A task no door had handed joins the queue of its seat's door as it is given back.
///
/// Scenario: bo took ana's task before his door opened, and gives it back at 10.
///
/// Expected behavior:
/// - the door's queue is empty while bo holds the task, and holds it since 10 after;
/// - the task is due no time of its own.
#[test]
fn a_task_given_back_joins_its_door_s_queue_though_no_door_had_handed_it() {
    let (mut world, door) = held();
    let before = queue(&world, &door);
    given_back(&mut world, &one());

    assert_eq!(before, []);
    assert_eq!(queue(&world, &door), [(one(), Time(10))]);
    assert_eq!(next(&world, &one()), None);
}

/// A task given back with a question open joins no queue until its sender replies.
///
/// Scenario: bo took ana's task before his door opened, asks her a question about it, to be replied
/// to by 500, and gives it back at 10; ana replies at 20.
///
/// Expected behavior:
/// - the door's queue is empty while the question is open, and holds the task since 20 after.
#[test]
fn a_task_given_back_with_a_question_open_joins_its_door_s_queue_at_the_reply() {
    let (mut world, door) = held();
    about(&mut world, "bo", "ana", Some(Time(500)));
    given_back(&mut world, &one());
    let open = (queue(&world, &door), next(&world, &one()));
    world.now = Time(20);
    about(&mut world, "ana", "bo", None);

    assert_eq!(open, (vec![], None));
    assert_eq!(queue(&world, &door), [(one(), Time(20))]);
}

/// A task set aside joins no queue until it is sent again.
///
/// Scenario: bo took ana's task before his door opened, gives it back at 10, and takes it and gives
/// it back eleven times more, which sets it aside; the space's owner sends it again at 20.
///
/// Expected behavior:
/// - the door's queue is empty while the task is set aside, and holds it since 20 after.
#[test]
fn a_task_set_aside_joins_its_door_s_queue_once_it_is_sent_again() {
    let (mut world, door) = held();
    for _ in 0..11 {
        given_back(&mut world, &one());
        world.must("bo", Some(bo()), Stated::Take(Taking::Task(one())));
    }
    given_back(&mut world, &one());
    let aside = queue(&world, &door);
    world.now = Time(20);
    world.must("owner", None, Stated::Assign(Assigned::Task(one())));

    assert_eq!(aside, []);
    assert_eq!(queue(&world, &door), [(one(), Time(20))]);
}

/// A task given back by the end of the registration that alone served its seat joins no queue and is
/// due at no time, whether or not the door had handed it.
///
/// Scenario: bo took ana's task before his door opened, or once it was rung there, and ends his
/// registration at 10.
///
/// Expected behavior:
/// - in both, the door's queue is empty and the task is due no time of its own.
#[test]
fn a_task_given_back_by_the_end_of_its_seat_s_registration_is_due_at_no_time() {
    let ends = |(mut world, door): (World, Id)| {
        let release = Release { hold: door.clone() };
        world.now = Time(10);
        world.must("bo", Some(bo()), Stated::Release(Releasing::Hold(release)));
        (queue(&world, &door), next(&world, &one()))
    };
    let mut rung = World::new(&AGENTS, &AGENTS[..2]);
    let door = registered(&rung, "bo", &bo());
    rung.doors.push(door.clone());
    let ana = Some(seat("agent", "ana"));
    rung.must("ana", ana, Stated::Send(send(&bo(), Vec::new())));
    let pass = rung.react().expect("a pass that rings");
    assert_eq!(pass.due.len(), 1);
    rung.must("bo", Some(bo()), Stated::Take(Taking::Task(one())));

    assert_eq!(
        [held(), (rung, door)].map(ends),
        [(vec![], None), (vec![], None)]
    );
}

/// An act that gives back tasks at many doors is decided in as many rounds as one that gives them
/// back at two.
///
/// Scenario: `desk`, a role of two places whose seats match by prefix; bo registers `desk/run` and
/// takes ana's task at each of 2 keys under it, or of 20; cy then registers each key and opens a
/// door there; bo ends his registration.
///
/// Expected behavior:
/// - the end takes the same rounds over 2 doors and over 20;
/// - each task then waits in its own door's queue.
#[test]
fn tasks_given_back_at_many_doors_take_no_more_rounds_than_at_two() {
    let over = |doors: u32| {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let desk = Declaration {
            places: Some(Places {
                lower: 1,
                upper: Some(2),
            }),
            matching: Some(Match::Prefix),
            ..declaration()
        };
        let rule = Rule::Role {
            name: name("desk"),
            declaration: desk,
        };
        world.must("owner", None, Stated::Rule(rule));
        let registers = |world: &mut World, who: &str, at: &Seat| {
            let take = Stated::Take(Taking::Seat(Take {
                seat: at.clone(),
                incarnation: None,
            }));
            let landed = world.must(who, None, take);
            (landed.facts.iter().find_map(live_hold)).expect("a registration")
        };
        let run = seat("desk", "run");
        let hold = registers(&mut world, "bo", &run);
        let keys: Vec<Seat> = (1..=doors)
            .map(|n| seat("desk", &format!("run/{n}")))
            .collect();
        for (n, key) in (1..).zip(&keys) {
            let ana = Some(seat("agent", "ana"));
            world.must("ana", ana, Stated::Send(send(key, Vec::new())));
            world.must(
                "bo",
                Some(key.clone()),
                Stated::Take(Taking::Task(numbered(n))),
            );
        }
        for key in &keys {
            let door = registers(&mut world, "cy", key);
            world.doors.push(door);
        }
        let end = Stated::Release(Releasing::Hold(Release { hold }));
        let rounds = world.rounds("bo", Some(run.clone()), end.clone()).len();
        world.must("bo", Some(run), end);
        let queues: Vec<Vec<Id>> = (world.doors.iter())
            .map(|door| {
                queue(&world, door)
                    .into_iter()
                    .map(|(task, _)| task)
                    .collect()
            })
            .collect();
        let each: Vec<Vec<Id>> = (1..=doors).map(|n| vec![numbered(n)]).collect();
        assert_eq!(queues, each);
        rounds
    };

    assert_eq!(over(2), over(20));
}

/// A task given back keeps its turn at its door, the turn of the send that made it, whatever id the
/// act that gives it back was made under: an id is its author's own (§9, clause 3), so it may be the
/// id of that send.
///
/// Scenario: bo's door over `desk/run` has one hand at once. ana sends a task to `desk/run/1`, then
/// one to `desk/run/2`; bo takes the first before the courier passes, and gives it back, under the
/// id that ana sent it under, or under one that no other act has.
///
/// Expected behavior:
/// - in both, the pass that follows rings the first task, the older.
#[test]
fn a_task_given_back_under_the_id_it_was_sent_under_keeps_its_turn() {
    let rung = [true, false].map(|same| {
        let (mut world, door) = desk();
        opened(&mut world, &door, 1);
        let before = world.acts;
        sends(&mut world, 1);
        sends(&mut world, 2);
        let key = Some(seat("desk", "run/1"));
        world.must("bo", key.clone(), Stated::Take(Taking::Task(one())));
        if same {
            world.acts = before;
        }
        let back = world.must("bo", key, Stated::Release(Releasing::Task(one())));
        let sent = task::envelope(world.task(&one()).expect("a task"))
            .source
            .act
            .clone();
        let own = back.act.expect("an act admitted").id;
        assert_eq!(own == sent, same);

        world.react().expect("a pass that rings");
        out(&world, &door)
    });

    assert_eq!(rung, [vec![one()], vec![one()]]);
}
