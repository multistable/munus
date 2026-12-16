// SPDX-License-Identifier: Apache-2.0
//! Spelling 3, read under this build: the bytes written before a task kept the wake decided for
//! it, pinned beside the test as they were, read back as the values they were written from.

use kernel::saying::task;
use kernel::shape::ledger::Fact;
use kernel::shape::task::Task;
use munus_machine::spell;

use super::fourth::before_five;
use super::values::{keys, tasks};

/// Spelling 3's pinned bytes read under this build as what they were written from: each task with
/// no wake decided; and each other value as spelling 4 writes it, which spelling 3 wrote alike but
/// for its number.
///
/// Scenario: every line of `spell/spelling-3.txt`, the round trip's values as spelling 3 wrote
/// them, before a task kept its wake; beside `spell/spelling-4.txt`, the same values as spelling 4
/// wrote them.
///
/// Expected behavior:
/// - each of the eight tasks reads back with no wake, no note of what it read as and its question
///   at no place, and is the task of the round trip once given its wake, its notes and its pause;
/// - each other line is the line of spelling 4 for the same value, its number aside, and reads.
#[test]
fn spelling_three_s_pinned_bytes_read_as_what_they_were_written_from() {
    let third: Vec<&str> = include_str!("spelling-3.txt").lines().collect();
    let fourth: Vec<&str> = include_str!("spelling-4.txt").lines().collect();
    let written = tasks();
    let mut read = Vec::new();
    let mut others = Vec::new();

    for (line, now) in third.iter().zip(&fourth) {
        if line.starts_with("{\"spelling\":3,\"task\":") {
            match spell::read_fact(line.as_bytes()) {
                Ok(Fact::Task(found)) => read.push(found),
                other => panic!("a task of spelling 3 read as {other:?}"),
            }
        } else {
            others.push((line.replacen("\"spelling\":3,", "\"spelling\":4,", 1), *now));
        }
    }

    assert_eq!(read.len(), written.len());
    for (found, then) in read.iter().zip(&written) {
        assert_eq!(task::history(found).wakes, []);
        assert_eq!(task::history(found).positions, []);
        assert_eq!(task::history(found).pause, before_five(then));
        let mut given = found.clone();
        task::parts_mut(&mut given).1.wakes = task::history(then).wakes.clone();
        task::parts_mut(&mut given).1.positions = task::history(then).positions.clone();
        task::parts_mut(&mut given).1.pause = task::history(then).pause;
        assert_eq!(&given, then);
    }
    for (line, now) in &others {
        assert_eq!(line, now);
    }
}

/// A store written in spelling 3 holding a waiting task opens under this build, and the task's
/// history reads back as it was written, with no wake decided and no question counted unanswered,
/// which no task of spelling 3 had.
///
/// Scenario: the waiting task of `spell/spelling-3.txt`, as a store of spelling 3 holds it, read
/// as the machine reads a fact from its store; and the same task written again by this build.
///
/// Expected behavior:
/// - it reads as a waiting task whose history is the one it was written with, field by field, no
///   wake, no note of what it read as, and its question at no place;
/// - written again, it is spelled in spelling 6 and reads back the same.
#[test]
fn a_waiting_task_of_a_spelling_three_store_reads_under_this_build_with_its_history_unchanged() {
    let line = include_str!("spelling-3.txt")
        .lines()
        .find(|line| line.starts_with("{\"spelling\":3,\"task\":{\"Waiting\":"))
        .unwrap_or_default();
    let written = tasks()
        .into_iter()
        .find(|then| matches!(then, Task::Waiting(_)));

    let read = spell::read_fact(line.as_bytes());
    let Ok(Fact::Task(found @ Task::Waiting(_))) = &read else {
        panic!("the waiting task of spelling 3 read as {read:?}");
    };
    let mut was = written.as_ref().map(|then| task::history(then).clone());
    if let (Some(history), Some(then)) = (was.as_mut(), &written) {
        history.wakes = Vec::new();
        history.positions = Vec::new();
        history.pause = before_five(then);
    }
    let again = spell::fact(&Fact::Task(found.clone()), keys()).map(|fact| {
        let back = spell::read_fact(&fact.written);
        (fact.written, back)
    });

    assert_eq!(Some(task::history(found).clone()), was);
    let Ok((bytes, back)) = again else {
        panic!("the task read was not spelled again");
    };
    assert!(bytes.starts_with(b"{\"spelling\":6,\"task\":{\"Waiting\":"));
    assert_eq!(back, Ok(Fact::Task(found.clone())));
}
