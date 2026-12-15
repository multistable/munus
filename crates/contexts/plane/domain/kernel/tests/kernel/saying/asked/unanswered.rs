// SPDX-License-Identifier: Apache-2.0
//! A question whose time to reply runs out with no reply (§5; §8.1, step 4): an admitted act on its
//! task records first that it went unanswered, the custodian told and the clock run again from that
//! time; a refused one records nothing of it; and each question of one task that goes so is
//! recorded under an id of its own.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Entry, Id, Outcome, Time};
use munus_kernel::shape::machine::{Reaction, Referred};
use munus_kernel::shape::task::{Ending, Task};
use munus_kernel::shape::turn::Item;

use super::{pause, said, taken};
use crate::saying::acts::{AGENTS, bare, by, one, refusal, send, words};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::seat;

/// What an entry of the plane says: its reaction and what it states, when it was due, when it was
/// recorded, and the task it is on.
pub type Recorded = (Act, Vec<Said>, Outcome, Time, Vec<Effect>);

/// What each of `entries` says.
pub fn recorded(entries: &[Entry]) -> Vec<Recorded> {
    let says = |entry: &Entry| {
        (
            entry.act,
            entry.declared.said.clone(),
            entry.outcome,
            entry.time,
            entry.effects.clone(),
        )
    };
    entries.iter().map(says).collect()
}

/// The plane's `unanswered` on `task`, due at `due` and recorded at `now`.
pub fn unanswered(task: &Id, due: u64, now: u64) -> Recorded {
    (
        Act::Reaction(Reaction::Unanswered),
        vec![bare("unanswered")],
        Outcome::Applied { due: Time(due) },
        Time(now),
        vec![Effect::from(task.clone())],
    )
}

/// A report that says a task is at work.
fn working(on: &Id) -> Stated {
    Stated::Report(Report {
        task: on.clone(),
        completion: false,
    })
}

/// The last `n` words served to `who`'s agent's seat, with the facts they are of.
pub fn served(world: &World, who: &str, n: usize) -> Vec<(Item, Id)> {
    let head = &world.state.heads[&seat("agent", who)];
    (head[head.len().saturating_sub(n)..].iter())
        .map(|served| (served.word, served.fact.clone()))
        .collect()
}

/// The deadline of `task-1`.
fn deadline(world: &World) -> Option<Time> {
    task::deadline(task::envelope(world.task(&one()).expect("the task")))
}

/// A question whose time to reply has come goes unanswered: an act on its task records it first,
/// tells the custodian, and runs the task's clock again from that time.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§4.3, §5). At 10 bo
/// asks, to be replied to by 50; at 60, with no reply, bo reports on it, and at 70 again.
///
/// Expected behavior:
/// - the first report records, before itself, the plane's `unanswered` on the task, due at 50 and
///   recorded at 60, and is admitted;
/// - bo's head is served `unanswered` for the task, and ana's nothing after bo's question;
/// - the task reads `working`, its pause over with 40 taken, one question unanswered, and its
///   deadline 140;
/// - the second report records nothing before itself.
#[test]
fn a_question_whose_time_to_reply_has_come_goes_unanswered_and_the_clock_runs_again() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    world.now = Time(60);

    let first = by(&mut world, "bo", working(&one())).unwrap().unwrap();
    let standing = world.task(&one()).cloned().expect("the task");
    world.now = Time(70);
    let second = by(&mut world, "bo", working(&one())).unwrap().unwrap();

    assert_eq!(recorded(&first.due), [unanswered(&one(), 50, 60)]);
    assert!(first.act.is_ok());
    assert_eq!(served(&world, "bo", 1), [(Item::Unanswered, one())]);
    assert_eq!(
        served(&world, "ana", 1),
        [(Item::Joined, Id("message-2".to_owned()))]
    );
    assert_eq!(task::position(&standing), task::Position::Working);
    let paused = task::history(&standing).pause;
    assert_eq!((paused.taken, paused.reply), (Time(40), None));
    assert_eq!(paused.unanswered, 1);
    assert_eq!(deadline(&world), Some(Time(140)));
    assert_eq!(second.due, Vec::new());
}

/// A reply that comes after the time to reply by joins its task, and moves its clock no more.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§4.3, §5). At 10 bo
/// asks, to be replied to by 50; at 60 ana says about it.
///
/// Expected behavior:
/// - ana's message records first that the question went unanswered at 50, and joins the task;
/// - bo's head is served `unanswered`, then the message;
/// - 40 is taken and the deadline is 140, not 150.
#[test]
fn a_reply_after_the_time_to_reply_joins_its_task_and_moves_its_clock_no_more() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    world.now = Time(60);

    let late = by(&mut world, "ana", said("bo", None)).unwrap().unwrap();

    assert_eq!(recorded(&late.due), [unanswered(&one(), 50, 60)]);
    assert_eq!(
        served(&world, "bo", 2),
        [
            (Item::Unanswered, one()),
            (Item::Joined, Id("message-3".to_owned()))
        ]
    );
    assert_eq!(pause(&world).taken, Time(40));
    assert_eq!(deadline(&world), Some(Time(140)));
}

/// Each question of one task that goes unanswered is recorded under an id of its own, since no two
/// entries of the plane share one.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§5, §8.2). bo asks
/// at 10, to be replied to by 20, and reports at 30; asks at 40, by 50, and reports at 60.
///
/// Expected behavior:
/// - each report records one `unanswered`, due at 20 and at 50, under two ids;
/// - two questions of the task went unanswered, 20 is taken, and the deadline is 120.
#[test]
fn each_question_of_one_task_gone_unanswered_is_recorded_under_an_id_of_its_own() {
    let mut world = taken();
    let mut ids = Vec::new();

    for (at, by_time, then) in [(10, 20, 30), (40, 50, 60)] {
        world.now = Time(at);
        by(&mut world, "bo", said("ana", Some(by_time)))
            .unwrap()
            .unwrap();
        world.now = Time(then);
        let reported = by(&mut world, "bo", working(&one())).unwrap().unwrap();
        assert_eq!(recorded(&reported.due), [unanswered(&one(), by_time, then)]);
        ids.push(reported.due[0].id.clone());
    }

    assert_ne!(ids[0], ids[1]);
    assert_eq!(
        (pause(&world).unanswered, pause(&world).taken),
        (2, Time(20))
    );
    assert_eq!(deadline(&world), Some(Time(120)));
}

/// A refused act records nothing of a question that went unanswered, which is none of its author's
/// own facts: it stays for the plane to record (§8.1, "What a refused act commits").
///
/// Scenario: ana sends `x` to bo, who takes it and at 10 asks, to be replied to by 50. At 60 cy,
/// who has nothing to do with the task, reports on it.
///
/// Expected behavior:
/// - the report is refused `not_custodian`, and the ledger holds no entry more;
/// - the question stands open as it was, and bo's head is served nothing more.
#[test]
fn a_refused_act_records_no_question_unanswered() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    let (entries, stood) = (world.state.entries.len(), pause(&world));
    let head = world.state.heads[&seat("agent", "bo")].clone();
    world.now = Time(60);

    let refused = by(&mut world, "cy", working(&one()));

    assert_eq!(refused, Ok(Err(refusal("not_custodian"))));
    assert_eq!(world.state.entries.len(), entries);
    assert_eq!(pause(&world), stood);
    assert_eq!(world.state.heads[&seat("agent", "bo")], head);
}

/// A task that ended with its question open has no clock to run again: an act on it after the time
/// to reply by records nothing of the question.
///
/// Scenario: ana sends `x` to bo, who takes it and at 10 asks, to be replied to by 50; at 20 ana
/// cancels the task. At 60 bo, who held it, reports it complete, late; the courier passes (§4.5,
/// §5).
///
/// Expected behavior:
/// - bo's report is recorded as `late`, with nothing before it, and bo's head is told of nothing;
/// - the pass records nothing, and the task stands canceled at 20, its deadline 100.
#[test]
fn a_task_that_ended_with_its_question_open_has_nothing_recorded_of_it() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    world.now = Time(20);
    by(&mut world, "ana", Stated::Cancel(Canceling::Task(one())))
        .unwrap()
        .unwrap();
    let ended = world.task(&one()).cloned();
    let told = world.state.heads[&seat("agent", "bo")].clone();
    world.now = Time(60);
    let completion = Stated::Report(Report {
        task: one(),
        completion: true,
    });

    let late = by(&mut world, "bo", completion);

    assert_eq!(words(&late), [(Act::Report, vec![bare("late")])]);
    let before = world.state.entries.len();
    world.react().expect("a pass built");
    assert_eq!(world.state.entries.len(), before);
    assert_eq!(world.task(&one()).cloned(), ended);
    assert_eq!(world.state.heads[&seat("agent", "bo")], told);
    assert_eq!(deadline(&world), Some(Time(100)));
}

/// A question to be replied to by a time already past goes unanswered at once, and moves no
/// deadline, since the clock never stood.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§4.3). At 10 bo asks,
/// to be replied to by 5, and reports on it at the same time.
///
/// Expected behavior:
/// - the report records the question unanswered, due at 5;
/// - nothing is taken, and the deadline is still 100.
#[test]
fn a_question_to_be_replied_to_by_a_time_already_past_goes_unanswered_and_moves_no_deadline() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(5))).unwrap().unwrap();

    let reported = by(&mut world, "bo", working(&one())).unwrap().unwrap();

    assert_eq!(recorded(&reported.due), [unanswered(&one(), 5, 10)]);
    assert_eq!((pause(&world).taken, pause(&world).reply), (Time(0), None));
    assert_eq!(deadline(&world), Some(Time(100)));
}

/// A message about a task that joins it not, and opens a task of its own, records first that the
/// task's question went unanswered.
///
/// Scenario: ana sends `x` to bo, who takes it and at 10 asks, to be replied to by 50. At 60 bo says
/// about the task to cy, who is neither of its two parties (§4.3).
///
/// Expected behavior:
/// - bo's message records the question unanswered, due at 50, and opens a task of its own, served
///   to cy;
/// - `task-1` stands `working`, its deadline 140.
#[test]
fn a_message_to_a_third_party_records_the_question_unanswered_and_opens_its_own_task() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    world.now = Time(60);

    let told = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "cy"), "task-1")),
    );

    let told = told.expect("built").expect("admitted");
    assert_eq!(recorded(&told.due), [unanswered(&one(), 50, 60)]);
    let Some(Referred::One(opened)) = told.receipt.map(|receipt| receipt.refers) else {
        panic!("one task");
    };
    assert_eq!(served(&world, "cy", 1), [(Item::Task, opened.clone())]);
    assert!(opened != one() && world.task(&opened).is_some());
    let standing = world.task(&one()).expect("the task");
    assert_eq!(task::position(standing), task::Position::Working);
    assert_eq!(deadline(&world), Some(Time(140)));
}

/// An act that names several tasks records each question gone unanswered, in the order they were
/// asked, before the deadline of any of them.
///
/// Scenario: bo and cy bind `review/space`, where ana sends `x` at 0 in two copies with a deadline
/// of 100; bo takes `task-1` and cy `task-2`. cy asks at 10, to be replied to by 60, and bo at 20, by
/// 40. At 130 ana cancels the message, whose copies are the two (§4.7; §8.1, step 4; §8.2).
///
/// Expected behavior:
/// - before the cancel come cy's question unanswered, due at 60, bo's, due at 40, and then the end
///   of `task-1`, whose deadline moved to 120; `task-2`, whose moved to 150, is canceled.
#[test]
fn a_cancel_of_several_copies_records_their_questions_unanswered_before_any_deadline() {
    let mut world = World::new(&AGENTS, &["bo", "cy"]);
    let copies = Send {
        copies: 2,
        deadline: Some(Time(100)),
        ..send(&seat("review", "space"), Vec::new())
    };
    by(&mut world, "ana", Stated::Send(copies))
        .unwrap()
        .unwrap();
    let two = Id("task-2".to_owned());
    for (who, copy) in [("bo", one()), ("cy", two.clone())] {
        by(&mut world, who, Stated::Take(Taking::Task(copy)))
            .unwrap()
            .unwrap();
    }
    world.now = Time(10);
    let question = |on: &Id, reply_by| {
        Stated::Send(Send {
            reply_by: Some(Time(reply_by)),
            content: Digest(format!("about {}", on.0)),
            ..about(&seat("agent", "ana"), &on.0)
        })
    };
    by(&mut world, "cy", question(&two, 60)).unwrap().unwrap();
    world.now = Time(20);
    by(&mut world, "bo", question(&one(), 40)).unwrap().unwrap();
    world.now = Time(130);

    let canceled = by(
        &mut world,
        "ana",
        Stated::Cancel(Canceling::Message(Id("message-1".to_owned()))),
    );

    let canceled = canceled.expect("built").expect("admitted");
    let expired = (
        Act::Reaction(Reaction::End),
        vec![bare("expired")],
        Outcome::Applied { due: Time(120) },
        Time(130),
        vec![Effect::from(one())],
    );
    assert_eq!(
        recorded(&canceled.due),
        [
            unanswered(&two, 60, 130),
            unanswered(&one(), 40, 130),
            expired
        ]
    );
    let ending = |id: &Id| match world.task(id) {
        Some(Task::Closed(closed)) => closed.ending,
        other => panic!("{other:?} stands open"),
    };
    assert_eq!(ending(&one()), Ending::Expired);
    assert!(matches!(ending(&two), Ending::Canceled(_)));
}
