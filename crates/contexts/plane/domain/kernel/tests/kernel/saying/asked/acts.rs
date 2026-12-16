// SPDX-License-Identifier: Apache-2.0
//! Every act on a task whose question went unanswered records that first, where it is admitted
//! (§5; §8.1, step 4): whoever makes it, whatever it does to the task, and by whatever path the
//! kernel decides it, nothing of the question is lost.

use munus_kernel::acts::{Answering, Assigned, Canceling, Releasing, Stated, Taking, Witnessed};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Amount, Id, Meter, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::turn::Item;

use super::said;
use super::unanswered::{recorded, unanswered};
use crate::saying::acts::{AGENTS, by, one, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{name, seat};

/// How a world stands before the act: what is done to it after bo's question, before its time to
/// reply.
type Before = fn(&mut World);

/// Nothing more than the question.
const fn asked(_: &mut World) {}

/// Ana offers bo an earlier deadline, 80.
fn offered(world: &mut World) {
    must(world, "ana", amending(80));
}

/// Bo gives the task back to its seat.
fn released(world: &mut World) {
    must(world, "bo", Stated::Release(Releasing::Task(one())));
}

/// Bo gives the task back and takes it again until it is set aside.
fn set_aside(world: &mut World) {
    while !matches!(position(world), task::Position::SetAside) {
        released(world);
        if matches!(position(world), task::Position::InputRequired) {
            must(world, "bo", Stated::Take(Taking::Task(one())));
        }
    }
}

/// What `task-1` reads as.
fn position(world: &World) -> task::Position {
    task::position(world.task(&one()).expect("the task"))
}

/// Ana's amend of the deadline to `to`.
const fn amend(to: u64, task: munus_kernel::shape::ledger::Id) -> Stated {
    Stated::Amend(Amend {
        task,
        deadline: Time(to),
    })
}

/// Ana's amend of `task-1`'s deadline to `to`.
fn amending(to: u64) -> Stated {
    amend(to, one())
}

/// Makes `who`'s act, as its agent's seat, which is admitted.
fn must(world: &mut World, who: &str, stated: Stated) {
    by(world, who, stated).expect("built").expect("admitted");
}

/// A space in which ana sent bo `task-1` at 0, with a deadline of 100 and a budget of 10 on `money`;
/// bo took it, and at 10 asked ana about it, to be replied to by 50; as `before` leaves it at 20;
/// and at 60, its time to reply over.
fn questioned(before: Before) -> World {
    let mut world = World::new(&AGENTS, &[]);
    let budget = vec![(Meter(name("money")), Amount(10))];
    let sent = Send {
        deadline: Some(Time(100)),
        ..send(&seat("agent", "bo"), budget)
    };
    must(&mut world, "ana", Stated::Send(sent));
    must(&mut world, "bo", Stated::Take(Taking::Task(one())));
    world.now = Time(10);
    must(&mut world, "bo", said("ana", Some(50)));
    world.now = Time(20);
    before(&mut world);
    world.now = Time(60);
    world
}

/// A message to `to`'s agent's seat about `task-1`, as `topic` names it: a task, or one it only
/// joins, as the wire states either.
fn naming(to: &str, topic: fn(Id) -> Topic) -> Stated {
    Stated::Send(Send {
        about: Some(topic(one())),
        ..about(&seat("agent", to), "task-1")
    })
}

/// One act on `task-1`: its name, what comes before it, who makes it, and what it states.
type Case = (&'static str, Before, &'static str, Stated);

/// Every act on a task that is admitted on one whose question went unanswered, each as the test
/// below tells it.
fn cases() -> [Case; 18] {
    let report = |completion| {
        Stated::Report(Report {
            task: one(),
            completion,
        })
    };
    let refuse = Stated::Refuse(Refuse {
        task: one(),
        reason: None,
    });
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: one(),
        meter: Meter(name("money")),
        amount: Amount(3),
    }));
    [
        ("a report on work", asked, "bo", report(false)),
        ("a completion report", asked, "bo", report(true)),
        (
            "an answer",
            asked,
            "bo",
            Stated::Answer(Answering::Task(one())),
        ),
        ("a refuse", asked, "bo", refuse),
        (
            "a release",
            asked,
            "bo",
            Stated::Release(Releasing::Task(one())),
        ),
        ("a cost", asked, "bo", cost),
        ("bo to ana", asked, "bo", said("ana", None)),
        (
            "bo to cy",
            asked,
            "bo",
            Stated::Send(about(&seat("agent", "cy"), "task-1")),
        ),
        (
            "bo to ana, joining only",
            asked,
            "bo",
            naming("ana", Topic::Joins),
        ),
        (
            "bo to cy, about a task",
            asked,
            "bo",
            naming("cy", Topic::Task),
        ),
        (
            "a take of an offer",
            offered,
            "bo",
            Stated::Take(Taking::Amendment(one())),
        ),
        ("a take", released, "bo", Stated::Take(Taking::Task(one()))),
        (
            "a cancel",
            asked,
            "ana",
            Stated::Cancel(Canceling::Task(one())),
        ),
        ("an amend that holds", asked, "ana", amending(400)),
        ("an amend that offers", asked, "ana", amending(90)),
        ("ana to bo", asked, "ana", said("bo", None)),
        (
            "ana to bo, joining only",
            asked,
            "ana",
            naming("bo", Topic::Joins),
        ),
        (
            "a redrive",
            set_aside,
            "owner",
            Stated::Assign(Assigned::Task(one())),
        ),
    ]
}

/// Each admitted act on a task records first that the task's question went unanswered, tells bo's
/// seat once, and takes its place after; and the courier's next pass finds nothing more to record.
///
/// Scenario: ana sent bo `task-1` with a deadline of 100 and a budget; bo took it, and at 10 asked,
/// to be replied to by 50. At 60, before any pass, one act names the task. Bo's: a report on work, a
/// completion report, an answer, a refuse, a release, a cost of 3, a message to ana, the same
/// held to joining the task, one to cy, who is neither party, the same naming a task by its kind,
/// a take of the earlier deadline ana had offered, and a take of the task he had given back. Ana's:
/// a cancel, an amend to 400, which holds at once, one to 90, which is an offer, a message to bo,
/// and the same held to joining. The owner's redrive of the task, set aside after bo's releases.
/// What varies is the act. The courier passes at 60 (§4.3; §5; §8.1, step 4; §8.2, step 3).
///
/// Expected behavior:
/// - each is admitted, the first thing its step records the plane's `unanswered` on `task-1`, due at
///   50 and recorded at 60, before the act's own entry, and nothing else of the question;
/// - the ledger's revisions run on one by one;
/// - bo's seat is told `unanswered` once, and no question of the task is open;
/// - the pass after it records nothing of the question.
#[test]
fn every_admitted_act_on_a_task_records_its_question_unanswered_first() {
    for (case, before, who, stated) in cases() {
        let mut world = questioned(before);
        let recorded_before = world.state.entries.len();
        let made_as = (who != "owner").then(|| seat("agent", who));

        let came: Came = world.act(who, made_as, stated);

        assert!(matches!(came, Ok(Ok(_))), "{case}: {came:?}");
        let entries = &world.state.entries[recorded_before..];
        assert_eq!(
            recorded(&entries[..1]),
            [unanswered(&one(), 50, 60)],
            "{case}"
        );
        let of_the_question = |entry: &&munus_kernel::shape::ledger::Entry| {
            entry.act == Act::Reaction(Reaction::Unanswered)
        };
        assert_eq!(entries.iter().filter(of_the_question).count(), 1, "{case}");
        assert!(entries.len() > 1, "{case}");
        let run: Vec<u64> = (world.state.entries.iter())
            .map(|entry| entry.revision.0)
            .collect();
        assert!(run.windows(2).all(|pair| pair[1] == pair[0] + 1), "{case}");
        let told = (world.state.heads[&seat("agent", "bo")].iter())
            .filter(|served| served.word == Item::Unanswered)
            .count();
        assert_eq!(told, 1, "{case}");
        let pause = task::history(world.task(&one()).expect("the task")).pause;
        assert_eq!((pause.reply, pause.unanswered), (None, 1), "{case}");
        let after = world.state.entries.len();
        world.react().expect("a pass built");
        assert!(
            !(world.state.entries[after..].iter()).any(|entry| of_the_question(&entry)),
            "{case}"
        );
    }
}

/// An amend is judged against the deadline the unanswered question moved on its way, not the one
/// the store held: a deadline between the two is an offer.
///
/// Scenario: ana sent bo `task-1` with a deadline of 100; bo took it, and at 10 asked, to be replied
/// to by 50. Nobody replied. At 60, before any pass, ana amends the deadline to 120 (§4.2, §5, §7).
///
/// Expected behavior:
/// - it is admitted, after the plane's `unanswered` on `task-1`, due at 50;
/// - the question moved the deadline to 140, so 120 asks more of bo: an offer, and 140 stands.
#[test]
fn an_amend_is_judged_against_the_deadline_its_task_s_question_moved_on_its_way() {
    let mut world = questioned(asked);
    let recorded_before = world.state.entries.len();

    let came: Came = world.act("ana", Some(seat("agent", "ana")), amending(120));

    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
    let entries = &world.state.entries[recorded_before..];
    assert_eq!(recorded(&entries[..1]), [unanswered(&one(), 50, 60)]);
    let found = world.task(&one()).expect("the task");
    assert_eq!(task::deadline(task::envelope(found)), Some(Time(140)));
    assert_eq!(task::history(found).offer, Some(Time(120)));
}
