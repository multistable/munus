// SPDX-License-Identifier: Apache-2.0
//! A task read with its messages (`Speak::task_with_messages`): the task as a read of it shows it,
//! then the message that opened it, its answer and its newest messages, each as a read of it at the
//! task's head shows it, with the name its author gave the conversation; read whole while the space
//! is written to, a write costing one piece of its messages again; and what that costs the store,
//! which grows with the pieces alone; and a pull's showing of its tasks (`Machine::read_shown`),
//! read side by side the same way, but for the turns that fetched each task, which the port reads
//! by one task at a time.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use kernel::acts::{Releasing, Stated};
use kernel::project::Reader;
use kernel::saying::send::Topic;
use kernel::seats::end::Release;
use kernel::shape::act::Act;
use kernel::shape::ledger::{Entry, Id, Name};
use kernel::shape::parties::{Author, Credential};
use munus_machine::{Admission, Speak, TaskWithMessages};
use wire::{MessageSeen, Natural, Position, Read, Seen, TaskSeen, Text};

use super::super::signals::{ANA, BO, RULE};
use super::super::{spoken, who};
use crate::moving::Point;
use crate::space::{World, agent, answer, answered, lines, made, principal, send, take};

/// A space where, through the wire, the owner declared `agent` and bo and ana registered; then, as
/// kernel acts, each task of `tasks` is opened by ana's send to bo, taken by bo, joined by as many
/// sends about it as its number less two, bo's and ana's in turn, and answered by bo. Every message
/// says a text of its own, as JSON, and the send that opens the `n`th names its conversation
/// `talk-<n>`.
fn world(place: &str, tasks: &[usize]) -> World {
    let world = World::new(place, lines());
    for (by, line) in [("owner", RULE), ("bo", BO), ("ana", ANA)] {
        assert!(spoken(&world, by, line).is_ok(), "{line}");
    }
    let mut acts = 0;
    let mut said = |by: &str, stated: Stated| {
        acts += 1;
        let id = format!("act-{acts}");
        let content = format!("\"{by} says {acts}\"");
        let made = made(by, Some(agent(by)), &id, stated);
        let admitted = answered(
            world
                .machine
                .admit(&principal(by), &made, content.as_bytes()),
        );
        assert!(admitted.is_ok(), "{id}: {admitted:?}");
    };
    for (n, messages) in tasks.iter().enumerate() {
        let task = format!("task-{}", n + 1);
        let Stated::Send(mut opens) = send(agent("bo"), "opens") else {
            panic!("a send");
        };
        opens.context = Some(Name(format!("talk-{}", n + 1)));
        said("ana", Stated::Send(opens));
        said("bo", take(&task));
        for k in 0..messages.saturating_sub(2) {
            let (by, to) = if k % 2 == 0 {
                ("bo", "ana")
            } else {
                ("ana", "bo")
            };
            let Stated::Send(mut about) = send(agent(to), "joins") else {
                panic!("a send");
            };
            about.about = Some(Topic::Task(Id(task.clone())));
            said(by, Stated::Send(about));
        }
        said("bo", answer(&task));
    }
    world
}

/// A read by `by` of `thing`, as `agent/<by>`.
fn read(by: &str, thing: &str) -> Read {
    let line = format!(r#"{{"as":{{"seat":"agent/{by}"}},"of":{thing}}}"#);
    serde_json::from_str(&line).unwrap()
}

/// What `by` reads of the task `task` with its newest `newest` messages.
fn told(world: &World, by: &str, task: &str, newest: usize) -> Option<TaskWithMessages> {
    let of = format!(r#"{{"task":"{task}"}}"#);
    answered(Speak::task_with_messages(
        &world.machine,
        &who(by),
        &read(by, &of),
        newest,
    ))
    .unwrap()
}

/// What `by` reads of the task `task`, and of each of its messages, by the one read of each that
/// the wire makes: the task, and the message that opened it, then the newest `newest` of those that
/// joined it, and its answer.
fn viewed(world: &World, by: &str, task: &str, newest: usize) -> (TaskSeen, Vec<MessageSeen>) {
    let seen = |of: String| answered(Speak::viewed(&world.machine, &who(by), &read(by, &of)));
    let Ok(Seen::Task(seen_task)) = seen(format!(r#"{{"task":"{task}"}}"#)) else {
        panic!("{task} is seen");
    };
    let joined = &seen_task.joined_messages;
    let from = joined.len().saturating_sub(newest);
    let ids =
        (seen_task.message.iter()).chain((joined.iter().enumerate()).filter_map(|(n, id)| {
            (n >= from || Some(id) == seen_task.answer.as_ref()).then_some(id)
        }));
    let messages = ids
        .map(|id| match seen(format!(r#"{{"message":"{id}"}}"#)) {
            Ok(Seen::Message(message)) => message,
            other => panic!("{id} reads as {other:?}"),
        })
        .collect();
    (seen_task, messages)
}

/// The revision each of `messages` was said at, by its id: that of the entry of `ledger` its act
/// made, by its author.
fn said_at(ledger: &[Entry], messages: &[MessageSeen]) -> BTreeMap<Text, Natural> {
    (messages.iter())
        .filter_map(|message| {
            let made = (ledger.iter()).find(|entry| {
                let by = match &entry.author {
                    Author::Principal { principal, .. } => Some(principal.0.0.as_str()),
                    Author::Owner(_) | Author::Plane(_) => None,
                };
                Some(entry.id.0.as_str()) == message.act.as_ref().map(Text::as_str)
                    && by == message.principal.as_ref().map(Text::as_str)
            })?;
            Some((message.id.clone()?, Natural::from(made.revision.0)))
        })
        .collect()
}

/// The positions a task noted, and the revisions it noted them at, in order.
fn course(positions: &[(Natural, Position)]) -> (Vec<Position>, Vec<u64>) {
    (positions.iter())
        .map(|(at, position)| (*position, at.get()))
        .unzip()
}

/// Holds that `earlier` and `later`, two reads of one task with its messages, each tell it, and tell
/// the same task and the same messages, the later read at a head no earlier than the first's.
fn alike(earlier: Option<&TaskWithMessages>, later: Option<&TaskWithMessages>) {
    let (Some(earlier), Some(later)) = (earlier, later) else {
        panic!("a read told nothing: {earlier:?} {later:?}");
    };
    assert_eq!(
        (&earlier.task, &earlier.messages),
        (&later.task, &later.messages)
    );
    assert!(
        earlier.at.get() <= later.at.get(),
        "{:?} {:?}",
        earlier.at,
        later.at
    );
}

/// A task read with its messages is what the read of the task and the read of each of them show,
/// the message that opened it first, its answer always, and of those that joined it the newest
/// asked for.
///
/// Scenario: ana opens `task-1` to bo, bo takes it, bo and ana join it with four messages in turn,
/// and bo answers it: six messages, each saying a text of its own. Ana reads the task with its
/// newest two, none, and a hundred; bo with his newest three.
///
/// Expected behavior:
/// - each is the task as its own read shows it, its answer named, and the messages as their own
///   reads show them, with what each says: the first and the newest two, the answer among them;
///   the first and the answer alone; all six; and the first and the newest three, for bo;
/// - all six say their texts in the order they were said, the answer last, which the task names;
/// - the send that opened it is given the name of its conversation, as a read of it gives it, and
///   the messages that joined it, which name none, none;
/// - each read is at the ledger's last revision, says each message's revision, that of the entry
///   its act made, and what the task read as after each step that changed that: waiting, taken,
///   working and closed, the last at the answer, before the plane's `end` that follows it.
#[test]
fn a_task_told_is_what_the_reads_of_it_and_of_its_messages_show() {
    let world = world("told", &[6]);

    let each = [("ana", 2), ("ana", 0), ("ana", 100), ("bo", 3)].map(|(by, newest)| {
        (
            told(&world, by, "task-1", newest),
            viewed(&world, by, "task-1", newest),
        )
    });

    let ledger = world.ledger();
    let at = Natural::from(ledger.last().map_or(0, |entry| entry.revision.0));
    let mut noted = Vec::new();
    for (told, (task, messages)) in each {
        let Some(told) = told else {
            panic!("the task is told");
        };
        let said_at = said_at(&ledger, &messages);
        assert_eq!(said_at.len(), messages.len());
        noted.push(told.positions.clone());
        let at = at.clone();
        let read = (task, messages, at, said_at);
        assert_eq!((told.task, told.messages, told.at, told.said_at), read);
    }
    let (positions, revisions) = course(&noted[0]);
    assert!(noted.iter().all(|each| *each == noted[0]));
    let (waiting, taken, working) = (Position::Waiting, Position::Taken, Position::Working);
    assert_eq!(positions, [waiting, taken, working, Position::Closed]);
    assert!(revisions.windows(2).all(|pair| pair[0] < pair[1]));
    let answered = (ledger.iter().rev())
        .find(|entry| matches!(entry.act, Act::Answer))
        .map(|entry| entry.revision.0);
    assert_eq!(revisions.last(), answered.as_ref());
    assert!(answered < Some(at.get()));
    let all = told(&world, "ana", "task-1", 100).unwrap();
    let said: Vec<String> = (all.messages.iter())
        .map(|message| serde_json::to_string(&message.text).unwrap())
        .collect();
    assert_eq!(
        said,
        [
            "ana says 1",
            "bo says 3",
            "ana says 4",
            "bo says 5",
            "ana says 6",
            "bo says 7"
        ]
        .map(|text| format!("\"{text}\""))
    );
    assert_eq!(
        all.task.answer,
        all.messages.last().and_then(|last| last.id.clone())
    );
    let talks: Vec<Option<String>> = (all.messages.iter())
        .map(|message| {
            message
                .context
                .as_ref()
                .map(|talk| talk.as_str().to_owned())
        })
        .collect();
    let mut expected = vec![None; 6];
    expected[0] = Some("talk-1".to_owned());
    assert_eq!(talks, expected);
}

/// A task its reader may not see, and an id that names nothing, are told as nothing alike.
///
/// Scenario: ana opens `task-1` to bo and bo answers it; cy registers. Cy reads `task-1` with its
/// messages; ana reads `task-9`, which never was.
///
/// Expected behavior:
/// - both are none.
#[test]
fn a_task_not_shown_and_no_task_are_told_as_nothing() {
    let world = world("told-unseen", &[2]);
    let cy = r#"{"id":"c1","act":"take","as":{"seat":"agent/cy"},"declared":["agent/cy"]}"#;
    assert!(spoken(&world, "cy", cy).is_ok());

    let unseen = [
        told(&world, "cy", "task-1", 50),
        told(&world, "ana", "task-9", 50),
    ];

    assert_eq!(unseen, [None, None]);
}

/// A task read with its messages costs the store as many reads, and reads of its time, whatever
/// the number of its messages: its messages are read side by side, in one read of their facts, one
/// of the entries that made them and one of what they say.
///
/// Scenario: ana opens two tasks to bo, the first answered at once, two messages, and the second
/// joined by forty-eight more before its answer, fifty. Ana reads each with its newest hundred,
/// counting the store's reads and reads of its time across each.
///
/// Expected behavior:
/// - the first is told with its two messages and the second with its fifty;
/// - each costs the store the same reads and the same reads of its time.
#[test]
fn a_task_of_fifty_messages_is_told_for_the_reads_of_one_of_two() {
    let world = world("told-cost", &[2, 50]);
    let store = world.machine.store();
    let cost = |task: &str| {
        let (reads, times) = (store.reads(), store.times());
        let told = told(&world, "ana", task, 100).unwrap();
        (
            told.messages.len(),
            store.reads() - reads,
            store.times() - times,
        )
    };

    let (two, fifty) = (cost("task-1"), cost("task-2"));

    assert_eq!((two.0, fifty.0), (2, 50));
    assert_eq!((two.1, two.2), (fifty.1, fifty.2));
}

/// A pull's tasks are shown with their messages for the reads of one task, and one read more for
/// each task, of the turns that fetched it: the tasks read side by side at one head, a piece of
/// at most a hundred, then their messages, their facts, the entries that made them and what they say each in one read.
///
/// Scenario: ana opens six tasks to bo, each answered at once. The tasks a pull shows are read as
/// bo, first `task-1` alone and then the other five, counting the store's reads and reads of its
/// time across each.
///
/// Expected behavior:
/// - one task is shown, then five, each with the message that opened it and what it says;
/// - the five cost the store four reads more than the one, and as many reads of its time.
#[test]
fn a_pull_shows_five_tasks_for_the_reads_of_one_and_their_turns() {
    let world = world("shown-cost", &[2; 6]);
    let store = world.machine.store();
    let reader = Reader {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        capacity: None,
    };
    let cost = |tasks: &[&str]| {
        let (reads, times) = (store.reads(), store.times());
        let ids: Vec<Id> = tasks.iter().map(|task| Id((*task).to_owned())).collect();
        let shown = answered(world.machine.read_shown(&principal("bo"), &reader, &ids)).unwrap();
        let said = shown.iter().all(|one| one.told.is_some());
        (
            shown.len(),
            said,
            store.reads() - reads,
            store.times() - times,
        )
    };

    let one = cost(&["task-1"]);
    let five = cost(&["task-2", "task-3", "task-4", "task-5", "task-6"]);

    assert_eq!((one.0, one.1, five.0, five.1), (1, true, 5, true));
    assert_eq!((one.2 + 4, one.3), (five.2, five.3));
}

/// Twelve messages are told in the order they joined their task, though their ids, as text,
/// sort `message-10` before `message-2`.
///
/// Scenario: ana opens `task-1` to bo, bo takes it, bo and ana join it with ten messages in turn,
/// and bo answers it: twelve messages, each saying a text of its own. Ana reads the task with its
/// newest hundred.
///
/// Expected behavior:
/// - the twelve say their texts in the order they were said: the opening send, then each that
///   joined it, the answer last.
#[test]
fn twelve_messages_are_told_in_the_order_they_joined() {
    let world = world("told-twelve", &[12]);

    let all = told(&world, "ana", "task-1", 100).unwrap();

    let said: Vec<String> = (all.messages.iter())
        .map(|message| serde_json::to_string(&message.text).unwrap())
        .collect();
    let expected: Vec<String> = (std::iter::once(1).chain(3..=13))
        .map(|act| {
            let by = if act == 1 || act % 2 == 0 {
                "ana"
            } else {
                "bo"
            };
            let by = if act == 13 { "bo" } else { by };
            format!("\"{by} says {act}\"")
        })
        .collect();
    assert_eq!(said, expected);
}

/// A task's messages past its first hundred are told in the order they joined it, each piece of a
/// hundred after the one before it and in its own order: as the reads of each message, one at a
/// time in the task's order, give them.
///
/// Scenario: ana opens `task-1` to bo, bo and ana join it with 247 messages in turn, and bo answers
/// it: 250 messages, three pieces, each message saying a text of its own. Ana reads it with all its
/// messages; then reads the task and each of its messages, one read each.
///
/// Expected behavior:
/// - the 250 told are those the reads one at a time give, in the same order: the opening send, each
///   that joined it in turn, and the answer last;
/// - the first says the opening send's text, the hundred-and-first the 100th joined message's, and
///   the last the answer's.
#[test]
fn messages_past_the_first_hundred_are_told_in_the_order_they_joined() {
    let world = world("told-in-order", &[250]);

    let all = told(&world, "ana", "task-1", 1000).unwrap();
    let (_, one_at_a_time) = viewed(&world, "ana", "task-1", 1000);

    assert_eq!(all.messages.len(), 250);
    assert_eq!(all.messages, one_at_a_time);
    let said = |n: usize| serde_json::to_string(&all.messages[n].text).unwrap();
    assert_eq!(
        [said(0), said(100), said(249)],
        [r#""ana says 1""#, r#""ana says 102""#, r#""bo says 251""#].map(str::to_owned)
    );
}

/// The rows a scripted writer lets pass between its writes in the tests that read while the space
/// is written to: more than one piece of a hundred messages reads, and fewer than two hundred and
/// fifty read in one conversation do.
const ROWS_BETWEEN_WRITES: usize = 400;

/// Arms `world`'s store to let another machine land a send of ana's to bo, a task of its own,
/// each time its reads give [`ROWS_BETWEEN_WRITES`] rows: a space written to elsewhere at a
/// steady rate while it is read.
fn written_elsewhere(world: &World) {
    let another = world.another();
    let made = AtomicUsize::new(0);
    world
        .machine
        .store()
        .arm_every(ROWS_BETWEEN_WRITES, move || {
            let n = made.fetch_add(1, Ordering::SeqCst);
            let line = crate::space::made(
                "ana",
                Some(agent("ana")),
                &format!("elsewhere-{n}"),
                send(agent("bo"), &format!("elsewhere {n}")),
            );
            let landed = answered(another.admit(&principal("ana"), &line, b"\"elsewhere\""));
            assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
        });
}

/// A task of 250 messages read while the space is written to elsewhere is told whole, and as it is
/// told once the writes stop: each write makes one piece of its messages again, where in one
/// conversation every try of the whole would meet one.
///
/// Scenario: ana opens `task-1` to bo, bo and ana join it with 247 messages, and bo answers it.
/// Ana reads it with all its messages while another machine lands a send of ana's to bo each time
/// the read's store has given 400 rows; then again once the writes stop.
///
/// Expected behavior:
/// - the read under writes is told, with its 250 messages;
/// - it is what the read once the writes stopped tells, but for the head each was read at;
/// - the space was written to while it was read.
#[test]
fn a_task_of_250_messages_is_told_whole_while_the_space_is_written_to() {
    let world = world("told-written", &[250]);
    let head = world.ledger().len();
    written_elsewhere(&world);

    let during = told(&world, "ana", "task-1", 1000);
    world.machine.store().disarm_every();
    let after = told(&world, "ana", "task-1", 1000);

    assert_eq!(during.as_ref().map(|told| told.messages.len()), Some(250));
    alike(during.as_ref(), after.as_ref());
    assert!(world.ledger().len() > head);
}

/// A read of a task whose reader stops attending its seat while its messages are read is read whole
/// again, and tells what a read after that tells: none of its messages are told to a reader the
/// task is no longer told to.
///
/// Scenario: ana opens `task-1` to bo, bo and ana join it with 247 messages, and bo answers it.
/// While ana reads it with all its messages, once its first piece of messages has been read,
/// another machine lands ana's release of her registration, `hold-2`; then she reads it again.
///
/// Expected behavior:
/// - the read made across the release is what the read after it is.
#[test]
fn a_task_whose_reader_leaves_its_seat_while_it_is_read_is_read_again_whole() {
    let world = world("told-left", &[250]);
    let quiet = {
        let store = world.machine.store();
        let reads = store.reads();
        assert!(told(&world, "ana", "task-1", 1000).is_some());
        store.reads() - reads
    };
    let another = world.another();
    world.machine.store().arm(Point::Read(quiet / 2), move || {
        let release = Stated::Release(Releasing::Hold(Release {
            hold: Id("hold-2".to_owned()),
        }));
        let made = crate::space::made("ana", Some(agent("ana")), "ana leaves", release);
        let landed = answered(another.admit(&principal("ana"), &made, b""));
        assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    });

    let across = answered(Speak::task_with_messages(
        &world.machine,
        &who("ana"),
        &read("ana", r#"{"task":"task-1"}"#),
        1000,
    ));
    let after = answered(Speak::task_with_messages(
        &world.machine,
        &who("ana"),
        &read("ana", r#"{"task":"task-1"}"#),
        1000,
    ));

    assert_eq!(across, after);
}

/// The tasks a pull shows, 150 of them, are read whole while the space is written to elsewhere,
/// each with its message and what it says, as they are read once the writes stop.
///
/// Scenario: ana opens 150 tasks to bo, each answered at once. The tasks a pull shows are read as
/// bo while another machine lands a send of ana's to bo each time the read's store has given 400
/// rows; then again once the writes stop.
///
/// Expected behavior:
/// - the 150 are read under writes, each with what its message says;
/// - they are what the read once the writes stopped gives.
#[test]
fn a_pull_s_150_tasks_are_read_whole_while_the_space_is_written_to() {
    let world = world("shown-written", &[2; 150]);
    let reader = Reader {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        capacity: None,
    };
    let ids: Vec<Id> = (1..=150).map(|n| Id(format!("task-{n}"))).collect();
    written_elsewhere(&world);

    let during = answered(world.machine.read_shown(&principal("bo"), &reader, &ids));
    world.machine.store().disarm_every();
    let after = answered(world.machine.read_shown(&principal("bo"), &reader, &ids));

    let read = during
        .as_ref()
        .map(|shown| (shown.len(), shown.iter().all(|one| one.told.is_some())));
    assert_eq!(read, Ok((150, true)));
    assert_eq!(during, after);
}
