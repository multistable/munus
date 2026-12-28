// SPDX-License-Identifier: Apache-2.0
//! A door's reply to a hand whose task no longer waits for that door (§8.4, rule 2; §1.1): it ends
//! the hand, moves no task, and is recorded as the plane's `hand` that states it, and a `taken` is
//! then also a take refused.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::doors::reply::Receive;
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::door::Replying;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::Replied;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::hand::{Hands, Outstanding, Reply};
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::seats::{Breaks, Lease, Seat};
use munus_kernel::shape::task::{Task, Waiting};

use super::late::{bo, opened};
use super::waiting::numbered;
use crate::saying::acts::{AGENTS, bare, refusal, send};
use crate::saying::world::World;
use crate::talk::{declaration, name, seat};

/// Each reply a door may make, with the code its take is refused with where the task has ended.
const REPLIES: [(Reply, &str, Option<&str>); 3] = [
    (Reply::Taken, "taken", Some("closed")),
    (Reply::Refused, "refused", None),
    (Reply::Gone, "gone", None),
];

/// ana's own seat.
fn ana() -> Seat {
    seat("agent", "ana")
}

/// Sends bo `content` from ana, due at `deadline`.
fn sent(world: &mut World, content: &str, deadline: Option<u64>) {
    let stated = Send {
        content: Digest(content.to_owned()),
        deadline: deadline.map(Time),
        ..send(&bo(), Vec::new())
    };
    world.must("ana", Some(ana()), Stated::Send(stated));
}

/// Makes a pass of the courier at `now`.
fn passed(world: &mut World, now: u64) {
    world.now = Time(now);
    world.react().expect("a pass");
}

/// The hands at the door of `registration`.
fn hands<'w>(world: &'w World, registration: &Id) -> &'w Hands {
    &world.state.hands[registration]
}

/// The door's reply `answer` to its one hand out.
fn replying(world: &World, registration: &Id, answer: Reply) -> Replying {
    let hand = hands(world, registration).outstanding[0].clone();
    Replying {
        door: registration.clone(),
        hand: hand.id,
        task: hand.task,
        answer: Some(answer),
    }
}

/// What the door's reply `answer` to its one hand out decides, folded.
fn replied(world: &mut World, registration: &Id, answer: Reply) -> Replied {
    let replying = replying(world, registration, answer);
    world.replied::<Receive>(&replying)
}

/// What each entry of `replied` states first, on which fact, each the plane's own.
fn said(replied: &Replied) -> Vec<(Said, Id)> {
    (replied.entries.iter())
        .map(|entry| {
            assert!(matches!(entry.author, Author::Plane(_)), "{entry:?}");
            (
                entry.declared.said[0].clone(),
                entry.effects[0].fact.clone(),
            )
        })
        .collect()
}

/// The position of the task `n`.
fn position(world: &World, n: u32) -> Position {
    task::position(world.task(&numbered(n)).expect("a task"))
}

/// The tasks of the hands out at the door of `registration`.
fn out(world: &World, registration: &Id) -> Vec<Id> {
    (hands(world, registration).outstanding.iter())
        .map(|hand: &Outstanding| hand.task.clone())
        .collect()
}

/// A reply to the hand of a task its sender canceled ends the hand and moves no task, and the next
/// task at the key is handed at once, but after `gone`, which retires the key.
///
/// Scenario: bo's door, whose wait is 300 seconds, is rung at 0 the first of ana's two tasks, which
/// ana cancels; at 40 the door replies `taken`, `refused` or `gone`, and the courier passes.
///
/// Expected behavior:
/// - the reply records the plane's `hand` alone, which states the reply, on the first task; `taken`
///   is refused `closed`, and the others are not refused;
/// - the hand is ended with the reply, and the first task is as it was;
/// - the pass rings the second task, but after `gone`.
#[test]
fn a_reply_to_the_hand_of_a_canceled_task_ends_the_hand_and_moves_no_task() {
    for (answer, word, refused) in REPLIES {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let door = opened(&mut world, 300);
        sent(&mut world, "first", None);
        sent(&mut world, "second", None);
        passed(&mut world, 0);
        let cancel = Stated::Cancel(Canceling::Task(numbered(1)));
        world.must("ana", Some(ana()), cancel);
        let before = world.task(&numbered(1)).cloned();
        world.now = Time(40);

        let came = replied(&mut world, &door, answer);
        let after = world.task(&numbered(1)).cloned();
        passed(&mut world, 40);

        assert_eq!(said(&came), [(bare(word), numbered(1))]);
        assert_eq!(came.entries[0].act, Act::Reaction(Reaction::Hand));
        assert_eq!(came.refused, refused.map(refusal), "{word}");
        assert_eq!(came.ended.map(|hand| hand.reply), Some(Some(answer)));
        assert_eq!(after, before);
        let rung = if answer == Reply::Gone {
            vec![]
        } else {
            vec![numbered(2)]
        };
        assert_eq!(out(&world, &door), rung, "{word}");
    }
}

/// A task whose deadline has come waits for no door, though no pass has recorded its end, and the
/// reply does not record it.
///
/// Scenario: bo's door is rung at 0 ana's task due at 10; at 12 the door replies `taken`, `refused`
/// or `gone`, and the courier then passes (§8.1, step 4).
///
/// Expected behavior:
/// - the reply records the plane's `hand` alone; `taken` is refused `closed`;
/// - the pass ends the task as expired, and the door has no hand out.
#[test]
fn a_reply_to_the_hand_of_a_task_past_its_deadline_leaves_its_end_to_the_pass() {
    for (answer, word, refused) in REPLIES {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let door = opened(&mut world, 300);
        sent(&mut world, "short", Some(10));
        passed(&mut world, 0);
        world.now = Time(12);

        let came = replied(&mut world, &door, answer);
        let waits = position(&world, 1);
        passed(&mut world, 12);

        assert_eq!(said(&came), [(bare(word), numbered(1))]);
        assert_eq!(came.refused, refused.map(refusal), "{word}");
        assert_eq!(
            [waits, position(&world, 1)],
            [Position::Waiting, Position::Closed]
        );
        assert_eq!(out(&world, &door), []);
    }
}

/// A reply that moves no task still shows that the door answers: an unreached door reads present.
///
/// Scenario: bo's door, whose wait is 30 seconds, leaves the bell of ana's task unanswered and is
/// rung again at 90; ana cancels the task, and the door replies `taken`, `refused` or `gone` at 92
/// (§8.4, rule 8).
///
/// Expected behavior:
/// - the reply records the plane's `change status` to `present`, then its `hand`;
/// - the door is not unreached, with no hand out.
#[test]
fn a_reply_that_moves_no_task_shows_an_unreached_door_present() {
    for (answer, word, _) in REPLIES {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let door = opened(&mut world, 30);
        sent(&mut world, "work", None);
        for now in [0, 30, 90] {
            passed(&mut world, now);
        }
        let cancel = Stated::Cancel(Canceling::Task(numbered(1)));
        world.must("ana", Some(ana()), cancel);
        world.now = Time(92);
        let unreached = hands(&world, &door).unreached;

        let came = replied(&mut world, &door, answer);

        assert_eq!(
            said(&came),
            [(bare("present"), door.clone()), (bare(word), numbered(1))]
        );
        assert_eq!([unreached, hands(&world, &door).unreached], [true, false]);
        assert_eq!(out(&world, &door), []);
    }
}

/// A reply once the registration's lease has run out moves no task, though no pass has recorded the
/// registration's end.
///
/// Scenario: the owner gives the role `agent` a lease of 60 seconds that work breaks; bo's door,
/// whose wait is 300 seconds, is rung ana's task at 0, and bo does nothing under his registration;
/// at 70, with no pass since, the door replies `taken`, `refused` or `gone` (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - the reply records the plane's `hand` alone, and the door has no hand out; `taken` is refused
///   `not_holder`;
/// - the task is as it was, waiting.
#[test]
fn a_reply_once_the_registration_s_lease_has_run_out_moves_no_task() {
    for (answer, word, closed) in REPLIES {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let declaration = Declaration {
            lease: Some(Lease {
                silence: Time(60),
                breaks: Breaks::Work,
            }),
            ..declaration()
        };
        let rule = Rule::Role {
            name: name("agent"),
            declaration,
        };
        world.must("owner", None, Stated::Rule(rule));
        let door = opened(&mut world, 300);
        sent(&mut world, "work", None);
        passed(&mut world, 0);
        let before = world.task(&numbered(1)).cloned();
        world.now = Time(70);

        let came = replied(&mut world, &door, answer);

        assert_eq!(said(&came), [(bare(word), numbered(1))]);
        let refused = closed.map(|_| refusal("not_holder"));
        assert_eq!(came.refused, refused, "{word}");
        assert_eq!(world.task(&numbered(1)).cloned(), before);
        assert_eq!(position(&world, 1), Position::Waiting);
        assert_eq!(out(&world, &door), []);
    }
}

/// A `taken` for a task the plane set aside stops as not built, as the same take made as an act
/// does, and takes nothing: the hand runs out at its wait.
///
/// Scenario: bo's door, whose wait is 30 seconds, is rung ana's task at 0, and the plane sets the
/// task aside; the door says `taken` at 2, and the courier passes at 30 and at 90 (§4.5; §8.4, rule
/// 2).
///
/// Expected behavior:
/// - the reply stops in the words the act stops in;
/// - the hand is out until the pass at 30, which ends it unanswered; the task stays set aside, and
///   is not rung again.
#[test]
fn a_taken_for_a_task_set_aside_is_not_built_as_its_take_by_an_act_is_not() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let door = opened(&mut world, 30);
    sent(&mut world, "work", None);
    passed(&mut world, 0);
    let Some(Fact::Task(Task::Waiting(waiting))) = world.state.facts.get(&numbered(1)).cloned()
    else {
        panic!("the task does not wait");
    };
    let aside = Task::Waiting(Waiting {
        aside: Some(Time(0)),
        ..waiting
    });
    (world.state.facts).insert(numbered(1), Fact::Task(aside));
    world.now = Time(2);

    let taken = world.heard::<Receive>(&replying(&world, &door, Reply::Taken));
    let take = Stated::Take(Taking::Task(numbered(1)));
    let act = world.act("bo", Some(bo()), take);
    let hands_out = [2, 30, 90].map(|now| {
        if now > 2 {
            passed(&mut world, now);
        }
        out(&world, &door)
    });

    assert_eq!(taken.err(), act.err());
    assert_eq!(hands_out, [vec![numbered(1)], vec![], vec![]]);
    assert!(hands(&world, &door).unreached);
    assert_eq!(position(&world, 1), Position::SetAside);
}
