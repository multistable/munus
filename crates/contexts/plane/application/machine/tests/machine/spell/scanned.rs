// SPDX-License-Identifier: Apache-2.0
//! A task, a message and an entry as a scan reads them (`spell::scanned`, `scanned_message`,
//! `scanned_entry`): the same fields the whole readers give, for every one of every spelling's file
//! of values and every case the values write; and a field the current spelling gains is refused
//! until the scan names it.

use kernel::saying::task;
use kernel::shape::ledger::Fact;
use munus_machine::spell::{self, Unread};

use super::values::{entries, keys, message, tasks};

/// Each spelling's file of values, one value a line.
const FILES: [&str; 6] = [
    include_str!("spelling-1.txt"),
    include_str!("spelling-2.txt"),
    include_str!("spelling-3.txt"),
    include_str!("spelling-4.txt"),
    include_str!("spelling-5.txt"),
    include_str!("spelling-6.txt"),
];

/// A scan reads of each task what the whole reader gives of it, in every spelling.
///
/// Scenario: every task of every spelling's file of values, and each case of a task the values
/// write in the current spelling.
///
/// Expected behavior:
/// - each is read by the scan as the fields of the task the whole reader reads, the same;
/// - every other value reads as no task.
#[test]
fn a_scan_reads_of_each_task_what_the_whole_reader_gives() {
    let mut lines: Vec<Vec<u8>> = (FILES.iter().flat_map(|file| file.lines()))
        .map(|line| line.as_bytes().to_vec())
        .collect();
    let written = (tasks().into_iter()).map(|found| spell::fact(&Fact::Task(found), keys()));
    lines.extend(written.map(|written| written.unwrap().written));
    let mut read = 0;

    for line in &lines {
        let whole = spell::read_fact(line).ok();
        let due = whole.as_ref().and_then(task::of).map(spell::of_task);
        let scanned = spell::scanned(line);
        if due.is_some() {
            read += 1;
        }
        match scanned {
            Ok(scanned) => assert_eq!(scanned, due, "{}", String::from_utf8_lossy(line)),
            Err(Unread(what)) => assert!(due.is_none(), "{what}"),
        }
    }
    assert!(read >= 10, "{read}");
}

/// A scan reads of each message and each entry what the whole readers give of it, in every
/// spelling.
///
/// Scenario: every message and every entry of every spelling's file of values, and the message and
/// the entries the values write in the current spelling.
///
/// Expected behavior:
/// - each message is read by the scan as the fields of the whole message, the same;
/// - each entry is read by the scan as the fields of the whole entry, the same.
#[test]
fn a_scan_reads_of_each_message_and_entry_what_the_whole_reader_gives() {
    let mut lines: Vec<Vec<u8>> = (FILES.iter().flat_map(|file| file.lines()))
        .map(|line| line.as_bytes().to_vec())
        .collect();
    lines.push(
        spell::fact(&Fact::Message(message()), keys())
            .unwrap()
            .written,
    );
    lines.extend(entries().iter().map(spell::entry));
    let (mut messages, mut read_entries) = (0, 0);

    for line in &lines {
        let shown = String::from_utf8_lossy(line);
        if spell::kind(line) == Some("message") {
            let Ok(Fact::Message(whole)) = spell::read_fact(line) else {
                panic!("{shown}");
            };
            assert_eq!(
                spell::scanned_message(line),
                Ok(Some(spell::of_message(&whole))),
                "{shown}"
            );
            messages += 1;
        }
        if spell::kind(line) == Some("entry") {
            let whole = spell::read_entry(line).unwrap();
            assert_eq!(
                spell::scanned_entry(line),
                Ok(spell::of_entry(&whole)),
                "{shown}"
            );
            read_entries += 1;
        }
    }
    assert!(
        messages >= 2 && read_entries >= 2,
        "{messages} {read_entries}"
    );
}

/// A task of the current spelling with a field the scan does not name is refused by it, so that a
/// field the spelling's task gains is weighed here before a scan reads it.
///
/// Scenario: a task of the current spelling, with a field more on the task, on its history, on its
/// envelope and on its pause; a message with one more on its envelope's source; an entry with one
/// more on what it declared.
///
/// Expected behavior:
/// - each is refused by its scan, naming the field.
#[test]
fn a_field_the_scan_does_not_name_is_refused() {
    let found = tasks().into_iter().next().unwrap();
    let written = spell::fact(&Fact::Task(found), keys()).unwrap().written;
    let line = String::from_utf8(written).unwrap();
    let places = [
        "\"history\":{",
        "\"envelope\":{",
        "\"pause\":{",
        "\"message\":\"",
    ];

    for place in places {
        let grown = line.replacen(place, &format!("\"grown\":1,{place}"), 1);
        let grown = if place == "\"message\":\"" {
            grown
        } else {
            line.replacen(place, &format!("{place}\"grown\":1,"), 1)
        };
        let refused = spell::scanned(grown.as_bytes());
        assert!(
            matches!(&refused, Err(Unread(what)) if what.contains("grown")),
            "{place}: {refused:?}"
        );
    }
    let said = String::from_utf8(
        spell::fact(&Fact::Message(message()), keys())
            .unwrap()
            .written,
    )
    .unwrap()
    .replacen("\"source\":{", "\"source\":{\"grown\":1,", 1);
    let refused = spell::scanned_message(said.as_bytes());
    assert!(
        matches!(&refused, Err(Unread(what)) if what.contains("grown")),
        "{refused:?}"
    );
    let entry = String::from_utf8(spell::entry(&entries()[0]))
        .unwrap()
        .replacen("\"declared\":{", "\"declared\":{\"grown\":1,", 1);
    let refused = spell::scanned_entry(entry.as_bytes());
    assert!(
        matches!(&refused, Err(Unread(what)) if what.contains("grown")),
        "{refused:?}"
    );
}
