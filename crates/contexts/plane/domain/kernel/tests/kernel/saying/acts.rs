// SPDX-License-Identifier: Apache-2.0
//! The acts on a task, decided by admission over a space that answers from its own state (§4.4,
//! §4.5, §7, §8.1): each in what it records, and each refusal and check not built in turn; one
//! copy each, in `copies`; and a line and its set, in `sets`.

mod copies;
pub mod sets;

use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Missing, NotBuilt};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Fact, Id, Meter, Name};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::parties::{Author, Capacity};
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::task::{By, Custodian, Ending, Reason, Task};
use munus_kernel::shape::turn::Item;

use crate::saying::world::{Came, World};
use crate::talk::{name, principal, seat};

/// The agents of each space here; ana and bo also hold `review/space`.
pub const AGENTS: [&str; 4] = ["ana", "bo", "cy", "di"];

/// A space in which ana sent `x` to `to`, opening `task-1`.
pub fn sent(to: &Seat) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(to, Vec::new())),
    );
    world
}

/// A send of `x` to `to` with `budget`, under no turn.
pub fn send(to: &Seat, budget: Vec<(Meter, Amount)>) -> Send {
    Send {
        to: Addressed::Seat(to.clone()),
        content: Digest("x".to_owned()),
        deadline: None,
        expires: None,
        budget,
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    }
}

/// The task `task-1`.
pub fn one() -> Id {
    Id("task-1".to_owned())
}

/// What `who` came to, acting as its own agent's seat.
pub fn by(world: &mut World, who: &str, stated: Stated) -> Came {
    world.act(who, Some(seat("agent", who)), stated)
}

/// The refusal of `code`, under no rule, with no values.
pub fn refusal(code: &str) -> Refusal {
    Refusal {
        code: Name(code.to_owned()),
        rule: None,
        values: Values::None,
    }
}

/// The words of each entry a verdict appended: its act, and what it stated bare.
pub fn words(came: &Came) -> Vec<(Act, Vec<Said>)> {
    match came {
        Ok(Ok(verdict)) => verdict
            .entries()
            .map(|entry| (entry.act, entry.declared.said.clone()))
            .collect(),
        Ok(Err(_)) | Err(_) => Vec::new(),
    }
}

/// A name said bare.
pub fn bare(text: &str) -> Said {
    Said::Name(name(text))
}

/// A take of a task moves custody at an agent's seat and takes it on at a seat that parties hold;
/// a take of a task that has ended, that another holds, or by one that holds neither it nor its
/// seat is refused.
///
/// Scenario: ana sends `x` to bo (§4.4, §8.1). bo takes `task-1`; cy then takes it, holding
/// neither it nor its seat; bo takes it again; then bo completes it and bo's take of it, cy's,
/// and di's as a seat it does not attend, follow. Apart, ana sends to `review/space` and bo, which
/// holds it, takes that task as `agent/bo`, and then ana, which holds it too, takes it.
///
/// Expected behavior:
/// - bo's take records a `take` stating `bo`, and the task is `taken` with bo's runtime as its
///   custodian under bo's registration;
/// - cy's take is refused `not_holder`, and bo's second stops as not built;
/// - after the completion, bo's take is refused `closed`, and cy's `not_holder`, whose before what
///   state (§8.1); di as `agent/cy` is refused `not_holder`;
/// - at `review/space`, bo's take is made in the capacity of that seat, and the task is `working`
///   with bo as the custodian at `agent/bo`; ana's is refused `taken`.
#[test]
fn a_take_of_a_task_moves_custody_or_takes_it_on_and_is_refused_where_it_may_not() {
    let mut world = sent(&seat("agent", "bo"));
    let took = by(&mut world, "bo", Stated::Take(Taking::Task(one())));
    assert_eq!(words(&took), [(Act::Take, vec![bare("bo")])]);
    let taken = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&taken), Position::Taken);
    let custody = task::custody(&taken).unwrap();
    assert!(
        matches!(&custody.custodian, Custodian::Runtime(runtime) if runtime.principal == principal("bo"))
    );
    assert_eq!(custody.source, Id("hold-2".to_owned()));
    assert_eq!(
        by(&mut world, "cy", Stated::Take(Taking::Task(one()))),
        Ok(Err(refusal("not_holder")))
    );
    assert!(by(&mut world, "bo", Stated::Take(Taking::Task(one()))).is_err());
    let completion = Stated::Report(Report {
        task: one(),
        completion: true,
    });
    by(&mut world, "bo", completion).unwrap().unwrap();
    assert_eq!(
        by(&mut world, "bo", Stated::Take(Taking::Task(one()))),
        Ok(Err(refusal("closed")))
    );
    assert_eq!(
        by(&mut world, "cy", Stated::Take(Taking::Task(one()))),
        Ok(Err(refusal("not_holder")))
    );
    let stranger = world.act(
        "di",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(one())),
    );
    assert_eq!(stranger, Ok(Err(refusal("not_holder"))));

    let mut world = sent(&seat("review", "space"));
    let took = by(&mut world, "bo", Stated::Take(Taking::Task(one())))
        .unwrap()
        .unwrap();
    let entry = took.act.as_ref().unwrap();
    assert_eq!(
        entry.author,
        Author::Principal {
            principal: principal("bo"),
            seat: seat("agent", "bo"),
            capacity: Some(Capacity::Seat(seat("review", "space"))),
            chain: Vec::new(),
        }
    );
    let working = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&working), Position::Working);
    assert_eq!(
        task::custody(&working).map(|custody| custody.custodian.clone()),
        Some(Custodian::Seat {
            seat: seat("agent", "bo"),
            principal: principal("bo"),
        })
    );
    assert_eq!(
        by(&mut world, "ana", Stated::Take(Taking::Task(one()))),
        Ok(Err(refusal("taken")))
    );
}

/// A report on work takes a task on, landing the take first where nobody holds it, and a
/// completion report completes it, the plane's `end` following and its sender told.
///
/// Scenario: ana sends `x` to bo; bo reports on `task-1` without taking it; then completes it
/// (§4.4, §4.5, §8.4, rule 3). cy, which never held it, completes it late; bo, which held it,
/// completes it late; and cy reports on work on it.
///
/// Expected behavior:
/// - bo's report records `take` stating `bo`, then `report` stating nothing, and the task is
///   `working`, attended;
/// - the completion records `report` stating `report`, then the plane's `end` stating
///   `completed`, the task `closed` by `report`, and ana's head is served its `ending`;
/// - cy's late completion is refused `not_custodian`, and bo's is recorded as `late`;
/// - cy's report on work is refused `not_custodian`.
#[test]
fn a_report_takes_a_task_on_and_a_completion_ends_it() {
    let mut world = sent(&seat("agent", "bo"));
    let report = |completion| {
        Stated::Report(Report {
            task: one(),
            completion,
        })
    };
    let worked = by(&mut world, "bo", report(false));
    assert_eq!(
        words(&worked),
        [(Act::Take, vec![bare("bo")]), (Act::Report, Vec::new())]
    );
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), Position::Working);
    assert!(!task::unattended(&found));
    let done = by(&mut world, "bo", report(true));
    assert_eq!(
        words(&done),
        [
            (Act::Report, vec![bare("report")]),
            (Act::Reaction(Reaction::End), vec![bare("completed")])
        ]
    );
    assert!(matches!(
        world.task(&one()),
        Some(Task::Closed(closed)) if closed.ending == Ending::Completed(By::Report)
    ));
    let served = world
        .state
        .heads
        .get(&seat("agent", "ana"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        served
            .last()
            .map(|served| (served.word, served.fact.clone())),
        Some((Item::Ending, one()))
    );
    assert_eq!(
        by(&mut world, "cy", report(true)),
        Ok(Err(refusal("not_custodian")))
    );
    assert_eq!(
        words(&by(&mut world, "bo", report(true))),
        [(Act::Report, vec![bare("late")])]
    );
    assert_eq!(
        by(&mut world, "cy", report(false)),
        Ok(Err(refusal("not_custodian")))
    );
}

/// An answer joins the task as a message to its sender and completes it; a late answer is
/// recorded by one that held the task, and refused of one that never could.
///
/// Scenario: ana sends `x` to bo; bo answers `task-1` without taking it (§4.3, §4.5); then cy,
/// which never held it nor holds its seat, answers it; then bo answers it again.
///
/// Expected behavior:
/// - bo's answer records `take`, `answer` stating `answer`, and the plane's `end` stating
///   `completed`; the task ends `completed` by `answer`, having joined one message, to ana and
///   about the task, of the kind `answer`;
/// - ana's head is served the message as `joined`, then the task's `ending`;
/// - cy's answer is refused `not_custodian`; bo's second is recorded as `late`.
#[test]
fn an_answer_joins_the_task_and_completes_it() {
    let mut world = sent(&seat("agent", "bo"));
    let answered = by(&mut world, "bo", Stated::Answer(Answering::Task(one())));
    assert_eq!(
        words(&answered),
        [
            (Act::Take, vec![bare("bo")]),
            (Act::Answer, vec![bare("answer")]),
            (Act::Reaction(Reaction::End), vec![bare("completed")])
        ]
    );
    let closed = world.task(&one()).cloned().unwrap();
    assert!(
        matches!(&closed, Task::Closed(closed) if closed.ending == Ending::Completed(By::Answer))
    );
    let joined = task::history(&closed).joined.clone();
    assert_eq!(joined, [Id("message-2".to_owned())]);
    match world.state.facts.get(&joined[0]) {
        Some(Fact::Message(message)) => {
            assert_eq!(
                message.envelope.about.as_ref().map(|about| &about.fact),
                Some(&one())
            );
            assert_eq!(
                message.envelope.kind,
                munus_kernel::shape::envelope::Kind::Message(Some(name("answer")))
            );
            assert_eq!(
                message.to,
                munus_kernel::shape::parties::Party::Seat(seat("agent", "ana"))
            );
        }
        other => panic!("no message: {other:?}"),
    }
    let head: Vec<_> = world
        .state
        .heads
        .get(&seat("agent", "ana"))
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|served| (served.word, served.fact))
        .collect();
    assert_eq!(
        head,
        [
            (Item::Joined, Id("message-2".to_owned())),
            (Item::Ending, one())
        ]
    );
    assert_eq!(
        by(&mut world, "cy", Stated::Answer(Answering::Task(one()))),
        Ok(Err(refusal("not_custodian")))
    );
    assert_eq!(
        words(&by(
            &mut world,
            "bo",
            Stated::Answer(Answering::Task(one()))
        )),
        [(Act::Answer, vec![bare("late")])]
    );
}

/// A refusal ends a task with its reason, landing the take at an agent's seat; at a seat that
/// parties hold only a holder that took the task may refuse it; and a reason of no class is
/// refused.
///
/// Scenario: ana sends to bo and bo refuses with the reason `busy`, then with none (§4.5); then
/// cy refuses it, after it ended. Apart, ana sends to `review/space`, and bo, a holder that has not
/// taken it, refuses it; then bo takes it and refuses it `failed`.
///
/// Expected behavior:
/// - `busy` is refused `reason_class`; with none, bo's refusal records `take` then `refuse`
///   stating `refused`, and the task ends `refused` `declined`;
/// - cy's refusal of the ended task is refused `not_custodian`;
/// - at `review/space`, bo's refusal before its take is refused `not_custodian`, and after it the
///   task ends `refused` `failed`, by the refusal's own entry alone.
#[test]
fn a_refusal_ends_a_task_with_its_reason_by_the_seat_addressed() {
    let mut world = sent(&seat("agent", "bo"));
    let refuse = |reason: Option<&str>| {
        Stated::Refuse(Refuse {
            task: one(),
            reason: reason.map(name),
        })
    };
    assert_eq!(
        by(&mut world, "bo", refuse(Some("busy"))),
        Ok(Err(refusal("reason_class")))
    );
    let ended = by(&mut world, "bo", refuse(None));
    assert_eq!(
        words(&ended),
        [
            (Act::Take, vec![bare("bo")]),
            (Act::Refuse, vec![bare("refused")])
        ]
    );
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed)) if closed.ending == Ending::Refused(Reason::Declined))
    );
    assert_eq!(
        by(&mut world, "cy", refuse(None)),
        Ok(Err(refusal("not_custodian")))
    );

    let mut world = sent(&seat("review", "space"));
    assert_eq!(
        by(&mut world, "bo", refuse(None)),
        Ok(Err(refusal("not_custodian")))
    );
    by(&mut world, "bo", Stated::Take(Taking::Task(one())))
        .unwrap()
        .unwrap();
    let ended = by(&mut world, "bo", refuse(Some("failed")));
    assert_eq!(words(&ended), [(Act::Refuse, vec![bare("refused")])]);
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed)) if closed.ending == Ending::Refused(Reason::Failed))
    );
}

/// An attend ends its turn, completing by attention each task the turn fetched that the cursor
/// shows was shown and the seat has not taken on, and is refused for a turn not pulled or ended.
///
/// Scenario: ana sends `x` and `y` to bo, and bo takes both and reports on `task-2`; bo's turn `u`
/// fetches both, and bo's cursor is shown through its head (§4.6, §7). bo attends `v`, then `u`,
/// then `u` again; cy, at its own seat, attends `u`.
///
/// Expected behavior:
/// - `v` is refused `no_such_turn`;
/// - bo's attend of `u` records `attend` stating `u`, then the plane's `end` of `task-1` alone,
///   which ends `completed` by `attention`; `task-2`, taken on, stays `working`;
/// - the turn ends at the attend's revision, and a second attend of it is refused `no_such_turn`,
///   as is cy's.
#[test]
fn an_attend_completes_what_its_turn_showed_and_the_seat_did_not_take_on() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let bo = seat("agent", "bo");
    for content in ["x", "y"] {
        let mut stated = send(&bo, Vec::new());
        stated.content = Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    let two = Id("task-2".to_owned());
    for id in [one(), two.clone()] {
        by(&mut world, "bo", Stated::Take(Taking::Task(id)))
            .unwrap()
            .unwrap();
    }
    by(
        &mut world,
        "bo",
        Stated::Report(Report {
            task: two.clone(),
            completion: false,
        }),
    )
    .unwrap()
    .unwrap();
    world.pull("bo", &bo, "u", &[&one(), &two]);
    world.shown_through("bo", &bo);
    assert_eq!(
        by(&mut world, "bo", Stated::Attend(name("v"))),
        Ok(Err(refusal("no_such_turn")))
    );
    let attended = by(&mut world, "bo", Stated::Attend(name("u")));
    assert_eq!(
        words(&attended),
        [
            (Act::Attend, vec![bare("u")]),
            (Act::Reaction(Reaction::End), vec![bare("completed")])
        ]
    );
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed)) if closed.ending == Ending::Completed(By::Attention))
    );
    assert_eq!(
        world.task(&two).map(task::position),
        Some(Position::Working)
    );
    assert_eq!(
        by(&mut world, "bo", Stated::Attend(name("u"))),
        Ok(Err(refusal("no_such_turn")))
    );
    assert_eq!(
        by(&mut world, "cy", Stated::Attend(name("u"))),
        Ok(Err(refusal("no_such_turn")))
    );
}

/// An act on a task that does not exist meets a lookup that missed, whose refusal is not built, and
/// stops there as at a check not built.
///
/// Scenario: ana sent bo `task-1`; bo takes `task-9`, which does not exist, twice (§8.1, step 4;
/// §13).
///
/// Expected behavior:
/// - it stops in the words that name what it meets;
/// - the lookup that missed named a task.
#[test]
fn an_act_on_a_task_that_does_not_exist_stops_as_not_built() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    assert_eq!(
        by(
            &mut world,
            "bo",
            Stated::Take(Taking::Task(Id("task-9".to_owned())))
        ),
        Err(NotBuilt("an act on a task that does not exist"))
    );
    assert_eq!(
        world.missed(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id("task-9".to_owned())))
        ),
        Some(Missing::Task)
    );
}
