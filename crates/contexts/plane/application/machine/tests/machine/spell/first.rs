// SPDX-License-Identifier: Apache-2.0
//! Spelling 1, read under this build: the bytes the releases up to `0.1.0-alpha.2` wrote, pinned
//! beside the test as they were, read back as the values they were written from.

use kernel::saying::task;
use kernel::shape::ledger::Fact;
use kernel::shape::task::{Handing, Task};
use munus_machine::spell;

use super::fourth::before_five;
use super::values::tasks;

/// Spelling 1's pinned bytes read under this build as what they were written from: each task with
/// no hand counted, due or taken, nothing said kept and, closed, no set-aside time; and each other
/// value as spelling 2 wrote it, which spelling 1 wrote alike but for its number.
///
/// Scenario: every line of `spell/spelling-1.txt`, the round trip's values as spelling 1 wrote
/// them, before a task held its hands at doors; beside `spell/spelling-2.txt`, the same values as
/// spelling 2 wrote them.
///
/// Expected behavior:
/// - each of the eight tasks reads back with no hands, nothing said, no set-aside time and no note
///   of what it read as, and is the task of the round trip once given its own;
/// - each other line is the line of spelling 2 for the same value, its number aside, and reads.
#[test]
fn spelling_one_s_pinned_bytes_read_as_what_they_were_written_from() {
    let first: Vec<&str> = include_str!("spelling-1.txt").lines().collect();
    let second: Vec<&str> = include_str!("spelling-2.txt").lines().collect();
    let written = tasks();
    let mut read = Vec::new();
    let mut others = Vec::new();

    for (line, then) in first.iter().zip(&second) {
        if line.starts_with("{\"spelling\":1,\"task\":") {
            match spell::read_fact(line.as_bytes()) {
                Ok(Fact::Task(found)) => read.push(found),
                other => panic!("a task of spelling 1 read as {other:?}"),
            }
        } else {
            others.push((
                line.replacen("\"spelling\":1,", "\"spelling\":2,", 1),
                *then,
            ));
        }
    }

    assert_eq!(read.len(), written.len());
    for (found, then) in read.iter().zip(&written) {
        assert_eq!(task::history(found).hands, Handing::default());
        assert_eq!(task::history(found).said, None);
        assert_eq!(task::history(found).wakes, []);
        assert_eq!(task::history(found).positions, []);
        assert_eq!(task::history(found).pause, before_five(then));
        let mut given = found.clone();
        task::parts_mut(&mut given).1.hands = task::history(then).hands.clone();
        task::parts_mut(&mut given).1.said = task::history(then).said.clone();
        task::parts_mut(&mut given).1.wakes = task::history(then).wakes.clone();
        task::parts_mut(&mut given).1.positions = task::history(then).positions.clone();
        task::parts_mut(&mut given).1.pause = task::history(then).pause;
        if let (Task::Closed(closed), Task::Closed(was)) = (&mut given, then) {
            assert_eq!(closed.aside, None);
            closed.aside = was.aside;
        }
        assert_eq!(&given, then);
    }
    for (line, then) in &others {
        assert_eq!(line, then);
    }
    let facts = first.iter().filter(|line| {
        ["\"role\":", "\"hold\":", "\"message\":"]
            .iter()
            .any(|kind| line.starts_with(&format!("{{\"spelling\":1,{kind}")))
    });
    assert!(facts.clone().count() > 0);
    for line in facts {
        assert!(spell::read_fact(line.as_bytes()).is_ok(), "{line}");
    }
}
