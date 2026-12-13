// SPDX-License-Identifier: Apache-2.0
//! The holds a read by overlap of regions finds beside the tasks waiting within a region: a row
//! is told a hold or not by the kind its spelling names first, and only a hold is read back.

use kernel::shape::ledger::Fact;
use munus_machine::spell::{self, Unread};

use super::values::{holds, keys, tasks};

/// A read of holds reads the holds alone: it leaves unread a row whose first field names another
/// kind, though nothing else of it reads, and refuses a row whose kind cannot be told.
///
/// Scenario: the bytes of each hold of the round trip; beside them, a row of spelling 2 whose first
/// field names a task and whose value is no task, and a task's bytes as written; and, apart, a row
/// that names no spelling (§8.4).
///
/// Expected behavior:
/// - the holds read back whole, and the other rows are left unread;
/// - the kinds told are `hold`, `task`, and none for the row that names no spelling;
/// - a read that meets the row whose kind cannot be told is refused.
#[test]
fn a_read_of_holds_leaves_other_kinds_unread_and_refuses_a_row_it_cannot_tell() {
    let written: Vec<Vec<u8>> = (holds().into_iter().map(Fact::Hold))
        .map(|fact| spell::fact(&fact, keys()).map_or_else(|_| Vec::new(), |fact| fact.written))
        .collect();
    let other = br#"{"spelling":2,"task":"no task at all"}"#.to_vec();
    let task = spell::fact(&Fact::Task(tasks().remove(1)), keys())
        .map_or_else(|_| Vec::new(), |fact| fact.written);
    let untold = br#"{"task":{"Waiting":null}}"#.to_vec();
    let mut rows: Vec<&[u8]> = written.iter().map(Vec::as_slice).collect();
    rows.push(&other);
    rows.push(&task);

    let read = spell::holds(&rows);
    let told = [
        spell::kind(&written[0]),
        spell::kind(&other),
        spell::kind(&untold),
    ];
    let refused = spell::holds(&[&written[0], &untold]);

    assert_eq!(read, Ok(holds()));
    assert_eq!(told, [Some("hold"), Some("task"), None]);
    assert!(matches!(refused, Err(Unread(_))), "{refused:?}");
}
