// SPDX-License-Identifier: Apache-2.0
//! A question (§4.3, §5): a custodian's joined message that names a time to reply by stops its
//! task's clock until its sender's next message about it, or that time, every pause of the task
//! within the task's own length.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::joined;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Revision, Time};
use munus_kernel::shape::task::{Pause, Reply, Task};

use crate::saying::acts::{AGENTS, by, one, refusal, send};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::seat;

/// A world in which ana sent `x` to bo at 0, with a deadline of 100, and bo took it.
fn taken() -> World {
    let mut world = World::new(&AGENTS, &[]);
    let stated = Send {
        deadline: Some(Time(100)),
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world
}

/// A message about the task, said by `who` to `to`'s agent's seat, with a time to reply by or none.
fn said(to: &str, reply_by: Option<u64>) -> Stated {
    Stated::Send(Send {
        reply_by: reply_by.map(Time),
        copies: 1,
        set: None,
        ..about(&seat("agent", to), "task-1")
    })
}

/// The task's pause.
fn pause(world: &World) -> Pause {
    task::history(world.task(&one()).expect("the task")).pause
}

/// The revision of the last entry recorded.
fn last(world: &World) -> Revision {
    world.state.entries.last().expect("an entry").revision
}

/// A custodian's question stops its task's clock: past its deadline the task stays open, until its
/// sender's next message about it ends the pause and moves the deadline on.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§4.3, §5). At 90
/// bo says about it to ana, to be replied to by 150; at 120, past the deadline, bo reports on it;
/// at 130 ana says about it to bo; at 141 bo reports on it again.
///
/// Expected behavior:
/// - after bo's question the task reads `input-required`, its pause open since 90 until 150;
/// - bo's report at 120 is admitted, and nothing falls due on its way;
/// - ana's message ends the pause: 40 taken, the deadline 140, and the task reads `working`;
/// - at 141 the report is refused `not_custodian`, and records nothing: the task's end at 140 is
///   the plane's own step, and the task still stands with its deadline at 140 (§8.1, "Whose
///   before what").
#[test]
fn a_custodian_s_question_stops_its_task_s_clock_until_its_sender_s_next_message() {
    let mut world = taken();

    world.now = Time(90);
    by(&mut world, "bo", said("ana", Some(150)))
        .unwrap()
        .unwrap();
    let asked = world.task(&one()).cloned().expect("the task");
    let question = last(&world);
    world.now = Time(120);
    let reported = by(
        &mut world,
        "bo",
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );
    world.now = Time(130);
    by(&mut world, "ana", said("bo", None)).unwrap().unwrap();
    let answered = world.task(&one()).cloned().expect("the task");
    world.now = Time(141);
    let late = by(
        &mut world,
        "bo",
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );

    assert_eq!(task::position(&asked), task::Position::InputRequired);
    assert_eq!(
        task::history(&asked).pause.reply,
        Some(Reply {
            since: Time(90),
            by: Time(150),
            asked: question,
        })
    );
    let reported = reported.unwrap().unwrap();
    assert!(reported.act.is_ok() && reported.due.is_empty());
    assert_eq!(task::history(&answered).pause.taken, Time(40));
    assert_eq!(task::history(&answered).pause.reply, None);
    assert_eq!(task::deadline(task::envelope(&answered)), Some(Time(140)));
    assert_eq!(task::position(&answered), task::Position::Working);
    assert_eq!(late, Ok(Err(refusal("not_custodian"))));
    let standing = world.task(&one()).expect("the task");
    assert!(!matches!(standing, Task::Closed(_)));
    assert_eq!(task::deadline(task::envelope(standing)), Some(Time(140)));
}

/// A later question keeps the pause's start, replaces the time to reply by and is the one that
/// stands, and every pause of a task, taken together, stays within the task's own length.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, a length of 100, and bo takes it
/// (§4.3). At 10 bo asks, to be replied to by 500; at 20 bo asks again, by 60; at 50 ana says
/// about it; at 60 bo asks, by 1000; at 90 ana says about it. Apart, the clause itself is asked of
/// a task whose pauses have taken its whole length.
///
/// Expected behavior:
/// - the first question's time to reply by is cut to 110, the task's length from the pause's start;
/// - the second keeps the start at 10, replies by 60, and is the question that stands;
/// - after ana's message 40 is taken, and the third is cut to 120, the 60 that is left;
/// - after ana's second message 70 is taken;
/// - a question on a task whose pauses took its whole length stops no clock.
#[test]
fn a_later_question_keeps_the_pause_s_start_and_every_pause_stays_within_the_task_s_length() {
    let mut world = taken();
    let mut asked = Vec::new();

    for (at, who, reply_by) in [
        (10, "bo", Some(500)),
        (20, "bo", Some(60)),
        (50, "ana", None),
        (60, "bo", Some(1000)),
        (90, "ana", None),
    ] {
        world.now = Time(at);
        let to = if who == "bo" { "ana" } else { "bo" };
        by(&mut world, who, said(to, reply_by)).unwrap().unwrap();
        asked.push((pause(&world), last(&world)));
    }
    let mut spent = world.task(&one()).cloned().expect("the task");
    task::parts_mut(&mut spent).1.pause.taken = Time(100);
    let stopped = joined::asked(spent.clone(), Time(300), (Revision(99), Time(95)));

    let open = |since, until, question| {
        Some(Reply {
            since: Time(since),
            by: Time(until),
            asked: question,
        })
    };
    let [
        (first, at),
        (second, again),
        (replied, _),
        (third, anew),
        (over, _),
    ] = asked[..]
    else {
        panic!("five messages");
    };
    assert_eq!(first.reply, open(10, 110, at));
    assert_eq!(second.reply, open(10, 60, again));
    assert_eq!(
        (replied.taken, third.reply),
        (Time(40), open(60, 120, anew))
    );
    assert_eq!((over.taken, over.reply), (Time(70), None));
    assert_eq!(stopped, spent);
}

/// A time to reply by on a message that is not the custodian's stops no clock.
///
/// Scenario: ana sends `x` to bo, who takes it (§4.3). ana, its sender, says about it to bo with
/// a time to reply by of 50. Apart, ana sends `x` to `review/space`, which bo and cy hold, cy
/// takes it, and bo, another holder, says about it to ana with a time to reply by of 50.
///
/// Expected behavior:
/// - after ana's message no question is open, and the task reads `working`;
/// - after bo's no question is open, and the task reads `working`.
#[test]
fn a_time_to_reply_by_on_a_message_that_is_not_the_custodian_s_stops_no_clock() {
    let mut world = taken();
    by(&mut world, "ana", said("bo", Some(50)))
        .unwrap()
        .unwrap();
    let by_sender = world.task(&one()).cloned().expect("the task");
    let mut pool = World::new(&AGENTS, &["bo", "cy"]);
    pool.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    pool.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(one())),
    );

    by(&mut pool, "bo", said("ana", Some(50))).unwrap().unwrap();

    assert_eq!(task::history(&by_sender).pause.reply, None);
    assert_eq!(task::position(&by_sender), task::Position::Taken);
    let held = pool.task(&one()).expect("the task");
    assert_eq!(task::history(held).pause.reply, None);
    assert_eq!(task::position(held), task::Position::Working);
}

/// An act on a task whose question's time to reply has come stops as not built: what follows is
/// §5's own.
///
/// Scenario: ana sends `x` to bo at 0 with a deadline of 100, and bo takes it (§4.3, §5). At 10
/// bo asks, to be replied to by 50; at 50 bo reports on it.
///
/// Expected behavior:
/// - the report stops as not built, naming the custodian told and the clock run again.
#[test]
fn an_act_on_a_task_whose_question_s_time_to_reply_has_come_is_not_built() {
    let mut world = taken();
    world.now = Time(10);
    by(&mut world, "bo", said("ana", Some(50)))
        .unwrap()
        .unwrap();
    world.now = Time(50);

    let reported = by(
        &mut world,
        "bo",
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );

    assert_eq!(
        reported,
        Err(NotBuilt(
            "a question whose time to reply has come: `unanswered` served to the task's \
             address, and its clock run again from that time (§5)"
        ))
    );
}
