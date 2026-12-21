// SPDX-License-Identifier: Apache-2.0
//! The machine reads a task as it changes (`Speak::task_changes`): at once where it changed past
//! the revision its reader read it at, else once an entry names it or the hold it is taken under,
//! or once its length passes; never missing a change that lands between its first read and its
//! hold; and as nothing once its reader is no longer shown the task, at once where it stops
//! attending its seat. Once the task has ended, the read still says when its seat took it on.

use std::pin::pin;
use std::task::Poll;

use kernel::acts::{Releasing, Stated};
use kernel::saying::on::Report;
use kernel::saying::send::{Send, Topic};
use kernel::seats::end::Release;
use kernel::shape::ledger::Id;
use kernel::shape::machine::Referred;
use kernel::shape::seats::Seat;
use munus_machine::{Admission, Failed, Speak, TaskWithMessages};
use wire::{Natural, Position, Read};

use super::super::who;
use crate::journey::wait::bells::Bells;
use crate::journey::wait::{Nudged, follows, poll};
use crate::moving::Point;
use crate::showing::landed;
use crate::space::{World, agent, answered, declare, lines, made, principal, register, send, take};

/// Makes an act by `who`, as `seat`, under the id `id`, through `machine`, its content a JSON text.
pub(in crate::journey::spoken) fn act(
    machine: &Nudged,
    who: &str,
    seat: Option<Seat>,
    id: &str,
    stated: Stated,
) -> Result<Admission, Failed> {
    let content = format!("{id:?}");
    answered(machine.admit(
        &principal(who),
        &made(who, seat, id, stated),
        content.as_bytes(),
    ))
}

/// The space where `bo`, `ana` and `cy` each took a seat of `agent`, `ana` sent `status?` and `cy`
/// sent `price?` to `agent/bo`, opening `task-1` and `task-2`, and `bo` took both, all at 0,
/// through a machine that nudges the tests' seam; and the hold `bo` took its seat under.
pub(in crate::journey::spoken) fn taken(name: &str) -> (World, Nudged, Bells, Id) {
    let world = World::new(name, lines());
    let bells = Bells::new(world.clock());
    let machine = world.nudged(bells.clone());
    landed(act(&machine, "owner", None, "declare", declare()));
    let seat = landed(act(&machine, "bo", None, "bo's seat", register("bo")));
    let Some(Referred::One(hold)) = seat.receipt.map(|receipt| receipt.refers) else {
        panic!("bo's take made no hold");
    };
    for (who, act_id, said) in [("ana", "status", "status?"), ("cy", "price", "price?")] {
        landed(act(&machine, who, None, who, register(who)));
        landed(act(
            &machine,
            who,
            Some(agent(who)),
            act_id,
            send(agent("bo"), said),
        ));
    }
    for task in ["task-1", "task-2"] {
        landed(act(&machine, "bo", Some(agent("bo")), task, take(task)));
    }
    (world, machine, bells, hold)
}

/// `by`'s read of the task `task`, as `agent/<by>`.
pub(in crate::journey::spoken) fn read(by: &str, task: &str) -> Read {
    let line = format!(r#"{{"as":{{"seat":"agent/{by}"}},"of":{{"task":"{task}"}}}}"#);
    serde_json::from_str(&line).unwrap()
}

/// What `by` reads of the task `task` with none of the messages that joined it.
pub(in crate::journey::spoken) fn told(machine: &Nudged, by: &str, task: &str) -> TaskWithMessages {
    let told = answered(Speak::task_with_messages(
        machine,
        &who(by),
        &read(by, task),
        0,
    ));
    told.unwrap().unwrap()
}

/// `bo`'s report on `task`, which takes it on.
pub(in crate::journey::spoken) fn report(task: &str) -> Stated {
    Stated::Report(Report {
        task: Id(task.to_owned()),
        completion: false,
    })
}

/// What a task read as last, by the revision of the step and the position.
fn last(found: &TaskWithMessages) -> Option<(u64, Position)> {
    (found.positions.last()).map(|(at, position)| (at.get(), *position))
}

/// What a read as it changes answered at a poll.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// Nothing yet: it is held.
    Held,
    /// That its reader is shown no such task.
    Nothing,
    /// The task.
    Told(Box<TaskWithMessages>),
}

impl Answer {
    /// The task it told, where it told one.
    fn told(self) -> Option<TaskWithMessages> {
        match self {
            Self::Told(found) => Some(*found),
            Self::Held | Self::Nothing => None,
        }
    }
}

/// What a read as it changes answered at a poll.
fn answer(polled: Poll<Result<Option<TaskWithMessages>, Failed>>) -> Answer {
    match polled {
        Poll::Pending => Answer::Held,
        Poll::Ready(answered) => {
            (answered.unwrap()).map_or(Answer::Nothing, |found| Answer::Told(Box::new(found)))
        }
    }
}

/// A read as it changes is held while the task stays as its reader read it, and answered the
/// change once a step changes what it reads as, or a message joins it.
///
/// Scenario: `ana` reads `task-1`, which `bo` took, then reads it as it changes past that read,
/// for 60 seconds, the follower polled after each step; `bo` reports on it, taking it on. `ana`
/// reads it as it changes past that answer; `ana` says `more?` about it to `agent/bo`.
///
/// Expected behavior:
/// - the first read is held after it begins, and answered after the report: `task-1` working,
///   noted at the report's revision, past the revision of `ana`'s read;
/// - the second is held after it begins, and answered after `ana`'s message, with that message
///   among those read, said at the revision the message's step ends at, the last of the ledger.
#[test]
fn a_read_as_a_task_changes_is_answered_its_next_change_and_held_until_then() {
    let (world, machine, bells, _) = taken("changes");
    let mut follower = pin!(munus_machine::follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let first = told(&machine, "ana", "task-1");
    let (ana, of) = (who("ana"), read("ana", "task-1"));

    let mut reading = pin!(machine.task_changes(&ana, &of, (0, first.at.clone(), 60)));
    let begun = answer(poll(reading.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "report",
        report("task-1"),
    ));
    follows(follower.as_mut());
    let reported = answer(poll(reading.as_mut())).told().unwrap();
    let reported_at = world.ledger().last().map(|entry| entry.revision.0);

    let mut again = pin!(machine.task_changes(&ana, &of, (0, reported.at.clone(), 60)));
    let held = answer(poll(again.as_mut()));
    let Stated::Send(more) = send(agent("bo"), "more?") else {
        panic!("a send");
    };
    let more = Stated::Send(Send {
        about: Some(Topic::Task(Id("task-1".to_owned()))),
        ..more
    });
    landed(act(&machine, "ana", Some(agent("ana")), "more", more));
    follows(follower.as_mut());
    let joined = answer(poll(again.as_mut())).told().unwrap();
    let joined_at = world
        .ledger()
        .last()
        .map(|entry| Natural::from(entry.revision.0));

    assert_eq!(begun, Answer::Held);
    assert_eq!(
        last(&reported),
        reported_at.map(|at| (at, Position::Working))
    );
    assert!(reported_at > Some(first.at.get()));
    assert_eq!(held, Answer::Held);
    let said = joined
        .messages
        .last()
        .and_then(|message| message.id.clone());
    assert_eq!(joined.task.joined_messages.len(), 1);
    assert_eq!(said.as_ref(), joined.task.joined_messages.first());
    assert_eq!(
        said.and_then(|id| joined.said_at.get(&id).cloned()),
        joined_at
    );
}

/// A change that lands between the first read of a read as it changes and its hold by the follower
/// is answered at once, with no follower to wake it.
///
/// Scenario: `ana` reads `task-1`, which `bo` took. No follower runs. Armed just before the read's
/// third read of the store's time, the one after its first read of the task and before its hold,
/// another writer lands `bo`'s report on `task-1`; `ana` reads it as it changes past her read, for
/// 60 seconds.
///
/// Expected behavior:
/// - the report landed;
/// - the read is answered at its first poll: `task-1` working, noted at the report's revision.
#[test]
fn a_change_between_the_first_read_and_the_hold_is_answered_at_once() {
    let (world, machine, _bells, _) = taken("changes between");
    let first = told(&machine, "ana", "task-1");
    let writer = world.another();
    machine.store().arm(Point::Time(2), move || {
        let came = answered(writer.admit(
            &principal("bo"),
            &made("bo", Some(agent("bo")), "report", report("task-1")),
            b"",
        ));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    });

    let (ana, of) = (who("ana"), read("ana", "task-1"));
    let mut reading = pin!(machine.task_changes(&ana, &of, (0, first.at, 60)));
    let polled = answer(poll(reading.as_mut()));

    let reported_at = (world.ledger().iter())
        .find(|entry| entry.id.0 == "report")
        .map(|entry| entry.revision.0);
    assert!(reported_at.is_some(), "the report did not land");
    assert_eq!(
        polled.told().as_ref().and_then(last),
        reported_at.map(|at| (at, Position::Working))
    );
}

/// The end of a hold that gives back two tasks wakes the read as it changes of each, and each is
/// answered its own task back with the plane; and its holder, who no longer attends the seat it
/// read as, is answered nothing.
///
/// Scenario: `ana` reads `task-1` and `cy` reads `task-2`, both of which `bo` took under the hold
/// of his seat, then each reads its task as it changes, for 60 seconds, and so does `bo` `task-1`,
/// the follower polled after each step; `bo` releases the hold of his seat (§3.3, rule 5).
///
/// Expected behavior:
/// - each is held after it begins;
/// - after the release, `ana`'s is answered `task-1` waiting and `cy`'s `task-2` waiting, each
///   noted at the release's revision, the last of the ledger;
/// - `bo`'s is answered nothing.
#[test]
fn a_hold_s_end_wakes_the_read_of_each_task_it_gives_back() {
    let (world, machine, bells, hold) = taken("changes returned");
    let mut follower = pin!(munus_machine::follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let reads = [("ana", "task-1"), ("cy", "task-2"), ("bo", "task-1")]
        .map(|(by, task)| (who(by), read(by, task), told(&machine, by, task).at));
    let [ana, cy, bo] = &reads;
    let mut ana_s = pin!(machine.task_changes(&ana.0, &ana.1, (0, ana.2.clone(), 60)));
    let mut cy_s = pin!(machine.task_changes(&cy.0, &cy.1, (0, cy.2.clone(), 60)));
    let mut bo_s = pin!(machine.task_changes(&bo.0, &bo.1, (0, bo.2.clone(), 60)));

    let begun = [
        answer(poll(ana_s.as_mut())) == Answer::Held,
        answer(poll(cy_s.as_mut())) == Answer::Held,
        answer(poll(bo_s.as_mut())) == Answer::Held,
    ];
    let release = Stated::Release(Releasing::Hold(Release { hold }));
    landed(act(&machine, "bo", Some(agent("bo")), "leave", release));
    follows(follower.as_mut());
    let released_at = world.ledger().last().map(|entry| entry.revision.0);
    let ana_s = answer(poll(ana_s.as_mut())).told();
    let cy_s = answer(poll(cy_s.as_mut())).told();
    let bo_s = answer(poll(bo_s.as_mut()));

    assert_eq!(begun, [true; 3]);
    let back = released_at.map(|at| (at, Position::Waiting));
    assert_eq!(ana_s.as_ref().and_then(last), back);
    assert_eq!(cy_s.as_ref().and_then(last), back);
    assert_eq!(
        (
            ana_s.map(|told| told.task.message),
            cy_s.map(|told| told.task.message)
        ),
        (
            Some(wire::Text::new("message-1").ok()),
            Some(wire::Text::new("message-2").ok())
        )
    );
    assert_eq!(bo_s, Answer::Nothing);
}

/// A read as it changes of a task that does not change is answered the task as it stands once its
/// length passes, and not before.
///
/// Scenario: `ana` reads `task-1`, which `bo` took, then reads it as it changes for 30 seconds; the
/// clock moves to 30, then to 31, the follower polled after each.
///
/// Expected behavior:
/// - it is held at 30;
/// - at 31 it is answered `task-1` as `ana` first read it, at the same revision.
#[test]
fn a_read_as_a_task_changes_is_answered_it_unchanged_once_its_length_passes() {
    let (world, machine, bells, _) = taken("changes length");
    let mut follower = pin!(munus_machine::follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let first = told(&machine, "ana", "task-1");
    let (ana, of) = (who("ana"), read("ana", "task-1"));

    let mut reading = pin!(machine.task_changes(&ana, &of, (0, first.at.clone(), 30)));
    let begun = answer(poll(reading.as_mut()));
    world.at(30);
    follows(follower.as_mut());
    let at_30 = answer(poll(reading.as_mut()));
    world.at(31);
    follows(follower.as_mut());
    let at_31 = answer(poll(reading.as_mut())).told();

    assert_eq!((begun, at_30), (Answer::Held, Answer::Held));
    assert_eq!(at_31, Some(first));
}

/// A reader that stops attending the seat it reads as is answered nothing at once, as a read would
/// then be, though the task does not change.
///
/// Scenario: `ana` reads `task-1`, which `bo` took, then reads it as it changes for 60 seconds, the
/// follower polled after each step; `ana` releases the hold of her own seat (§3.3, §8.3).
///
/// Expected behavior:
/// - it is held after it begins, and answered nothing after the release.
#[test]
fn a_reader_that_stops_attending_its_seat_is_answered_nothing_at_once() {
    let (world, machine, bells, _) = taken("changes unseated");
    let mut follower = pin!(munus_machine::follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let first = told(&machine, "ana", "task-1");
    let hold = (world.ledger().iter())
        .find(|entry| entry.id.0 == "ana")
        .and_then(|entry| entry.effects.first())
        .map(|effect| effect.fact.clone())
        .unwrap();
    let (ana, of) = (who("ana"), read("ana", "task-1"));

    let mut reading = pin!(machine.task_changes(&ana, &of, (0, first.at, 60)));
    let begun = answer(poll(reading.as_mut()));
    let release = Stated::Release(Releasing::Hold(Release { hold }));
    landed(act(&machine, "ana", Some(agent("ana")), "leave", release));
    follows(follower.as_mut());
    let released = answer(poll(reading.as_mut()));

    assert_eq!((begun, released), (Answer::Held, Answer::Nothing));
}

/// A task's read with its messages, once the task has ended, says when its seat took it on, which
/// the task it shows, ended, does not: what it read as at work, told after it ended, says since
/// then, as a read while it was at work did.
///
/// Scenario: `bo` took `task-1` at 0; at 7 `bo` reports on it, which takes it on; at 9 `bo` reports
/// it complete. `ana`, who sent it, then reads it with its messages.
///
/// Expected behavior:
/// - it reads closed: noted waiting, taken, at work at the first report and closed at the second;
/// - the task the read shows has no `taken_on_at`, and the read says it was taken on at 7.
#[test]
fn a_task_read_once_ended_says_when_its_seat_took_it_on() {
    let (world, machine, _, _) = taken("changes taken on");
    world.at(7);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "report",
        report("task-1"),
    ));
    world.at(9);
    let complete = Stated::Report(Report {
        task: Id("task-1".to_owned()),
        completion: true,
    });
    landed(act(&machine, "bo", Some(agent("bo")), "complete", complete));

    let found = told(&machine, "ana", "task-1");

    let noted: Vec<Position> = (found.positions.iter())
        .map(|(_, position)| *position)
        .collect();
    assert_eq!(
        noted,
        [
            Position::Waiting,
            Position::Taken,
            Position::Working,
            Position::Closed
        ]
    );
    assert_eq!(found.task.taken_on_at, None);
    assert_eq!(found.taken_on, Some(Natural::from(7)));
}
