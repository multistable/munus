// SPDX-License-Identifier: Apache-2.0
//! The tests of the edge's tables as the page writes them.

use wire::Reason;

use super::{Unmarked, errors, operations, states, tables};
use crate::operation::Operation;
use crate::refused::{Kind, ROWS};
use crate::task::state::{ENDED, OPEN};

/// The rows of a table of Markdown, its head and its rule left out.
fn rows(table: &str) -> Vec<&str> {
    table.lines().skip(2).collect()
}

/// A page with the three tables' markers, each block empty, and text around them.
const PAGE: &str = "# A2A\n\nBefore.\n\n<!-- begin generated states -->\n<!-- end generated states -->\n\nBetween.\n\n<!-- begin generated operations -->\nwritten by hand\n<!-- end generated operations -->\n\n<!-- begin generated errors -->\n<!-- end generated errors -->\n\nAfter.\n";

/// The table of states has a row for each row of the edge's two tables, in their order.
///
/// Scenario: the table of states, against `OPEN` and `ENDED`.
///
/// Expected behavior:
/// - it has one row for each of `OPEN`'s, then one for each of `ENDED`'s;
/// - a task asked a question reads `TASK_STATE_INPUT_REQUIRED`, the question its message;
/// - a task completed by `attention`, the message only seen, reads `TASK_STATE_COMPLETED`, with no
///   message.
#[test]
fn the_states_table_has_a_row_for_every_position_and_every_ending() {
    let table = states();

    let rows = rows(&table);

    assert_eq!(rows.len(), OPEN.len() + ENDED.len());
    assert!(rows.contains(
        &"| `input_required` | | | `TASK_STATE_INPUT_REQUIRED` | the last message its sender did not say, where there is one |"
    ));
    assert!(rows.contains(&"| `closed` | `completed` | `attention` | `TASK_STATE_COMPLETED` | |"));
    assert!(
        rows.contains(
            &"| `closed` | `expired` | | `TASK_STATE_FAILED` | that its deadline passed |"
        )
    );
}

/// The table of errors names each reason a call can meet once, and folds a fault's own into one
/// row.
///
/// Scenario: the table of errors, against every reason of the registry and `ROWS`.
///
/// Expected behavior:
/// - it has one row for each class of error;
/// - each reason whose class is not a fault is linked to its page once, in its class's row;
/// - no reason of a fault's is named, and the fault's row says any other is one;
/// - a class no reason is given says it is the edge's own.
#[test]
fn the_errors_table_names_every_reason_once() {
    let table = errors();

    let rows = rows(&table);

    assert_eq!(rows.len(), Kind::ALL.len());
    for reason in Reason::ALL {
        let link = format!("[`{0}`](reasons/{0}.md)", reason.name());
        let kind = (ROWS.iter())
            .find(|(_, reasons)| reasons.contains(reason))
            .map(|(kind, _)| *kind);
        let named = format!("| `{}` |", kind.map_or("", Kind::named));
        let holding: Vec<&&str> = rows.iter().filter(|row| row.contains(&link)).collect();
        if kind == Some(Kind::Internal) {
            assert_eq!(holding, Vec::<&&str>::new(), "{link}");
        } else {
            assert_eq!(holding.len(), 1, "{link}");
            assert!(holding.iter().all(|row| row.starts_with(&named)), "{link}");
        }
    }
    assert_eq!(
        rows.last(),
        Some(&"| `InternalError` | -32603 | 500 `INTERNAL` | any other: a fault |")
    );
    assert!(rows.contains(
        &"| `VersionNotSupportedError` | -32009 | 400 `FAILED_PRECONDITION` | none: the edge's own |"
    ));
}

/// The table of operations names every JSON-RPC method once, an operation's in one row, with its
/// paths and whether munus serves it.
///
/// Scenario: the table of operations, against `Operation::METHODS`.
///
/// Expected behavior:
/// - each method is named once;
/// - the four on push notifications share one row, with both of their paths, answered
///   `PushNotificationNotSupportedError`;
/// - `GetExtendedAgentCard` is answered `UnsupportedOperationError`, and each other operation is
///   served.
#[test]
fn the_operations_table_names_every_method_once() {
    let table = operations();

    let rows = rows(&table);

    for (method, _) in Operation::METHODS {
        let named = format!("`{method}`");
        assert_eq!(table.matches(&named).count(), 1, "{method}");
    }
    assert_eq!(rows.len(), 8);
    assert_eq!(
        rows.last(),
        Some(
            &"| `CreateTaskPushNotificationConfig`, `GetTaskPushNotificationConfig`, `ListTaskPushNotificationConfigs`, `DeleteTaskPushNotificationConfig` | `GET` or `POST` `/tasks/{id}/pushNotificationConfigs`; `GET` or `DELETE` `/tasks/{id}/pushNotificationConfigs/{configId}` | answered `PushNotificationNotSupportedError` |"
        )
    );
    assert!(rows.contains(
        &"| `GetExtendedAgentCard` | `GET` `/extendedAgentCard` | answered `UnsupportedOperationError` |"
    ));
    assert_eq!(
        rows.iter()
            .filter(|row| row.ends_with("| served |"))
            .count(),
        6
    );
}

/// The operations munus does not serve are the two it refuses today, and each is refused as
/// A2A's error for it.
///
/// Scenario: every operation, by `served`.
///
/// Expected behavior:
/// - only `GetExtendedAgentCard` and the push notifications' are not served.
#[test]
fn an_operation_munus_does_not_serve_is_refused_as_before() {
    let unserved: Vec<Operation> = (Operation::METHODS.iter())
        .map(|(_, operation)| *operation)
        .filter(|operation| !operation.served())
        .collect();

    assert_eq!(
        unserved,
        [
            Operation::GetExtendedAgentCard,
            Operation::PushNotifications,
            Operation::PushNotifications,
            Operation::PushNotifications,
            Operation::PushNotifications,
        ]
    );
}

/// The tables are written between their markers, and every other byte of the page is kept; a
/// page written again is the same.
///
/// Scenario: a page with text before, between and after three marked blocks, one of them holding
/// text written by hand.
///
/// Expected behavior:
/// - the text outside the blocks is kept, and the text written by hand is gone;
/// - each block holds its table;
/// - writing the written page again changes nothing.
#[test]
fn the_blocks_are_replaced_between_their_markers_and_nothing_else() {
    let written = tables(PAGE).unwrap();

    let again = tables(&written).unwrap();

    assert!(!written.contains("written by hand"));
    assert!(
        written.starts_with("# A2A\n\nBefore.\n\n<!-- begin generated states -->\n| Position |")
    );
    assert!(written.contains(&format!(
        "<!-- begin generated operations -->\n{}<!-- end generated operations -->\n\n<!-- begin generated errors -->\n",
        operations()
    )));
    assert!(written.ends_with(&format!(
        "{}<!-- end generated errors -->\n\nAfter.\n",
        errors()
    )));
    assert_eq!(again, written);
}

/// A page that does not mark a table once is refused, naming the table.
///
/// Scenario: the page without the end of `operations`; and the page with `errors` marked twice.
///
/// Expected behavior:
/// - the first is refused as `operations` unmarked, the second as `errors`;
/// - the message says what to put where.
#[test]
fn a_page_that_does_not_mark_a_table_once_is_refused_naming_it() {
    let unended = PAGE.replace("<!-- end generated operations -->", "");
    let twice = format!("{PAGE}<!-- begin generated errors -->\n<!-- end generated errors -->\n");

    let refused = (tables(&unended), tables(&twice));

    assert_eq!(
        refused,
        (
            Err(Unmarked {
                table: "operations"
            }),
            Err(Unmarked { table: "errors" })
        )
    );
    assert_eq!(
        Unmarked { table: "errors" }.to_string(),
        "the page does not mark the table `errors` once: put `<!-- begin generated errors -->` on a line of its own where the table goes, and `<!-- end generated errors -->` after it"
    );
}
