// SPDX-License-Identifier: Apache-2.0
//! Spelling 5, read under this build: the bytes written before a task kept a wake for each arrival
//! on it, pinned beside the test as they were, read back as the values they were written from.

use kernel::saying::task;
use kernel::shape::ledger::Fact;
use kernel::shape::task::{Arrival, Task};
use munus_machine::spell;

use super::values::tasks;

/// Returns the wakes of `then` as a spelling before the sixth is read to have kept them: its send's
/// alone, where it kept one, named by the task, as the one wake that spelling kept.
pub fn before_six(then: &Task) -> Vec<Arrival> {
    task::history(then).wakes.iter().take(1).cloned().collect()
}

/// Spelling 5's pinned bytes read under this build as what they were written from: each task with
/// its one wake the first of its list, named by the task and owed at its seat; and each other value
/// as spelling 6 writes it, which spelling 5 wrote alike but for its number.
///
/// Scenario: every line of `spell/spelling-5.txt`, the round trip's values as the build before this
/// one wrote them; beside `spell/spelling-6.txt`, the same values as this build writes them, a task
/// at work among them keeping the wake a joined message owed besides its send's.
///
/// Expected behavior:
/// - each of the eight tasks reads back with its send's wake alone, as it was, and no note of what
///   it read as, and is the task of the round trip once given its other wakes and its notes;
/// - each other line is the line of spelling 6 for the same value, its number aside.
#[test]
fn spelling_five_s_pinned_bytes_read_as_what_they_were_written_from() {
    let fifth: Vec<&str> = include_str!("spelling-5.txt").lines().collect();
    let sixth: Vec<&str> = include_str!("spelling-6.txt").lines().collect();
    let written = tasks();
    let mut read = Vec::new();
    let mut others = Vec::new();

    for (line, now) in fifth.iter().zip(&sixth) {
        if line.starts_with("{\"spelling\":5,\"task\":") {
            match spell::read_fact(line.as_bytes()) {
                Ok(Fact::Task(found)) => read.push(found),
                other => panic!("a task of spelling 5 read as {other:?}"),
            }
        } else {
            others.push((line.replacen("\"spelling\":5,", "\"spelling\":6,", 1), *now));
        }
    }

    assert_eq!(read.len(), written.len());
    for (found, then) in read.iter().zip(&written) {
        assert_eq!(task::history(found).wakes, before_six(then));
        assert_eq!(task::history(found).positions, []);
        let mut given = found.clone();
        task::parts_mut(&mut given).1.wakes = task::history(then).wakes.clone();
        task::parts_mut(&mut given).1.positions = task::history(then).positions.clone();
        assert_eq!(&given, then);
    }
    for (line, now) in &others {
        assert_eq!(line, now);
    }
}
