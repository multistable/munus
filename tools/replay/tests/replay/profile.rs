// SPDX-License-Identifier: Apache-2.0
//! The served profile: what a vector holds, in the kit's words; the table of what is served, with
//! how many vectors hold each thing and how many of those pass on each list; and the table written
//! into the text under its header row.

use std::collections::BTreeSet;

use replay::form;
use replay::profile::{self, HEADER, Passes, Row};

/// A vector named `name`, with what it holds, whose steps are `steps`: each its input, the
/// fields of its line beside `step` and `expect`, and the reads it expects, numbered in order.
fn vector(name: &str, steps: &[(&str, &str)]) -> (String, BTreeSet<String>) {
    let lines: Vec<String> = (steps.iter().enumerate())
        .map(|(number, (input, reads))| {
            format!(
                "{{\"step\":{},{input},\"expect\":{{\"outcome\":\"ok\",\"entries\":[],\"reads\":[{reads}]}}}}",
                number + 1
            )
        })
        .collect();
    let text = format!(
        "{{\"vector\":\"{name}\",\"settings\":{{}}}}\n{}",
        lines.join("\n")
    );
    let read = form::read(&text).unwrap();
    (name.to_owned(), profile::held(&read))
}

/// A row named `served`, of the text's word `kind`, that a vector holds as `held`.
fn row(served: &str, kind: &str, held: &str) -> Row {
    Row {
        served: served.to_owned(),
        kind: kind.to_owned(),
        held: held.to_owned(),
    }
}

/// The names `names`, as a list of the vectors that pass.
fn list(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// A send to bo.
const SEND: &str = r#""do":"act","act":"send","by":"ana","as":"agent/ana","to":"agent/bo""#;

/// A pull by bo, in a turn `u`, of a task.
const PULL: &str =
    r#""do":"signal","signal":"pull","by":"bo","as":"agent/bo","turn":"u","fetch":["@task1"]"#;

/// A standing read of a task.
const TASK: &str = r#"{"read":{"task":"@task1"},"answer":{"to":"agent/bo"}}"#;

/// A vector holds a thing once by its step or its read, and a set's head is no seat's.
///
/// Scenario: one vector of eight steps: two sends, the second stating a read of a task and a read
/// of a seat's head; a pull, made as a `signal` step; a registration's door and its card, each a
/// step of its own; a time; a read that is a step, of a measure; and a courier stating a read of a
/// set's head; and a second vector of one step, a read that is a step, of a set's head.
///
/// Expected behavior:
/// - the first holds, in the kit's words and once each, `act send`, `signal pull`, `door`,
///   `card`, `time`, `courier`, `read task`, `read head`, `read measure` and `read head of a
///   set`, and nothing else;
/// - the second holds `read head of a set` alone, and no seat's head.
#[test]
fn a_vector_holds_a_thing_once_by_its_step_or_its_read_and_a_set_s_head_is_no_seat_s() {
    let head_of_a_seat = r#"{"read":{"head":"agent/bo"},"answer":[]}"#;
    let head_of_one_set = r#"{"read":{"head":{"set":"@set1"}},"answer":[]}"#;
    let both = format!("{TASK},{head_of_a_seat}");

    let (_, held) = vector(
        "v",
        &[
            (SEND, ""),
            (SEND, &both),
            (PULL, ""),
            (r#""do":"door","by":"bo","registration":"@hold1""#, ""),
            (r#""do":"card","by":"bo","registration":"@hold1""#, ""),
            (r#""do":"time","advance":10"#, ""),
            (
                r#""do":"read","read":{"measure":"k","by":"f","absent":"skip"}"#,
                "",
            ),
            (r#""do":"courier""#, head_of_one_set),
        ],
    );

    assert_eq!(
        held,
        list(&[
            "act send",
            "signal pull",
            "door",
            "card",
            "time",
            "courier",
            "read task",
            "read head",
            "read measure",
            "read head of a set",
        ])
    );
    let (_, of_a_set) = vector(
        "w",
        &[(r#""do":"read","read":{"head":{"set":"@set1"}}"#, "")],
    );
    assert_eq!(of_a_set, list(&["read head of a set"]));
}

/// Each row is counted in the order given, and the last counts every vector.
///
/// Scenario: rows for a send, a pull, a registration's door, a read of a task and a read of a
/// card, in that order; three vectors: `a`, two sends and a read of a task; `b`, a pull and a
/// door; `c`, a time alone; every vector on both lists.
///
/// Expected behavior:
/// - the table is the header row, its rule, then `send` held by 1, `pull` by 1, `door` by 1,
///   `task` by 1 and `card` by none, each with the word given and passing alike on both lists,
///   then the row of every vector: 3 vectors, 3 and 3.
#[test]
fn each_row_is_counted_in_the_order_given_and_the_last_counts_every_vector() {
    let rows = [
        row("send", "act", "act send"),
        row("pull", "signal", "signal pull"),
        row("door", "a registration's door", "door"),
        row("task", "read", "read task"),
        row("card", "read", "read card"),
    ];
    let vectors = [
        vector("a", &[(SEND, ""), (SEND, TASK)]),
        vector(
            "b",
            &[
                (PULL, ""),
                (r#""do":"door","by":"bo","registration":"@hold1""#, ""),
            ],
        ),
        vector("c", &[(r#""do":"time","advance":1"#, "")]),
    ];
    let passes = Passes {
        kernel: list(&["a", "b", "c"]),
        machine: list(&["a", "b", "c"]),
    };

    assert_eq!(
        profile::table(&rows, &vectors, &passes),
        format!(
            "{HEADER}\n|---|---|---|---|---|\n\
             | `send` | act | 1 | 1 | 1 |\n\
             | `pull` | signal | 1 | 1 | 1 |\n\
             | `door` | a registration's door | 1 | 1 | 1 |\n\
             | `task` | read | 1 | 1 | 1 |\n\
             | `card` | read | 0 | 0 | 0 |\n\
             | every vector | | 3 | 3 | 3 |"
        )
    );
}

/// The kernel's column counts the names on the kernel's list, and the machine's those on the
/// machine's.
///
/// Scenario: one row, a send; three vectors that each hold a send, `a`, `b` and `c`; the kernel's
/// list names `a`, `b` and `z`, which is no vector here, and the machine's names `a` and `z`.
///
/// Expected behavior:
/// - the send is held by 3 vectors, 2 of them pass against the kernel and 1 through the machine;
/// - so is every vector: `z` is counted on neither list.
#[test]
fn the_kernel_s_column_counts_the_names_on_its_list_and_the_machine_s_those_on_its_own() {
    let rows = [row("send", "act", "act send")];
    let vectors = ["a", "b", "c"].map(|name| vector(name, &[(SEND, "")]));
    let passes = Passes {
        kernel: list(&["a", "b", "z"]),
        machine: list(&["a", "z"]),
    };

    let table = profile::table(&rows, &vectors, &passes);

    assert_eq!(
        table.lines().skip(2).collect::<Vec<_>>(),
        [
            "| `send` | act | 3 | 2 | 1 |",
            "| every vector | | 3 | 2 | 1 |"
        ]
    );
}

/// The table is written in place of the one under its header row, and is refused where the text
/// holds that row on no line or on more than one.
///
/// Scenario: a table of one row under the header, written into each text in turn, which is what
/// varies: one whose table has two old rows, between prose and before a table of another header;
/// one whose last row carries prose after its last `|`; one whose table ends the text; one that
/// holds the header row twice; and one that holds it nowhere.
///
/// Expected behavior:
/// - in the first, the old rows are gone and the new row stands in their place, and the prose and
///   the other table stay as they were;
/// - in the second, the prose after the last `|` stays on the new last row's line;
/// - in the third, the table ends the text;
/// - each of the last two is refused, saying on how many lines the text holds the header row and
///   that the table is written under it once.
#[test]
fn the_table_is_written_under_its_header_row_and_refused_where_the_row_is_not_once() {
    let rule = "|---|---|---|---|---|";
    let table = format!("{HEADER}\n{rule}\n| new |");
    let refused = |times: usize| {
        Err(format!(
            "the text holds the served profile's header row on {times} lines, and the table is written under it once: put the row `{HEADER}` on a line of its own where the table goes, once"
        ))
    };
    let cases = [
        (
            format!("a\n\n{HEADER}\n{rule}\n| old |\n| old |\n\n| H |\n|---|\n| x |\nb"),
            Ok(format!(
                "a\n\n{HEADER}\n{rule}\n| new |\n\n| H |\n|---|\n| x |\nb"
            )),
        ),
        (
            format!("{HEADER}\n{rule}\n| old | A sentence.\nc"),
            Ok(format!("{HEADER}\n{rule}\n| new | A sentence.\nc")),
        ),
        (
            format!("a\n{HEADER}\n{rule}\n| old |"),
            Ok(format!("a\n{table}")),
        ),
        (format!("{HEADER}\n{rule}\n\n{HEADER}\n{rule}"), refused(2)),
        ("a\n| H |\n|---|\nb".to_owned(), refused(0)),
    ];

    for (text, written) in cases {
        assert_eq!(profile::place(&text, &table), written, "{text}");
    }
}
