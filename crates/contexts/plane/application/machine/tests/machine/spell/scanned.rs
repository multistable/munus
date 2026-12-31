// SPDX-License-Identifier: Apache-2.0
//! A task, a message and an entry as a scan reads them (`spell::scanned`, `scanned_message`,
//! `scanned_entry`): the same as the whole readers give, for every one of every spelling's file of
//! values, for every combination of what the kernel's rules of position and attendance read, and for
//! rows of each shape the lean read is not sure of, which the whole reader then decides; and a field
//! the current spelling gains makes the lean read unsure, until the scan names it.

use kernel::saying::task;
use kernel::shape::envelope::{End, Label};
use kernel::shape::ledger::{Fact, Time};
use kernel::shape::task::{By, Canceled, Ending, Reason, Task};
use munus_machine::spell::{self, Scanned, Unread};

use super::values::{entries, keys, message, tasks};

/// Each spelling's file of values, one value a line.
const FILES: [&str; 9] = [
    include_str!("spelling-1.txt"),
    include_str!("spelling-2.txt"),
    include_str!("spelling-3.txt"),
    include_str!("spelling-4.txt"),
    include_str!("spelling-5.txt"),
    include_str!("spelling-6.txt"),
    include_str!("spelling-7.txt"),
    include_str!("spelling-8.txt"),
    include_str!("spelling-9.txt"),
];

/// What the whole reader gives of `bytes` as a scan gives it: the task, none for a fact of another
/// kind, or its refusal.
fn whole(bytes: &[u8]) -> Result<Option<Scanned>, Unread> {
    match spell::door::read_row(bytes)? {
        spell::door::Row::Fact(fact) => Ok(task::of(&fact).map(spell::of_task)),
        spell::door::Row::Hands(..) | spell::door::Row::Ended(_) => Ok(None),
    }
}

/// The bytes of `found` in the current spelling.
fn written(found: Task) -> Vec<u8> {
    spell::fact(&Fact::Task(found), keys()).unwrap().written
}

/// A scan reads of each task what the whole reader gives of it, in every spelling, and reads each
/// of the current spelling the lean way.
///
/// Scenario: every value of every spelling's file of values, and each case of a task the values
/// write in the current spelling.
///
/// Expected behavior:
/// - each is read by the scan as the whole reader reads it: the same task, none, or refused alike;
/// - each task of the current spelling is read the lean way, as the whole reader reads it.
#[test]
fn a_scan_reads_of_each_task_what_the_whole_reader_gives() {
    let mut lines: Vec<Vec<u8>> = (FILES.iter().flat_map(|file| file.lines()))
        .map(|line| line.as_bytes().to_vec())
        .collect();
    lines.extend(tasks().into_iter().map(written));
    let mut lean = 0;

    for line in &lines {
        let shown = String::from_utf8_lossy(line);
        assert_eq!(spell::scanned(line), whole(line), "{shown}");
        if let Some(lean_read) = spell::scan_only(line) {
            assert_eq!(Ok(Some(lean_read)), whole(line), "{shown}");
            lean += 1;
        }
    }
    assert!(lean >= 9, "{lean}");
}

/// The values each field the kernel's rules of position and attendance read may take, as the
/// kernel's values: the question open or none, set aside or not, taken on or never, each ending,
/// a deadline or none, a sender or none, messages that joined or none.
fn varied(found: &Task) -> Vec<Task> {
    let endings = [
        Ending::Completed(By::Answer),
        Ending::Completed(By::Report),
        Ending::Completed(By::Attention),
        Ending::Refused(Reason::Declined),
        Ending::Refused(Reason::Failed),
        Ending::Refused(Reason::Gone),
        Ending::Canceled(Canceled::Party),
        Ending::Canceled(Canceled::Close),
        Ending::Expired,
    ];
    let mut all = vec![found.clone()];
    let mut each = |vary: &dyn Fn(&Task) -> Vec<Task>| {
        all = all.iter().flat_map(vary).collect();
    };
    each(&|one| {
        let mut asked = one.clone();
        let mut none = one.clone();
        task::parts_mut(&mut none).1.pause.reply = None;
        let (_, history) = task::parts_mut(&mut asked);
        assert!(
            history.pause.reply.is_some(),
            "the values' task has a question open"
        );
        vec![asked, none]
    });
    each(&|one| match one {
        Task::Waiting(waiting) => [Some(Time(18)), None]
            .into_iter()
            .flat_map(|aside| {
                [Some(Time(17)), None].map(|taken_on| {
                    let mut varied = waiting.clone();
                    varied.aside = aside;
                    varied.taken_on = taken_on;
                    Task::Waiting(varied)
                })
            })
            .collect(),
        Task::Taken(taken) => [Some(Time(17)), None]
            .map(|taken_on| {
                let mut varied = taken.clone();
                varied.taken_on = taken_on;
                Task::Taken(varied)
            })
            .into(),
        Task::Closed(closed) => (endings.iter())
            .flat_map(|ending| {
                [Some(Time(15)), None].map(|aside| {
                    let mut varied = closed.clone();
                    varied.ending = *ending;
                    varied.aside = aside;
                    Task::Closed(varied)
                })
            })
            .collect(),
        Task::Gated(_) | Task::Working(_) => vec![one.clone()],
    });
    each(&|one| {
        let mut none = one.clone();
        let (envelope, _) = task::parts_mut(&mut none);
        envelope
            .lifetime
            .ends
            .retain(|end| !matches!(end, End::Deadline(_)));
        vec![one.clone(), none]
    });
    each(&|one| {
        let mut none = one.clone();
        let (envelope, _) = task::parts_mut(&mut none);
        envelope
            .parties
            .retain(|(label, _)| *label != Label::Creditor);
        vec![one.clone(), none]
    });
    each(&|one| {
        let mut none = one.clone();
        task::parts_mut(&mut none).1.joined.clear();
        vec![one.clone(), none]
    });
    all
}

/// A scan reads every combination of what the kernel's rules of position and attendance read as
/// the whole reader does, the lean way, so that a rule the kernel gains on any of them, whichever
/// way it cuts, is seen here.
///
/// Scenario: one task of each case the values write, each in every combination of a question open
/// or none, set aside or not, taken on or never, each ending, a deadline or none, a sender or none,
/// and messages that joined or none, where its case has the field: 416 tasks, each spelled.
///
/// Expected behavior:
/// - each is read the lean way, the same as the whole reader reads it, its position and its
///   attendance among the fields.
#[test]
fn a_scan_reads_every_combination_its_rules_read_as_the_whole_reader_does() {
    let mut cases: Vec<Task> = Vec::new();
    for found in tasks() {
        if !cases
            .iter()
            .any(|kept| std::mem::discriminant(kept) == std::mem::discriminant(&found))
        {
            cases.push(found);
        }
    }
    let all: Vec<Task> = cases.iter().flat_map(varied).collect();

    for found in &all {
        let line = written(found.clone());
        assert_eq!(
            spell::scan_only(&line),
            Some(spell::of_task(found)),
            "{}",
            String::from_utf8_lossy(&line)
        );
    }
    assert_eq!(all.len(), 416);
}

/// A row the lean read is not sure of is given to the whole reader, which answers or refuses as it
/// does, so a scan never answers less than the whole read.
///
/// Scenario: a task of the current spelling with space after its first brace, with its two keys in
/// the other order, cut short before and after its kind, with a deadline of -1, and of `"x"`; a
/// message and an entry, each with space after the first brace and cut short.
///
/// Expected behavior:
/// - none is read the lean way;
/// - each is read by the scan as the whole reader reads it, the same task or refused alike.
#[test]
fn a_row_the_lean_read_is_not_sure_of_goes_to_the_whole_reader() {
    let line = String::from_utf8(written(tasks().remove(1))).unwrap();
    let (spelling, rest) = line.split_once(",\"task\":").unwrap();
    let rows = [
        line.replacen('{', "{ ", 1),
        format!(
            "{{\"task\":{},{}}}",
            rest.strip_suffix('}').unwrap(),
            spelling.get(1..).unwrap()
        ),
        line.get(..10).unwrap().to_owned(),
        line.get(..40).unwrap().to_owned(),
        line.replacen("{\"Deadline\":100}", "{\"Deadline\":-1}", 1),
        line.replacen("{\"Deadline\":100}", "{\"Deadline\":\"x\"}", 1),
    ];
    assert!(line.contains("{\"Deadline\":100}"));

    for row in &rows {
        assert_eq!(spell::scan_only(row.as_bytes()), None, "{row}");
        assert_eq!(
            spell::scanned(row.as_bytes()),
            whole(row.as_bytes()),
            "{row}"
        );
    }
    let said = String::from_utf8(
        spell::fact(&Fact::Message(message()), keys())
            .unwrap()
            .written,
    )
    .unwrap();
    for row in [
        said.replacen('{', "{ ", 1),
        said.get(..30).unwrap().to_owned(),
    ] {
        let whole_read = spell::read_fact(row.as_bytes()).map(|fact| {
            if let Fact::Message(found) = &fact {
                Some(spell::of_message(found))
            } else {
                None
            }
        });
        assert_eq!(spell::message_only(row.as_bytes()), None, "{row}");
        assert_eq!(spell::scanned_message(row.as_bytes()), whole_read, "{row}");
    }
    let entry = String::from_utf8(spell::entry(&entries()[0])).unwrap();
    for row in [
        entry.replacen('{', "{ ", 1),
        entry.get(..30).unwrap().to_owned(),
    ] {
        let whole_read = spell::read_entry(row.as_bytes()).map(|found| spell::of_entry(&found));
        assert_eq!(spell::entry_only(row.as_bytes()), None, "{row}");
        assert_eq!(spell::scanned_entry(row.as_bytes()), whole_read, "{row}");
    }
}

/// A scan reads of each message and each entry what the whole readers give of it, in every
/// spelling, the lean way in the current one.
///
/// Scenario: every message and every entry of every spelling's file of values, and the message and
/// the entries the values write in the current spelling.
///
/// Expected behavior:
/// - each message is read by the scan as the fields of the whole message, the same;
/// - each entry is read by the scan as the fields of the whole entry, the same;
/// - those of the current spelling are each read the lean way.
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
    let (mut messages, mut read_entries, mut lean) = (0, 0, 0);

    for line in &lines {
        let shown = String::from_utf8_lossy(line);
        if spell::kind(line) == Some("message") {
            let Ok(Fact::Message(found)) = spell::read_fact(line) else {
                panic!("{shown}");
            };
            let due = spell::of_message(&found);
            assert_eq!(
                spell::scanned_message(line),
                Ok(Some(due.clone())),
                "{shown}"
            );
            lean += usize::from(spell::message_only(line).is_some_and(|read| read == due));
            messages += 1;
        }
        if spell::kind(line) == Some("entry") {
            let due = spell::of_entry(&spell::read_entry(line).unwrap());
            assert_eq!(spell::scanned_entry(line), Ok(due.clone()), "{shown}");
            lean += usize::from(spell::entry_only(line).is_some_and(|read| read == due));
            read_entries += 1;
        }
    }
    assert!(
        messages >= 2 && read_entries >= 2 && lean >= 3,
        "{messages} {read_entries} {lean}"
    );
}

/// A field the scan does not name makes the lean read unsure, so that a field the spelling gains is
/// weighed here before a scan reads it the lean way; the whole reader then decides the row.
///
/// Scenario: a task of the current spelling, with a field more on the task, its history, its
/// envelope, its lifetime, its pause and its question; a message with one more on itself, its
/// envelope's source and its audience; an entry with one more on itself and on what it declared.
///
/// Expected behavior:
/// - none is read the lean way, and each is read by its scan as the whole reader reads it.
#[test]
fn a_field_the_scan_does_not_name_makes_it_unsure() {
    let grow = |line: &str, place: &str| line.replacen(place, &format!("{place}\"grown\":1,"), 1);
    let line = String::from_utf8(written(tasks().remove(1))).unwrap();
    for place in [
        "\"task\":{\"Waiting\":{",
        "\"history\":{",
        "\"envelope\":{",
        "\"lifetime\":{",
        "\"pause\":{",
        "\"reply\":{",
    ] {
        let grown = grow(&line, place);
        assert_ne!(grown, line, "{place}");
        assert_eq!(spell::scan_only(grown.as_bytes()), None, "{place}");
        assert_eq!(
            spell::scanned(grown.as_bytes()),
            whole(grown.as_bytes()),
            "{place}"
        );
    }
    let said = String::from_utf8(
        spell::fact(&Fact::Message(message()), keys())
            .unwrap()
            .written,
    )
    .unwrap();
    for place in ["\"message\":{", "\"source\":{", "\"audience\":{"] {
        let grown = grow(&said, place);
        assert_ne!(grown, said, "{place}");
        assert_eq!(spell::message_only(grown.as_bytes()), None, "{place}");
        assert!(spell::scanned_message(grown.as_bytes()).is_err(), "{place}");
    }
    let entry = String::from_utf8(spell::entry(&entries()[0])).unwrap();
    for place in ["\"entry\":{", "\"declared\":{"] {
        let grown = grow(&entry, place);
        assert_ne!(grown, entry, "{place}");
        assert_eq!(spell::entry_only(grown.as_bytes()), None, "{place}");
        assert!(spell::scanned_entry(grown.as_bytes()).is_err(), "{place}");
    }
}

/// A task given a field of another case is a row the scan is not sure of, so the whole reader
/// decides it, whichever case it is and whichever field it is given.
///
/// Scenario: one task of each case, in the current spelling; each given, one at a time, each field
/// another case holds and it does not: `ended`, `ending`, `aside`, `custody` or `taken_on`.
///
/// Expected behavior:
/// - none is read the lean way;
/// - each is read by the scan as the whole reader reads it.
#[test]
fn a_task_given_another_case_s_field_goes_to_the_whole_reader() {
    let mut cases: Vec<serde_json::Value> = Vec::new();
    for found in tasks() {
        let line: serde_json::Value = serde_json::from_slice(&written(found)).unwrap();
        let named =
            |value: &serde_json::Value| value["task"].as_object().unwrap().keys().next().cloned();
        if !cases.iter().any(|kept| named(kept) == named(&line)) {
            cases.push(line);
        }
    }
    let fields = |line: &serde_json::Value| {
        let (case, fields) = line["task"].as_object().unwrap().iter().next().unwrap();
        (case.clone(), fields.as_object().unwrap().clone())
    };
    let mut given = 0;

    for one in &cases {
        let (case, own) = fields(one);
        for other in &cases {
            for (field, value) in fields(other).1 {
                if own.contains_key(&field) {
                    continue;
                }
                let mut grown = one.clone();
                grown["task"][&case][&field] = value;
                let row = grown.to_string();
                assert_eq!(spell::scan_only(row.as_bytes()), None, "{case} {field}");
                assert_eq!(
                    spell::scanned(row.as_bytes()),
                    whole(row.as_bytes()),
                    "{case} {field}"
                );
                given += 1;
            }
        }
    }
    assert_eq!(cases.len(), 5);
    assert!(given >= 10, "{given}");
}
