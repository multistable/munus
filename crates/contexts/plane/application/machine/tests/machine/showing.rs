// SPDX-License-Identifier: Apache-2.0
//! The showing through the machine: a task pulled and shown before it is answered, a tell shown
//! and attended, and a task taken and never shown; each journey's test names the invariants it
//! holds, in the kit's words. What a shown message says, and who reads it, is `content`'s; a send
//! to a selection, `selected`'s; a plan, its answer, its read and its expiry, `planned`'s; and
//! its apply, `applied`'s.

use kernel::project::{Seen, Thing};
use kernel::saying::task::Position;
use kernel::shape::ask::{Heard, Verdict};
use kernel::shape::ledger::{Generation, Id, Name, Revision, Signalled, Time};
use kernel::shape::machine::Referred;
use kernel::shape::task::{By, Ending, Task};
use kernel::shape::turn::{self, Ended, Fetched, Item, Open, Served, Turn};
use munus_machine::{Admission, Failed};

use crate::space::{DAY, World, agent, answer, attend, declare, lines, register, send, take};

mod applied;
mod content;
mod planned;
mod selected;

/// The verdict of an act that landed; a failure names what it came to.
pub fn landed(came: Result<Admission, Failed>) -> Verdict {
    match came {
        Ok(Admission::Landed { verdict, .. }) => *verdict,
        other => panic!("the act did not land: {other:?}"),
    }
}

/// The turn a pull kept; a failure names what it came to.
pub fn pulled(came: Result<Heard, Failed>) -> Turn {
    match came.map(|heard| heard.kept) {
        Ok(Ok(Some(Signalled::Pull { turn, .. }))) => *turn,
        other => panic!("the pull kept no turn: {other:?}"),
    }
}

/// An id.
pub fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The space where `bo` and `ana` each hold a seat of `agent` and `ana` has sent `status?` to
/// `agent/bo`, opening `task-1`; and `bo`'s registration.
pub fn sent(name: &str) -> (World, Id) {
    let mut world = World::new(name, lines());
    landed(world.act("owner", None, declare()));
    let bo = landed(world.act("bo", None, register("bo")));
    landed(world.act("ana", None, register("ana")));
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    let registration = match bo.receipt.map(|receipt| receipt.refers) {
        Some(Referred::One(hold)) => hold,
        other => panic!("the take made no hold: {other:?}"),
    };
    (world, registration)
}

/// The task as `who` reads it, as `agent/<who>`, with its position and its showings in a row.
pub fn read_task(world: &World, who: &str) -> (Task, Position, u32) {
    match world.read(who, agent(who), Thing::Task(id("task-1"))) {
        Ok(Seen::Task {
            task,
            position,
            showings,
            ..
        }) => (task, position, showings),
        other => panic!("the task did not read: {other:?}"),
    }
}

/// The turn `work` of `registration` as `bo` reads it, and whether it is open.
pub fn read_turn(world: &World, registration: &Id) -> (Turn, bool) {
    let thing = Thing::Turn(registration.clone(), Generation(1), Name("work".to_owned()));
    match world.read("bo", agent("bo"), thing) {
        Ok(Seen::Turn { turn, open }) => (turn, open),
        other => panic!("the turn did not read: {other:?}"),
    }
}

/// What `agent/ana`'s head was served, as she reads it.
fn head(world: &World) -> Vec<Served> {
    match world.read("ana", agent("ana"), Thing::Head(agent("ana"))) {
        Ok(Seen::Head(served)) => served,
        other => panic!("the head did not read: {other:?}"),
    }
}

/// An item served to `agent/ana`.
fn to_ana(word: Item, fact: &str) -> Served {
    Served {
        seat: agent("ana"),
        word,
        fact: id(fact),
    }
}

/// The way a closed task ended.
fn ending(task: &Task) -> Option<Ending> {
    match task {
        Task::Closed(closed) => Some(closed.ending),
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
    }
}

/// A task pulled is shown before it is answered, and its ending reaches its sender.
///
/// Holds `shown-before-done` and `endings-reach-the-sender`.
///
/// Scenario: the journey of one message through the machine, on the embedded store in memory:
/// the owner declares `agent`; `bo` and `ana` each take a seat; `ana` sends to `agent/bo`; `bo`
/// takes the task, then pulls it into the turn `work` (§4.6), then answers it (§4.5); then `ana`
/// reads the task and her seat's head (§8.3).
///
/// Expected behavior:
/// - the pull keeps the turn `work`, open, which fetched the task at the revision the pull saw, and
///   takes no revision: the ledger reads as it did before it;
/// - `bo` reads the turn open, as it was kept; the turns that fetched the task are that one: one
///   showing, which counts for the line of showings only once its turn ends, so the task reads 0
///   showings in a row while it is open (§4.5);
/// - the answer lands, and `ana` reads the task closed, ended `completed` by `answer`;
/// - `ana`'s head reads `joined` with the answer's message, then `ending` with the task.
#[test]
fn a_task_pulled_is_shown_before_it_is_answered_and_its_ending_reaches_its_sender() {
    let (mut world, registration) = sent("shown before done");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let before = world.ledger();

    let kept = pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    let after_pull = world.ledger();
    let (turn_read, open) = read_turn(&world, &registration);
    let shown = world.shown("task-1");
    let (_, _, showings) = read_task(&world, "bo");
    landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let (task, position, _) = read_task(&world, "ana");

    let fetched = vec![Fetched {
        task: id("task-1"),
        revision: Revision(5),
        time: Some(Time(0)),
    }];
    let due = Turn::Open(Open {
        name: Name("work".to_owned()),
        registration,
        incarnation: Generation(1),
        opened: kernel::shape::ledger::Time(0),
        fetched,
    });
    assert_eq!(kept, due);
    assert_eq!(after_pull, before);
    assert_eq!((turn_read, open), (due.clone(), true));
    assert_eq!((shown, showings), (vec![due], 0));
    assert_eq!(
        (position, ending(&task)),
        (Position::Closed, Some(Ending::Completed(By::Answer)))
    );
    assert_eq!(
        head(&world),
        [
            to_ana(Item::Joined, "message-2"),
            to_ana(Item::Ending, "task-1")
        ]
    );
}

/// A tell shown and attended completes by attention, the attend ends the turn, and its ending
/// reaches its sender with nothing said back.
///
/// Holds `tells-are-free`, `shown-before-done` and `endings-reach-the-sender`.
///
/// Scenario: `ana` tells `agent/bo` a thing that asks no answer; `bo` takes the task, pulls it
/// into the turn `work`, reports a cursor shown through it, and attends `work` (§4.4, §4.6, §7);
/// then `ana` reads the task and her seat's head.
///
/// Expected behavior:
/// - the attend lands: its entry, then the plane's `end` of the task;
/// - `bo` reads the turn ended by that attend, at its revision, and no longer open;
/// - `ana` reads the task closed, ended `completed` by `attention`;
/// - `ana`'s head reads `ending` with the task alone: nothing was said back.
#[test]
fn a_tell_shown_and_attended_completes_by_attention_and_the_attend_ends_the_turn() {
    let (mut world, registration) = sent("a tell attended");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    world.show("bo", "task-1").unwrap();

    let attended = landed(world.act("bo", Some(agent("bo")), attend("work")));
    let (turn_read, open) = read_turn(&world, &registration);
    let (task, position, _) = read_task(&world, "ana");

    let entries: Vec<String> = attended
        .entries()
        .map(|entry| format!("{:?}", entry.act))
        .collect();
    assert_eq!(entries, ["Attend", "Reaction(End)"]);
    let at = attended.act.as_ref().map(|entry| entry.revision).unwrap();
    let by = match &turn_read {
        Turn::Ended(Ended { by, .. }) => Some(*by),
        Turn::Open(_) => None,
    };
    assert_eq!((by, open), (Some(turn::By::Attend(at)), false));
    assert_eq!(
        (position, ending(&task)),
        (Position::Closed, Some(Ending::Completed(By::Attention)))
    );
    assert_eq!(head(&world), [to_ana(Item::Ending, "task-1")]);
}

/// An attend ends its turn and completes nothing a cursor did not show.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends to `agent/bo`; `bo` takes the task, pulls it into the turn `work`, and
/// attends `work` with no cursor reported (§4.4, §7).
///
/// Expected behavior:
/// - the attend lands, with its entry alone;
/// - `bo` reads the turn ended, no longer open;
/// - the task is still `bo`'s, taken: no cursor showed it, so attention did not complete it, and
///   the turn that finished counts no showing against it (§4.5).
#[test]
fn an_attend_ends_its_turn_and_completes_nothing_a_cursor_did_not_show() {
    let (mut world, registration) = sent("attended unshown");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));

    let attended = landed(world.act("bo", Some(agent("bo")), attend("work")));
    let (turn_read, open) = read_turn(&world, &registration);
    let (_, position, showings) = read_task(&world, "bo");

    assert_eq!(attended.entries().count(), 1);
    assert!(matches!(turn_read, Turn::Ended(_)), "{turn_read:?}");
    assert!(!open);
    assert_eq!((position, showings), (Position::Taken, 0));
}

/// A task taken and never shown is not delivered: it expires at its deadline, and its sender is
/// told.
///
/// Holds `shown-before-done` and `endings-reach-the-sender`.
///
/// Scenario: `ana` sends to `agent/bo`, whose task's deadline is fourteen days, the default; `bo`
/// takes it and never pulls it, so no turn shows it (§4.4); the clock passes the deadline and the
/// courier passes (§8.2); then `ana` reads the task and her seat's head.
///
/// Expected behavior:
/// - before the deadline, the turns that fetched the task are none;
/// - the courier's pass ends the task `expired`, which `ana` reads;
/// - `ana`'s head reads `ending` with the task.
#[test]
fn a_task_taken_and_never_shown_expires_at_its_deadline_and_its_sender_is_told() {
    let (mut world, _) = sent("taken unshown");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let shown = world.shown("task-1");

    world.at(14 * DAY);
    let passed = world.react();
    let (task, position, _) = read_task(&world, "ana");

    assert_eq!(shown, Vec::new());
    assert!(passed.is_ok(), "{passed:?}");
    assert_eq!(
        (position, ending(&task)),
        (Position::Closed, Some(Ending::Expired))
    );
    assert_eq!(head(&world), [to_ana(Item::Ending, "task-1")]);
}

/// A turn that runs out its hour with no `attend` counts as one showing in a row, and a pull made
/// again in it counts nothing more.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task; `bo` pulls it into the turn
/// `work`, and pulls it again in the same turn; the clock passes the turn's hour, an hour from its
/// first pull, with no `attend` (§4.5, §4.6).
///
/// Expected behavior:
/// - while the turn is open the task reads 0 showings in a row: an open turn counts nothing;
/// - once the hour has passed it reads 1: the turn ended unfinished, and it fetched the task once.
#[test]
fn a_turn_that_runs_out_its_hour_unattended_counts_one_showing() {
    let (mut world, _) = sent("an hour unattended");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));

    let (_, _, while_open) = read_task(&world, "bo");
    world.at(3_600);
    let (_, _, after_the_hour) = read_task(&world, "bo");

    assert_eq!((while_open, after_the_hour), (0, 1));
}
