// SPDX-License-Identifier: Apache-2.0
//! A question whose time to reply runs out, through the machine and its store (§5; §8.2, step 3):
//! the server's own pass records it unanswered at its time, tells the custodian and runs the
//! task's clock again, for as many questions as go so on one task, each under an id the store
//! keeps once.

use kernel::acts::Stated;
use kernel::project::{Seen, Thing};
use kernel::saying::send::{Send, Topic};
use kernel::saying::task;
use kernel::shape::act::Act;
use kernel::shape::ledger::{Digest, Id, Outcome, Time};
use kernel::shape::machine::Reaction;
use kernel::shape::turn::Item;
use munus_machine::{Admission, Pass};

use crate::space::{World, agent, answered, declare, lines, register, send, take};

/// A world in which ana sent bo `task-1` at 0 with a deadline of 100, and bo took it.
fn taken(name: &str) -> World {
    let mut world = World::new(name, lines());
    world.act("owner", None, declare()).unwrap();
    for who in ["ana", "bo"] {
        world.act(who, None, register(who)).unwrap();
    }
    let Stated::Send(stated) = send(agent("bo"), "x") else {
        panic!("a send");
    };
    let sent = Send {
        deadline: Some(Time(100)),
        ..stated
    };
    world
        .act("ana", Some(agent("ana")), Stated::Send(sent))
        .unwrap();
    world.act("bo", Some(agent("bo")), take("task-1")).unwrap();
    world
}

/// bo asks ana about `task-1` at `at`, to be replied to by `reply_by`.
fn ask(world: &mut World, at: u64, reply_by: u64) {
    world.at(at);
    let Stated::Send(stated) = send(agent("ana"), "which?") else {
        panic!("a send");
    };
    let question = Send {
        content: Digest(format!("asked at {at}")),
        about: Some(Topic::Fact(Id("task-1".to_owned()))),
        reply_by: Some(Time(reply_by)),
        ..stated
    };
    let asked = world.act("bo", Some(agent("bo")), Stated::Send(question));
    assert!(matches!(asked, Ok(Admission::Landed { .. })), "{asked:?}");
}

/// Where `task-1` stands as ana reads it: its position and its deadline.
fn stands(world: &World) -> (task::Position, Option<Time>) {
    let read = world.read("ana", agent("ana"), Thing::Task(Id("task-1".to_owned())));
    match read {
        Ok(Seen::Task { task, position, .. }) => (position, task::deadline(task::envelope(&task))),
        other => panic!("ana reads {other:?}"),
    }
}

/// The words served to `who`'s seat, in order.
fn told(world: &World, who: &str) -> Vec<Item> {
    match world.read(who, agent(who), Thing::Head(agent(who))) {
        Ok(Seen::Head(served)) => served.iter().map(|served| served.word).collect(),
        other => panic!("{who} reads {other:?}"),
    }
}

/// The courier's pass records each question of a task unanswered once its time to reply has come,
/// and no later pass stops on the one before.
///
/// Scenario: ana sends bo a task at 0 with a deadline of 100, and bo takes it. bo asks at 10, to be
/// replied to by 20; the courier passes at 19, at 20 and at 21. bo asks again at 30, by 45, and
/// the courier passes at 50 (§5; §8.2, step 3). The store is the embedded one, which keeps one entry
/// of the plane's under an id.
///
/// Expected behavior:
/// - the pass at 19 records nothing, and the task reads `input-required` after it;
/// - the pass at 20 records one entry, `unanswered`, due at 20; the task reads `working` with a
///   deadline of 110; the pass at 21 records nothing;
/// - the pass at 50 records the second, due at 45, under another id, and the deadline is 125;
/// - bo's seat is told twice, and ana's of no question unanswered.
#[test]
fn each_question_of_a_task_goes_unanswered_at_the_pass_once_its_time_to_reply_has_come() {
    let mut world = taken("courier-unanswered");
    let mut kept = Vec::new();
    let mut stood = Vec::new();

    ask(&mut world, 10, 20);
    for (at, asks) in [(19, None), (20, None), (21, Some((30, 45))), (50, None)] {
        world.at(at);
        match answered(world.machine.react()).unwrap() {
            Pass::Landed { reacted, .. } => {
                for entry in reacted.due {
                    let Outcome::Applied { due } = entry.outcome else {
                        panic!("a reaction not applied");
                    };
                    kept.push((entry.act, due.0, entry.time.0, entry.id));
                }
            }
            Pass::Quiet => {}
            Pass::Held(held) => panic!("the pass at {at} held {held:?}"),
        }
        stood.push(stands(&world));
        if let Some((again, reply_by)) = asks {
            ask(&mut world, again, reply_by);
        }
    }

    let unanswered = Act::Reaction(Reaction::Unanswered);
    let [(first, 20, 20, one), (second, 45, 50, two)] = kept.as_slice() else {
        panic!("the passes recorded {kept:?}");
    };
    assert_eq!((*first, *second), (unanswered, unanswered));
    assert_ne!(one, two);
    let reads = |position, deadline| (position, Some(Time(deadline)));
    assert_eq!(
        stood,
        [
            reads(task::Position::InputRequired, 100),
            reads(task::Position::Working, 110),
            reads(task::Position::Working, 110),
            reads(task::Position::Working, 125),
        ]
    );
    assert_eq!(
        told(&world, "bo"),
        [Item::Task, Item::Unanswered, Item::Unanswered]
    );
    assert_eq!(told(&world, "ana"), [Item::Joined, Item::Joined]);
}
