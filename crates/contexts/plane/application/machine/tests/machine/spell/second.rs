// SPDX-License-Identifier: Apache-2.0
//! Spelling 2, read under this build: the bytes written before a task kept what its message said
//! and a door its queue, pinned beside the test as they were, read back as the values they were
//! written from.

use kernel::saying::task;
use kernel::shape::ledger::Fact;
use munus_machine::spell;

use super::fourth::before_five;
use super::values::tasks;

/// Spelling 2's pinned bytes read under this build as what they were written from: each task with
/// nothing said kept, so that its keys read its message as before; and each other value as
/// spelling 3 writes it, which spelling 2 wrote alike but for its number.
///
/// Scenario: every line of `spell/spelling-2.txt`, the round trip's values as spelling 2 wrote
/// them, before a task kept what its message said; beside `spell/spelling-3.txt`, the same values
/// as this build writes them.
///
/// Expected behavior:
/// - each of the eight tasks reads back with nothing said and no note of what it read as, and is the
///   task of the round trip once given what it said and its notes;
/// - each other line is the line of spelling 3 for the same value, its number aside, and reads.
#[test]
fn spelling_two_s_pinned_bytes_read_as_what_they_were_written_from() {
    let second: Vec<&str> = include_str!("spelling-2.txt").lines().collect();
    let third: Vec<&str> = include_str!("spelling-3.txt").lines().collect();
    let written = tasks();
    let mut read = Vec::new();
    let mut others = Vec::new();

    for (line, now) in second.iter().zip(&third) {
        if line.starts_with("{\"spelling\":2,\"task\":") {
            match spell::read_fact(line.as_bytes()) {
                Ok(Fact::Task(found)) => read.push(found),
                other => panic!("a task of spelling 2 read as {other:?}"),
            }
        } else {
            others.push((line.replacen("\"spelling\":2,", "\"spelling\":3,", 1), *now));
        }
    }

    assert_eq!(read.len(), written.len());
    for (found, then) in read.iter().zip(&written) {
        assert_eq!(task::history(found).said, None);
        assert_eq!(task::history(found).wakes, []);
        assert_eq!(task::history(found).positions, []);
        assert_eq!(task::history(found).pause, before_five(then));
        let mut given = found.clone();
        task::parts_mut(&mut given).1.said = task::history(then).said.clone();
        task::parts_mut(&mut given).1.wakes = task::history(then).wakes.clone();
        task::parts_mut(&mut given).1.positions = task::history(then).positions.clone();
        task::parts_mut(&mut given).1.pause = task::history(then).pause;
        assert_eq!(&given, then);
    }
    for (line, now) in &others {
        assert_eq!(line, now);
    }
}
