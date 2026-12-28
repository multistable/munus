// SPDX-License-Identifier: Apache-2.0
//! The order a door serves its keys in (§8.2, step 10; §8.4, rules 2 to 4): the door keeps the keys
//! its capacity holds back in its own queue, and a freed hand serves the next ready key there,
//! oldest first, by the place of the entry that made its first task, whatever left the queue or
//! joined it again meanwhile.

use kernel::acts::{Canceling, Releasing, Stated};
use kernel::project::{Seen, Thing};
use kernel::saying::send::Send;
use kernel::saying::task::Position;
use kernel::seats::door::RETRY;
use kernel::shape::hand::{Outstanding, Reply};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::task::{Ending, Reason};

use super::answered::{door_world, ending, opened, reply};
use super::doors::at;
use crate::space::{World, send};

/// The one bell a pass of the courier at `now` rings, where it rings one.
fn next(world: &World, now: u64) -> Option<Outstanding> {
    world.at(now);
    let mut bells = world.react().unwrap().bells();
    assert!(bells.len() <= 1, "{bells:?}");
    bells.pop()
}

/// The task ana's send of `content` to `point` under `agent/run` opened, with `deadline` where it
/// names one.
fn sent(world: &mut World, point: &str, content: &str, deadline: Option<Time>) -> Id {
    let Stated::Send(stated) = send(at(point), content) else {
        panic!("a send");
    };
    opened(world, Stated::Send(Send { deadline, ..stated }))
}

/// A door of one hand at once serves each ready key once, oldest first, through a refusal, a
/// `gone`, a cancel, a release and a deadline, each of which moves the queue under it.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of `run/k0` to `run/k7`, the one at `run/k5` with a deadline of 5, then a second to `run/k2`
/// and a second to `run/k1`. Pass after pass at 0: the door says `refused` to the first bell and
/// `gone` to the second; ana cancels the task at `run/k3` while the third is outstanding, then the
/// door says `taken` to it; the runtime releases that task while the fourth is outstanding, then
/// the door says `taken` to the fourth and to the task released, handed again; the courier passes
/// at 5; then the door says `taken` to every bell until a pass rings nothing (§8.2, steps 4 and
/// 10; §8.4, rules 2 to 4).
///
/// Expected behavior:
/// - the bells ring the tasks at `run/k0`, `run/k1`, `run/k2` and `run/k4`, then the one at
///   `run/k2` again, released, ahead of every key younger than it, then those at `run/k6` and
///   `run/k7`, then the second at `run/k2`, and the second at `run/k1`, though the door said `gone`
///   for the first there, one at a time;
/// - none rings the task canceled, or the one past its deadline, which ends as expired;
/// - the task refused ends as declined, and the one the door said `gone` to as gone.
#[test]
fn a_door_serves_each_ready_key_once_oldest_first_whatever_moves_its_queue() {
    let (mut world, registration) = door_world("served", 1);
    let mut tasks: Vec<Id> = (0..8)
        .map(|n| {
            let deadline = (n == 5).then_some(Time(5));
            sent(
                &mut world,
                &format!("run/k{n}"),
                &format!("work {n}"),
                deadline,
            )
        })
        .collect();
    tasks.push(sent(&mut world, "run/k2", "more", None));
    tasks.push(sent(&mut world, "run/k1", "more", None));
    let mut rung = Vec::new();

    let first = next(&world, 0).expect("a first bell");
    reply(&world, &registration, &first, Reply::Refused);
    rung.push(first.task);
    let second = next(&world, 0).expect("a second bell");
    reply(&world, &registration, &second, Reply::Gone);
    rung.push(second.task);
    let third = next(&world, 0).expect("a third bell");
    let cancel = Stated::Cancel(Canceling::Task(tasks[3].clone()));
    world.act("ana", Some(at("ana")), cancel).unwrap();
    reply(&world, &registration, &third, Reply::Taken);
    rung.push(third.task.clone());
    let fourth = next(&world, 0).expect("a fourth bell");
    let release = Stated::Release(Releasing::Task(third.task.clone()));
    world.act("runtime", Some(at("run/k2")), release).unwrap();
    reply(&world, &registration, &fourth, Reply::Taken);
    rung.push(fourth.task);
    let again = next(&world, 0).expect("the task released, again");
    reply(&world, &registration, &again, Reply::Taken);
    rung.push(again.task);
    while let Some(bell) = next(&world, 5) {
        reply(&world, &registration, &bell, Reply::Taken);
        rung.push(bell.task);
    }

    assert_eq!(rung, [0, 1, 2, 4, 2, 6, 7, 8, 9].map(|n| tasks[n].clone()));
    assert_eq!(
        ending(&world, &tasks[0]),
        Some(Ending::Refused(Reason::Declined))
    );
    assert_eq!(
        ending(&world, &tasks[1]),
        Some(Ending::Refused(Reason::Gone))
    );
    assert_eq!(ending(&world, &tasks[5]), Some(Ending::Expired));
    assert_eq!(ending(&world, &tasks[9]), None);
}

/// A key whose hand ran out rejoins the door's queue at its next attempt in its first task's place,
/// ahead of every key younger than it, though they joined the queue first.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of `run/k0` to `run/k3`; the courier passes at 0 and rings the first, to which the door says
/// nothing; it passes as that hand's wait runs out, and rings the second, to which the door says
/// `taken`; it passes then and rings the third; at the first key's next attempt the door says
/// `taken` to the third, the courier passes, and the door says `taken` to every bell until a pass
/// rings nothing (§8.2, step 10; §8.4, rules 4 and 9).
///
/// Expected behavior:
/// - the bells ring the tasks at `run/k0`, `run/k1` and `run/k2`, then the one at `run/k0`
///   again, ahead of the one at `run/k3`, then that one.
#[test]
fn a_key_whose_hand_ran_out_rejoins_the_queue_in_its_place() {
    let (mut world, registration) = door_world("served-again", 1);
    let tasks: Vec<Id> = (0..4)
        .map(|n| sent(&mut world, &format!("run/k{n}"), &format!("work {n}"), None))
        .collect();
    let mut rung = Vec::new();

    let first = next(&world, 0).expect("a first bell");
    rung.push(first.task.clone());
    let ran_out = first.counts_until.0;
    let second = next(&world, ran_out).expect("a second bell");
    reply(&world, &registration, &second, Reply::Taken);
    rung.push(second.task);
    let third = next(&world, ran_out).expect("a third bell");
    rung.push(third.task.clone());
    let again = ran_out + RETRY.0;
    world.at(again);
    reply(&world, &registration, &third, Reply::Taken);
    while let Some(bell) = next(&world, again) {
        reply(&world, &registration, &bell, Reply::Taken);
        rung.push(bell.task);
    }

    assert_eq!(rung, [0, 1, 2, 0, 3].map(|n| tasks[n].clone()));
}

/// A task set aside at the line of releases while its door's queue holds it leaves the queue, and
/// is never served as ready: the next task at its key is served in its place.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of `run/k0` to `run/k3`, then a second to `run/k1`; the courier rings the first, so that the
/// door is busy and the task at `run/k1` waits first there, queued; the runtime gives that task
/// back twelve times, the twelfth meeting the line of releases, which sets it aside; then the door
/// says `taken` to each bell, and the courier passes, at 0, until a pass rings nothing (§4.5;
/// §8.4, rule 4).
///
/// Expected behavior:
/// - the task given back is set aside, and never rung;
/// - the bells ring the tasks at `run/k0`, `run/k2` and `run/k3`, then the second at `run/k1`.
#[test]
fn a_task_set_aside_is_never_served_as_ready() {
    let (mut world, registration) = door_world("served-aside", 1);
    let mut tasks: Vec<Id> = (0..4)
        .map(|n| sent(&mut world, &format!("run/k{n}"), &format!("work {n}"), None))
        .collect();
    tasks.push(sent(&mut world, "run/k1", "more", None));
    let mut rung = Vec::new();

    let first = next(&world, 0).expect("a first bell");
    for _ in 0..12 {
        let release = Stated::Release(Releasing::Task(tasks[1].clone()));
        world.act("runtime", Some(at("run/k1")), release).unwrap();
    }
    let aside = position(&world, &tasks[1]);
    reply(&world, &registration, &first, Reply::Taken);
    rung.push(first.task);
    while let Some(bell) = next(&world, 0) {
        reply(&world, &registration, &bell, Reply::Taken);
        rung.push(bell.task);
    }

    assert_eq!(aside, Position::SetAside);
    assert_eq!(rung, [0, 2, 3, 4].map(|n| tasks[n].clone()));
}

/// Where the task `id` stands, as ana, its sender, reads it.
fn position(world: &World, id: &Id) -> Position {
    match world.read("ana", at("ana"), Thing::Task(id.clone())) {
        Ok(Seen::Task { position, .. }) => position,
        other => panic!("the task did not read: {other:?}"),
    }
}
