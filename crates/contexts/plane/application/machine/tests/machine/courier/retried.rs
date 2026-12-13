// SPDX-License-Identifier: Apache-2.0
//! A key whose first task leaves while the key waits for its next attempt (§8.4, rules 4 and 9):
//! the next task there becomes first, and is handed at the key's next attempt, then each behind
//! it in the order of the key's head, whether the first ended by its sender's cancel or by its
//! deadline, or was set aside at the line of releases.

use kernel::acts::{Canceling, Releasing, Stated};
use kernel::doors::open::Open;
use kernel::project::{Seen, Thing};
use kernel::saying::send::Send;
use kernel::saying::task::Position;
use kernel::seats::door::{Opening, Replying};
use kernel::shape::hand::{Carries, Reply};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;

use super::blocked::sent;
use super::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines, name, principal, send};

/// The key every task is sent to.
fn key() -> Seat {
    at("run/k0")
}

/// How the first task at the key leaves while the key waits for its next attempt.
#[derive(Clone, Copy, Debug)]
enum Leaves {
    /// Its sender cancels it, at 10.
    Canceled,
    /// Its deadline, 10, passes.
    Expired,
    /// The runtime gives it back twelve times, at 10, each release landing its own take, and the
    /// twelfth meets the line of releases, which sets it aside.
    SetAside,
}

/// What became of four tasks ana sends `agent/run/k0` at 0, at a door with one hand at once and a
/// wait of 2 seconds, when the first's hand runs out unanswered and the first then leaves as
/// `leaves` says: the four, and the tasks each pass from 3 to 61 rang, then, at 62, the key's next
/// attempt, the tasks rung there, the door saying `taken` to each.
fn journey(leaves: Leaves) -> (Vec<Id>, Vec<Id>, Vec<Id>) {
    let mut world = World::new(&format!("retried-{leaves:?}"), lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    let opening = Opening {
        credential: Credential("runtime".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(2)),
        at_once: Some(1),
    };
    let heard = answered(
        world
            .machine
            .signal::<Open>(&principal("runtime"), &opening),
    );
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    world.at(0);
    let Stated::Send(stated) = send(key(), "first") else {
        panic!("a send");
    };
    let deadline = match leaves {
        Leaves::Canceled | Leaves::SetAside => None,
        Leaves::Expired => Some(Time(10)),
    };
    let first = Stated::Send(Send { deadline, ..stated });
    let mut tasks = vec![opened_by_ana(&mut world, first)];
    tasks.extend((1..4).map(|n| sent(&mut world, key(), &format!("behind {n}"))));
    let rung = |world: &World, now: u64| -> Vec<Id> {
        world.at(now);
        (world.react().unwrap().bells().into_iter())
            .map(|bell| bell.task)
            .collect()
    };
    assert_eq!(rung(&world, 0), tasks[..1]);
    assert_eq!(rung(&world, 2), []);
    world.at(10);
    match leaves {
        Leaves::Canceled => {
            let cancel = Stated::Cancel(Canceling::Task(tasks[0].clone()));
            world.act("ana", Some(at("ana")), cancel).unwrap();
        }
        Leaves::SetAside => {
            for _ in 0..12 {
                let release = Stated::Release(Releasing::Task(tasks[0].clone()));
                world.act("runtime", Some(key()), release).unwrap();
            }
            assert!(matches!(position(&world, &tasks[0]), Position::SetAside));
        }
        Leaves::Expired => {}
    }
    let between: Vec<Id> = [10, 30, 61]
        .into_iter()
        .flat_map(|now| rung(&world, now))
        .collect();
    let mut at_retry = Vec::new();
    let mut bells = {
        world.at(62);
        world.react().unwrap().bells()
    };
    while let Some(bell) = bells.pop() {
        let replying = Replying {
            door: registration.clone(),
            hand: bell.id.clone(),
            task: bell.task.clone(),
            answer: Some(Reply::Taken),
        };
        answered(world.machine.reply(&replying)).unwrap();
        at_retry.push(bell.task);
        bells = world.react().unwrap().bells();
    }
    (tasks, between, at_retry)
}

/// Where the task `id` stands, as ana, its sender, reads it.
fn position(world: &World, id: &Id) -> Position {
    match world.read("ana", at("ana"), Thing::Task(id.clone())) {
        Ok(Seen::Task { position, .. }) => position,
        other => panic!("the task did not read: {other:?}"),
    }
}

/// The task a send `stated` by ana opened.
fn opened_by_ana(world: &mut World, stated: Stated) -> Id {
    match world.act("ana", Some(at("ana")), stated) {
        Ok(munus_machine::Admission::Landed { verdict, .. }) => {
            match verdict.receipt.map(|got| got.refers) {
                Some(kernel::shape::machine::Referred::One(task)) => task,
                other => panic!("the send referred to {other:?}"),
            }
        }
        other => panic!("the send did not land: {other:?}"),
    }
}

/// The first task at a key, its hand run out and the key waiting for its next attempt, canceled
/// by its sender: the three behind it are rung at the key's next attempt, in the order sent.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once, its wait 2 seconds; ana
/// sends four tasks to `agent/run/k0` at 0; the courier rings the first at 0, and at 2 its hand
/// runs out unanswered, so the key's next attempt is a minute after, at 62; at 10 ana cancels the
/// first; the courier passes at 10, 30 and 61, and at 62, the door saying `taken` to each bell
/// (§8.4, rules 4 and 9).
///
/// Expected behavior:
/// - nothing is rung between the run-out and the next attempt;
/// - at 62 the second, third and fourth are rung, in that order.
#[test]
fn the_three_behind_a_canceled_first_are_rung_at_the_key_s_next_attempt() {
    let (tasks, between, at_retry) = journey(Leaves::Canceled);

    assert_eq!(between, []);
    assert_eq!(at_retry, tasks[1..]);
}

/// The same, the first task's deadline passing at 10 in place of the cancel.
///
/// Scenario: as above, the first task sent with a deadline of 10, and no cancel (§8.2, step 4;
/// §8.4, rules 4 and 9).
///
/// Expected behavior:
/// - nothing is rung between the run-out and the next attempt;
/// - at 62 the second, third and fourth are rung, in that order.
#[test]
fn the_three_behind_an_expired_first_are_rung_at_the_key_s_next_attempt() {
    let (tasks, between, at_retry) = journey(Leaves::Expired);

    assert_eq!(between, []);
    assert_eq!(at_retry, tasks[1..]);
}

/// The same, the runtime giving the first task back twelve times at 10, each release landing its
/// own take, so that the twelfth meets the line of releases and sets it aside.
///
/// Scenario: as the first, the runtime's twelve releases of the first task at 10 in place of the
/// cancel (§4.5; §8.4, rules 3, 4 and 9).
///
/// Expected behavior:
/// - the first task is set aside;
/// - nothing is rung between the run-out and the next attempt;
/// - at 62 the second, third and fourth are rung, in that order.
#[test]
fn the_three_behind_a_first_set_aside_are_rung_at_the_key_s_next_attempt() {
    let (tasks, between, at_retry) = journey(Leaves::SetAside);

    assert_eq!(between, []);
    assert_eq!(at_retry, tasks[1..]);
}
