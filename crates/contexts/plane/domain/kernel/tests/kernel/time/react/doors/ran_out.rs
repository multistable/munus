// SPDX-License-Identifier: Apache-2.0
//! An act on a task whose question's time to reply ran out with no pass since (§5; §8.1, step 4):
//! the step writes the task twice, as the plane's `unanswered` leaves it and then as the act does,
//! and the door's queue is keyed again from the last of the two (§8.2, step 10).

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Canceling, Releasing, Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::doors::reply::Receive;
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::door::{Opening, Replying};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::hand::{Carries, Reply};
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Places, Seat};

use super::waiting::registered;
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::{declaration, name, seat};

/// `who`'s own seat.
fn at(who: &str) -> Seat {
    seat("agent", who)
}

/// `who`'s send to `to` about `task-1`, with `by` its time to reply by.
fn about(who: &str, to: &str, by: Option<Time>) -> Stated {
    Stated::Send(Send {
        content: Digest(format!("{who} on it")),
        about: Some(Topic::Task(one())),
        reply_by: by,
        ..send(&at(to), Vec::new())
    })
}

/// Opens a door on bo's registration of `at`, which rings and waits 30 seconds, and returns the
/// registration.
fn opened(world: &mut World, at: &Seat) -> Id {
    let door = registered(world, "bo", at);
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: door.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(30)),
        at_once: None,
    };
    let heard = world.signal::<Open>(&opening).expect("a door that rings");
    assert!(matches!(heard.kept, Ok(Some(_))), "{heard:?}");
    door
}

/// How bo comes to hold `task-1`, once his door is rung it.
#[derive(Clone, Copy)]
enum Taken {
    /// By the door's reply `taken`.
    AtTheDoor,
    /// By a take of his own.
    ByAct,
}

/// A world at 111, the last pass at 0, in which bo's door was rung `task-1`, which ana sent him, and
/// he took it as `taken` says, asked her about it at 5 with a time to reply by of 95, and gave it
/// back at 50; and his registration.
fn ran_out(taken: Taken) -> (World, Id) {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let door = opened(&mut world, &at("bo"));
    let sent = Stated::Send(send(&at("bo"), Vec::new()));
    world.must("ana", Some(at("ana")), sent);
    world.react().expect("a pass");
    match taken {
        Taken::AtTheDoor => {
            let hand = world.state.hands[&door].outstanding[0].id.clone();
            world.replied::<Receive>(&Replying {
                door: door.clone(),
                hand,
                task: one(),
                answer: Some(Reply::Taken),
            });
        }
        Taken::ByAct => {
            world.must("bo", Some(at("bo")), Stated::Take(Taking::Task(one())));
        }
    }
    world.now = Time(5);
    let question = about("bo", "ana", Some(Time(95)));
    world.must("bo", Some(at("bo")), question);
    world.now = Time(50);
    let release = Stated::Release(Releasing::Task(one()));
    world.must("bo", Some(at("bo")), release);
    world.now = Time(111);
    (world, door)
}

/// The tasks in the queue of `door`.
fn queue(world: &World, door: &Id) -> Vec<Id> {
    (world.state.hands.get(door).into_iter())
        .flat_map(|hands| &hands.queue)
        .map(|queued| queued.task.clone())
        .collect()
}

/// An act on a task given back whose question ran out with no pass since does what it says.
///
/// Scenario: bo's door is rung ana's task, which he takes, by the door's reply or by an act of his
/// own; he asks ana about it, to be answered by 95, and gives it back at 50. At 111, with no pass
/// since 0, ana cancels it, amends its deadline to 9,000,000 or sends a message about it, or bo answers
/// it, refuses it, reports it complete or takes it.
///
/// Expected behavior:
/// - the plane records its `unanswered` in the act's step;
/// - the task is closed after the cancel, the answer, the refusal and the completion, and taken
///   after the take, and none of these leaves it in the door's queue;
/// - it waits in the door's queue after the amend, its deadline 9,000,000, and after the message, which
///   has joined it, as the answer's has.
#[test]
fn an_act_on_a_task_whose_question_ran_out_with_no_pass_since_does_what_it_says() {
    let refuse = Refuse {
        task: one(),
        reason: None,
    };
    let report = Report {
        task: one(),
        completion: true,
    };
    let amend = Amend {
        task: one(),
        deadline: Time(9_000_000),
    };
    let acts = [
        ("ana", Stated::Cancel(Canceling::Task(one()))),
        ("bo", Stated::Answer(Answering::Task(one()))),
        ("bo", Stated::Refuse(refuse)),
        ("bo", Stated::Report(report)),
        ("bo", Stated::Take(Taking::Task(one()))),
        ("ana", Stated::Amend(amend)),
        ("ana", about("ana", "bo", None)),
    ];
    let did = |taken| {
        acts.clone().map(|(who, stated)| {
            let (mut world, door) = ran_out(taken);
            let joined = |world: &World| task::history(world.task(&one()).unwrap()).joined.len();
            let before = joined(&world);
            let verdict = world.must(who, Some(at(who)), stated);
            let found = world.task(&one()).unwrap();
            let amended = task::deadline(task::envelope(found)) == Some(Time(9_000_000));
            assert_eq!(verdict.due.len(), 1);
            (
                task::position(found),
                queue(&world, &door).len(),
                (amended, joined(&world) - before),
            )
        })
    };
    let done = [
        (Position::Closed, 0, (false, 0)),
        (Position::Closed, 0, (false, 1)),
        (Position::Closed, 0, (false, 0)),
        (Position::Closed, 0, (false, 0)),
        (Position::Taken, 0, (false, 0)),
        (Position::Waiting, 1, (true, 0)),
        (Position::Waiting, 1, (false, 1)),
    ];

    assert_eq!(did(Taken::AtTheDoor), done);
    assert_eq!(did(Taken::ByAct), done);
}

/// A cancel of such a task leaves the next task at its key to be rung.
///
/// Scenario: as above, bo's door saying `taken`; ana sends bo a second task at 60, which no pass
/// has rung, and cancels the first at 111; the courier passes then, and again.
///
/// Expected behavior:
/// - the first task is closed, and the door's queue holds the second alone;
/// - the pass rings the second, and the one after it has nothing to do.
#[test]
fn a_cancel_of_a_task_whose_question_ran_out_leaves_the_next_at_its_key_to_be_rung() {
    let (mut world, door) = ran_out(Taken::AtTheDoor);
    world.now = Time(60);
    let mut second = send(&at("bo"), Vec::new());
    second.content = Digest("another".to_owned());
    let sent = world.must("ana", Some(at("ana")), Stated::Send(second));
    let second = (sent.facts.iter().find_map(task::of)).map(|found| task::id(found).clone());
    world.now = Time(111);
    let cancel = Stated::Cancel(Canceling::Task(one()));
    world.must("ana", Some(at("ana")), cancel);
    let queued = queue(&world, &door);
    world.react().expect("a pass");
    let rung: Vec<Id> = (world.state.hands[&door].outstanding.iter())
        .map(|hand| hand.task.clone())
        .collect();
    let quiet = world.react().expect("a pass").due.is_empty();

    let first = world.task(&one()).map(task::position);
    assert_eq!(first, Some(Position::Closed));
    let second = Vec::from_iter(second);
    assert_eq!((queued, rung), (second.clone(), second));
    assert!(quiet);
}

/// A cancel of such a task closes it though no door serves its seat any more.
///
/// Scenario: as above, bo's door saying `taken`; bo ends his registration at 60, so that no door
/// serves `agent/bo`, and ana cancels the task at 111, with no pass since 0.
///
/// Expected behavior:
/// - the plane records its `unanswered` in the cancel's step;
/// - the task is closed.
#[test]
fn a_cancel_of_a_task_whose_question_ran_out_closes_it_though_no_door_serves_its_seat() {
    let (mut world, door) = ran_out(Taken::AtTheDoor);
    world.now = Time(60);
    let end = Stated::Release(Releasing::Hold(Release { hold: door }));
    world.must("bo", Some(at("bo")), end);
    world.now = Time(111);
    let cancel = Stated::Cancel(Canceling::Task(one()));
    let verdict = world.must("ana", Some(at("ana")), cancel);

    assert_eq!(verdict.due.len(), 1);
    let first = world.task(&one()).map(task::position);
    assert_eq!(first, Some(Position::Closed));
}

/// An answer that lands the take of such a task leaves it in no door's queue, where the hand it
/// ends is outstanding.
///
/// Scenario: `desk`, a role of two places; bo and cy both hold `desk/front`, and bo's door is rung
/// ana's task there. cy takes it by an act, asks ana about it at 5, to be answered by 95, and gives
/// it back at 50, bo's hand still outstanding. At 111, with no pass since 0, bo answers it.
///
/// Expected behavior:
/// - the plane records its `unanswered` in the answer's step;
/// - the task is closed, bo's hand is ended, and his door's queue is empty in that same step.
#[test]
fn an_answer_that_takes_a_task_whose_question_ran_out_leaves_it_in_no_door_s_queue() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let front = seat("desk", "front");
    let two = Places {
        lower: 1,
        upper: Some(2),
    };
    let desk = Rule::Role {
        name: name("desk"),
        declaration: Declaration {
            places: Some(two),
            ..declaration()
        },
    };
    world.must("owner", None, Stated::Rule(desk));
    for who in ["bo", "cy"] {
        let take = Take {
            seat: front.clone(),
            incarnation: None,
        };
        world.must(who, None, Stated::Take(Taking::Seat(take)));
    }
    let door = opened(&mut world, &front);
    let sent = Stated::Send(send(&front, Vec::new()));
    world.must("ana", Some(at("ana")), sent);
    world.react().expect("a pass");
    let as_front = Some(front);
    world.must("cy", as_front.clone(), Stated::Take(Taking::Task(one())));
    world.now = Time(5);
    let question = about("cy", "ana", Some(Time(95)));
    world.must("cy", as_front.clone(), question);
    world.now = Time(50);
    let release = Stated::Release(Releasing::Task(one()));
    world.must("cy", as_front.clone(), release);
    let rung = world.state.hands[&door].outstanding.len();
    world.now = Time(111);
    let answer = Stated::Answer(Answering::Task(one()));
    let verdict = world.must("bo", as_front, answer);

    assert_eq!((rung, verdict.due.len()), (1, 1));
    let first = world.task(&one()).map(task::position);
    assert_eq!(first, Some(Position::Closed));
    assert_eq!(world.state.hands[&door].outstanding, []);
    assert_eq!(queue(&world, &door), []);
}
