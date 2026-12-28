// SPDX-License-Identifier: Apache-2.0
//! The door's clauses of time (§8.4): when a key is tried again after a hand went unanswered, and
//! whether at all after `gone`; and a reply that comes once the time by which it counts has
//! passed, which counts for nothing though the courier has not yet recorded the hand's run-out;
//! what a door's opening and its registration's end move of what waits under its region; and what
//! an act that puts a task back to wait moves of the door at its seat.

use munus_kernel::doors::reply::Receive;
use munus_kernel::rules::caps;
use munus_kernel::seats::door::{self, Next, Replying};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, Asked, Replied, decide, kind};
use munus_kernel::shape::hand::{Carries, Ended, Hands, Outstanding, Reply};
use munus_kernel::shape::ledger::{Id, Measure, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::{Door, Hold, Live, Region, Seat};
use munus_kernel::shape::task::{Task, Waiting};

use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::{agent, at, name, registration, seat};

mod back;
mod expired;
mod late;
mod moved_on;
mod ran_out;
mod reopened;
mod waiting;

/// The door of `hold-2`, which waits 30 seconds and has one hand at once.
fn bell() -> Door {
    Door {
        registration: Id("hold-2".to_owned()),
        address: name("a door"),
        carries: Carries::Bell,
        wait: Time(30),
        at_once: 1,
    }
}

/// The hand `n` at `bo`'s key, its `attempt`, ended at `ended` by `reply`, or unanswered.
fn ended(attempt: u32, ended: u64, reply: Option<Reply>) -> Ended {
    Ended {
        id: Id(format!("hand-{attempt}")),
        task: Id("task-1".to_owned()),
        key: seat("agent", "bo"),
        door: bell(),
        attempt,
        carries: Carries::Bell,
        ended: Time(ended),
        reply,
    }
}

/// A key whose hands go unanswered is tried again a minute after the wait ran out, then two,
/// four, and so on, to an hour, and never sooner.
///
/// Scenario: at one key, the last hand ended unanswered at 30 as attempt 1, 2, 3, 7 and 8, and as
/// an attempt past what a number of seconds doubles to (§8.4, rule 9).
///
/// Expected behavior:
/// - the next attempt is that number and one, at 90, 150, 270, 3630, 3630 and 3630.
#[test]
fn an_unanswered_key_is_tried_again_after_a_minute_doubling_to_an_hour() {
    let next =
        [1, 2, 3, 7, 8, u32::MAX - 1].map(|attempt| door::next(Some(&ended(attempt, 30, None))));

    assert_eq!(
        next,
        [
            (2, 90),
            (3, 150),
            (4, 270),
            (8, 3630),
            (9, 3630),
            (u32::MAX, 3630)
        ]
        .map(|(n, at)| { Next::Again { n, at: Time(at) } })
    );
}

/// `gone` retires a key at its door for the registration's life; any other reply leaves it open,
/// and a key no hand ended at is open.
///
/// Scenario: the last hand at a key ended by `gone`, by `taken`, by `refused`, and none ended
/// there (§8.4, rule 2).
///
/// Expected behavior:
/// - after `gone` there is never another attempt; otherwise the next is a first, at once.
#[test]
fn gone_retires_a_key_and_any_other_reply_leaves_it_open() {
    let next = [
        door::next(Some(&ended(3, 40, Some(Reply::Gone)))),
        door::next(Some(&ended(3, 40, Some(Reply::Taken)))),
        door::next(Some(&ended(3, 40, Some(Reply::Refused)))),
        door::next(None),
    ];

    assert_eq!(next, [Next::Never, Next::First, Next::First, Next::First]);
}

/// A reply that comes once the time by which it counts has passed is no reply, though the hand is
/// still outstanding because no pass has recorded its run-out; one that comes in time counts.
///
/// Scenario: bo's task `task-1` waits, handed at `hold-2`'s door at 0, its reply counting until
/// 30, and no pass has run since; the door replies `refused` at 31, and again at 30 (§8.4, rule
/// 2).
///
/// Expected behavior:
/// - at 31 the reply decides nothing: no entry, no end, no hand ended;
/// - at 30 it records the plane's `end` and ends the hand with its reply.
#[test]
fn a_reply_past_the_time_by_which_it_counts_decides_nothing() {
    let world = replying(waiting());
    let refused = Replying {
        door: Id("hold-2".to_owned()),
        hand: Id("hand-1".to_owned()),
        task: one(),
        answer: Some(Reply::Refused),
    };

    let late = decided(&refused, Time(31), &world);
    let in_time = decided(&refused, Time(30), &world);

    assert_eq!(late, Replied::default());
    assert_eq!(
        in_time
            .entries
            .iter()
            .map(|made| made.act)
            .collect::<Vec<_>>(),
        [Act::Reaction(Reaction::End)]
    );
    assert_eq!(
        in_time.ended.map(|hand| (hand.reply, hand.ended)),
        Some((Some(Reply::Refused), Time(30)))
    );
}

/// bo's task, sent by ana and waiting at `agent/bo`.
fn waiting() -> Waiting {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        munus_kernel::acts::Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    match world.task(&one()).cloned() {
        Some(Task::Waiting(waiting)) => waiting,
        other => panic!("no task waiting: {other:?}"),
    }
}

/// The world of a reply to the hand of `waiting` at `hold-2`'s door, made at 0, no task gated at
/// its seat.
fn replying(waiting: Waiting) -> Answers {
    let key: Seat = waiting.to.clone();
    let mut world = Answers::default();
    world.put::<kind::Hands>(
        Id("hold-2".to_owned()),
        Hands {
            outstanding: vec![Outstanding {
                id: Id("hand-1".to_owned()),
                at: at(5),
                task: waiting.id.clone(),
                key,
                door: bell(),
                attempt: 1,
                carries: Carries::Bell,
                counts_until: Time(30),
            }],
            unreached: false,
            changes: 0,
            queue: Vec::new(),
        },
    );
    let live = Live {
        id: Id("hold-2".to_owned()),
        ..registration("bo", &waiting.to, 1)
    };
    world.put::<kind::Hold>(live.id.clone(), Some(Hold::Live(live)));
    world.put::<kind::Role>(name("agent"), Some(agent()));
    world.put::<kind::Under>(
        Region::Seat(waiting.to.clone()),
        vec![Task::Waiting(waiting.clone())],
    );
    world.put::<kind::Door>(Id("hold-2".to_owned()), Some(bell()));
    world.put::<kind::Copies>(waiting.message.clone(), Vec::new());
    world.put::<kind::Measure>(
        (
            Measure {
                name: name("gated"),
            },
            caps::at(&waiting.to),
            Time(30),
        ),
        0,
    );
    world.put::<kind::Task>(waiting.id.clone(), Some(Task::Waiting(waiting)));
    world.put::<kind::Revision>((), at(5));
    world
}

/// What the decider of a reply decides of `replying` at `now`, every question answered from
/// `world`.
fn decided(replying: &Replying, now: Time, world: &Answers) -> Replied {
    let mut known = Answers::default();
    for _ in 0..8 {
        match decide::<Receive>(replying, now, &known).unwrap() {
            Asked::Output(replied) => return replied,
            Asked::NotBuilt(what) => panic!("not built: {what:?}"),
            Asked::Missed(missed) => panic!("missed: {missed:?}"),
            Asked::Questions(questions) => {
                for question in &questions {
                    assert!(known.fill(question, world), "no answer to {question:?}");
                }
            }
        }
    }
    panic!("no output in 8 rounds")
}
