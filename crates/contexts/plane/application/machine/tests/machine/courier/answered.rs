// SPDX-License-Identifier: Apache-2.0
//! What a door's hands answer for (§8.4, rules 2 to 4): a reply counts only for the hand its bell
//! named, so a late reply to a hand that has ended decides nothing, though the task is handed again
//! there; a deadline that ends a task as its hand runs out stays its end; and an act that takes a
//! task ends that task's hand alone, whatever else is outstanding at the door.

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::Open;
use kernel::project::{Seen, Thing};
use kernel::saying::on::Report;
use kernel::seats::door::{Opening, Replying};
use kernel::shape::hand::{Carries, Hands, Outstanding, Reply};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use kernel::shape::task::{Ending, Reason, Task};

use super::blocked::sent;
use super::doors::{at, declared, register, registered};
use munus_machine::Admission;

use crate::space::{World, answered, lines, name, principal, send};

/// The key every task here is sent to, but where a test names others.
fn key() -> Seat {
    at("run/k0")
}

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime registered
/// at `agent/run` with its door open, `at_once` hands at once; the registration.
pub(super) fn door_world(name_of: &str, at_once: u32) -> (World, Id) {
    let mut world = World::new(name_of, lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    let opening = Opening {
        credential: Credential("runtime".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: Some(at_once),
    };
    let heard = answered(
        world
            .machine
            .signal::<Open>(&principal("runtime"), &opening),
    );
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    (world, registration)
}

/// The bells one pass of the courier at `now` rings.
fn rung(world: &World, now: u64) -> Vec<Outstanding> {
    world.at(now);
    world.react().unwrap().bells()
}

/// The door's reply `answer` to `hand`, as the plane takes it.
pub(super) fn reply(world: &World, registration: &Id, hand: &Outstanding, answer: Reply) {
    let replying = Replying {
        door: registration.clone(),
        hand: hand.id.clone(),
        task: hand.task.clone(),
        answer: Some(answer),
    };
    answered(world.machine.reply(&replying)).unwrap();
}

/// The runtime's door, as its registrant reads it.
fn door(world: &World, registration: &Id) -> Hands {
    match world.read("runtime", at("run"), Thing::Door(registration.clone())) {
        Ok(Seen::Door { hands, .. }) => hands,
        other => panic!("the door did not read: {other:?}"),
    }
}

/// The task `id`, as ana, its sender, reads it.
fn task(world: &World, id: &Id) -> Task {
    match world.read("ana", at("ana"), Thing::Task(id.clone())) {
        Ok(Seen::Task { task, .. }) => task,
        other => panic!("the task did not read: {other:?}"),
    }
}

/// How the task `id` ended, where it has.
pub(super) fn ending(world: &World, id: &Id) -> Option<Ending> {
    match task(world, id) {
        Task::Closed(closed) => Some(closed.ending),
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
    }
}

/// A task the runtime released while its door was still answering its first hand, which the
/// courier at 0 then hands again, and the door's late `taken` to that first hand: the task's id,
/// and the first hand and the second.
fn released_mid_call(world: &mut World, registration: &Id) -> (Id, Outstanding, Outstanding) {
    let id = sent(world, key(), "work");
    let first = rung(world, 0).remove(0);
    let release = Stated::Release(Releasing::Task(id.clone()));
    world.act("runtime", Some(key()), release).unwrap();
    let second = rung(world, 0).remove(0);
    reply(world, registration, &first, Reply::Taken);
    (id, first, second)
}

/// The task a send `stated` by ana opened.
pub(super) fn opened(world: &mut World, stated: Stated) -> Id {
    match world.act("ana", Some(at("ana")), stated) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
            Some(Referred::One(task)) => task,
            other => panic!("the send referred to {other:?}"),
        },
        other => panic!("the send did not land: {other:?}"),
    }
}

/// A late `taken` to a hand that has ended decides nothing, though the task is handed again at the
/// door, and the reply to the hand outstanding counts: a `refused` ends the task as declined.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends a task to
/// `agent/run/k0`; the courier passes at 0 and rings it; the runtime releases it while the door is
/// still answering, which takes it and gives it back, ending that hand; the courier passes and
/// rings it again; the door's `taken` to the first hand comes, then its `refused` to the second
/// (§8.4, rules 2 to 4).
///
/// Expected behavior:
/// - the second bell names a hand other than the first, of the same task;
/// - after the late `taken`, the task still waits, and the second hand is outstanding;
/// - the `refused` ends the task as refused, `declined`, and leaves no hand outstanding.
#[test]
fn a_late_taken_to_an_ended_hand_decides_nothing_and_the_hand_outstanding_s_refused_counts() {
    let (mut world, registration) = door_world("released-refused", 1);

    let (id, first, second) = released_mid_call(&mut world, &registration);
    let after_late = (task(&world, &id), door(&world, &registration).outstanding);
    reply(&world, &registration, &second, Reply::Refused);

    assert_ne!(first.id, second.id);
    assert_eq!(
        (first.task.clone(), second.task.clone()),
        (id.clone(), id.clone())
    );
    assert!(
        matches!(after_late.0, Task::Waiting(_)),
        "{:?}",
        after_late.0
    );
    assert_eq!(after_late.1, [second]);
    assert_eq!(ending(&world, &id), Some(Ending::Refused(Reason::Declined)));
    assert_eq!(door(&world, &registration).outstanding, []);
}

/// The same race, the door's reply to the second hand `gone`: it ends the task as `gone`, and the
/// key is retired at that door, so a task sent there after is never rung.
///
/// Scenario: as above, the door's reply to the second hand `gone`; then ana sends another task to
/// `agent/run/k0`, and the courier passes (§8.4, rule 2).
///
/// Expected behavior:
/// - the task ends as refused, `gone`;
/// - the pass after rings nothing, the key retired at the door.
#[test]
fn a_late_taken_to_an_ended_hand_decides_nothing_and_the_hand_outstanding_s_gone_counts() {
    let (mut world, registration) = door_world("released-gone", 1);

    let (id, _, second) = released_mid_call(&mut world, &registration);
    reply(&world, &registration, &second, Reply::Gone);
    sent(&mut world, key(), "after");
    let after = rung(&world, 0);

    assert_eq!(ending(&world, &id), Some(Ending::Refused(Reason::Gone)));
    assert_eq!(after, []);
}

/// A deadline that closes a task in the same pass as its hand's wait runs out stays the task's
/// end: the run-out moves the door, and what waits under it falls due again, but the expired task
/// is not read as waiting, nor handed again.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once, its wait 30 seconds; ana
/// sends `agent/run/k0` a task with a deadline of 30; the courier passes at 0 and rings it, and
/// passes again at 30, when both its deadline and its hand's wait have come (§8.2, steps 4 and 8;
/// §8.4, rules 2 and 4).
///
/// Expected behavior:
/// - at 30 the task ends as expired, and the pass rings nothing;
/// - its hand ran out, so no hand is outstanding at the door.
#[test]
fn a_deadline_at_its_hand_s_run_out_stays_the_task_s_end() {
    let (mut world, registration) = door_world("expired-at-the-run-out", 1);
    let Stated::Send(stated) = send(key(), "short") else {
        panic!("a send");
    };
    let short = Stated::Send(kernel::saying::send::Send {
        deadline: Some(Time(30)),
        ..stated
    });
    let first = opened(&mut world, short);
    let hand = rung(&world, 0).remove(0);

    let at_deadline = rung(&world, 30);

    assert_eq!(hand.task, first);
    assert_eq!(ending(&world, &first), Some(Ending::Expired));
    assert_eq!(at_deadline, []);
    assert_eq!(door(&world, &registration).outstanding, []);
}

/// An act that takes a task ends that task's hand alone, at a door with several outstanding.
///
/// Scenario: the runtime's door open at `agent/run`, three hands at once; ana sends a task to each
/// of `agent/run/k0`, `agent/run/k1` and `agent/run/k2`; the courier passes and rings all three;
/// the runtime reports the second complete, which takes it first (§8.4, rules 3 and 4).
///
/// Expected behavior:
/// - the pass rings the three, one hand each;
/// - after the report, the hands of the first and third are outstanding, as they were, and the
///   second's is not.
#[test]
fn an_act_ends_only_its_own_task_s_hand_at_a_door_with_several_outstanding() {
    let (mut world, registration) = door_world("several-outstanding", 3);
    let tasks: Vec<Id> = ["run/k0", "run/k1", "run/k2"]
        .map(|point| sent(&mut world, at(point), point))
        .into();
    let bells = rung(&world, 0);

    let done = Stated::Report(Report {
        task: tasks[1].clone(),
        completion: true,
    });
    world.act("runtime", Some(at("run/k1")), done).unwrap();
    let outstanding = door(&world, &registration).outstanding;

    assert_eq!(
        bells
            .iter()
            .map(|bell| bell.task.clone())
            .collect::<Vec<_>>(),
        tasks
    );
    assert_eq!(outstanding, [bells[0].clone(), bells[2].clone()]);
}
