// SPDX-License-Identifier: Apache-2.0
//! A task read with its messages (`Speak::task_with_messages`): the task as a read of it shows it, then the
//! message that opened it, its answer and its newest messages, each as a read of it shows it, all
//! at one head; and what that costs the store, which does not grow with the messages; and a pull's
//! showing of its tasks (`Machine::read_shown`), read side by side the same way, but for the turns
//! that fetched each task, which the port reads by one task at a time.

use kernel::acts::Stated;
use kernel::saying::send::Topic;
use kernel::project::Reader;
use kernel::shape::ledger::Id;
use kernel::shape::parties::Credential;
use munus_machine::{Speak, TaskWithMessages};
use wire::{MessageSeen, Read, Seen, TaskSeen};

use super::super::signals::{ANA, BO, RULE};
use super::super::{spoken, who};
use crate::space::{World, agent, answer, answered, lines, made, principal, send, take};

/// A space where, through the wire, the owner declared `agent` and bo and ana registered; then, as
/// kernel acts, each task of `tasks` is opened by ana's send to bo, taken by bo, joined by as many
/// sends about it as its number less two, bo's and ana's in turn, and answered by bo. Every message
/// says a text of its own, as JSON.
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
        said("ana", send(agent("bo"), "opens"));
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
///   the first and the answer alone; all six; and the first and the newest three, for bo.
#[test]
fn a_task_told_is_what_the_reads_of_it_and_of_its_messages_show() {
    let world = world("told", &[6]);

    let each = [("ana", 2), ("ana", 0), ("ana", 100), ("bo", 3)].map(|(by, newest)| {
        (
            told(&world, by, "task-1", newest),
            viewed(&world, by, "task-1", newest),
        )
    });

    for (told, (task, messages)) in each {
        assert_eq!(told, Some(TaskWithMessages { task, messages }));
    }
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
/// each task, of the turns that fetched it: the tasks read side by side at one head, then their
/// messages, their facts, the entries that made them and what they say each in one read.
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
