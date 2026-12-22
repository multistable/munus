// SPDX-License-Identifier: Apache-2.0
//! The served profile of the specification's §13: for each thing the implementation serves, how
//! many of the kit's vectors hold it, how many of those pass against the kernel, and how many pass
//! through the machine. It sets no floor: it counts.
//!
//! The rows are given, each with the word the text gives it and what the kit writes for it in the
//! words of a step ([`form::words`]); the example `profile` gives them from the wire's lists, so
//! this module names nothing of the wire. A vector holds what one of its steps is, and each read it
//! states, the reads a step expects and a read that is a step alike, counted once however often it
//! comes ([`held`]). The table is written into the text under its header row, as the text's other
//! generated tables are: the rows that follow the header up to the first line that is not a row
//! are replaced, and prose on the last row's line after its last `|` stays ([`place`]).

use std::collections::BTreeSet;

use serde_json::Value;

use crate::form::{self, Query, Vector};

/// The table's header row, by which the text is searched for it.
pub const HEADER: &str = "| Served | As | Vectors that hold it | Of them, pass against the kernel | Of them, pass through the machine |";

/// The row under the header.
const RULE: &str = "|---|---|---|---|---|";

/// One thing served: its name, the word the text gives what it is, and what the kit writes for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its name, as the implementation reads it: `send`, `pull`, `task`.
    pub served: String,
    /// What the text calls it: `act`, `signal`, `read`, a registration's door.
    pub kind: String,
    /// What a vector holds when it holds it, in the kit's words: `act send`, `signal pull`,
    /// `door`, `read task`.
    pub held: String,
}

/// The names on each list of the vectors that pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passes {
    /// Those that pass against the kernel.
    pub kernel: BTreeSet<String>,
    /// Those that pass through the machine.
    pub machine: BTreeSet<String>,
}

/// Returns what `vector` holds, in the kit's words: each step's input as [`form::words`] says
/// it, a read that is a step as [`read`] says it, and each read a step expects, so.
#[must_use]
pub fn held(vector: &Vector) -> BTreeSet<String> {
    let mut held = BTreeSet::new();
    for step in &vector.steps {
        let what = step.input.get("do").and_then(Value::as_str);
        if let (Some("read"), Some(query)) = (what, step.input.get("read")) {
            held.insert(read_of(query));
        } else {
            held.insert(form::words(&step.input));
        }
        let reads = step.expect.get("reads").and_then(Value::as_array);
        for stated in reads.into_iter().flatten() {
            if let Some(query) = stated.get("read") {
                held.insert(read_of(query));
            }
        }
    }
    held
}

/// Returns a query in the kit's words, `read <kind>`; a seat's head is `read head` and a set's,
/// which names no seat, `read head of a set`.
#[must_use]
pub fn read(query: &Query) -> String {
    if let Query::Head(Value::Object(_)) = query {
        return "read head of a set".to_owned();
    }
    format!("read {}", query.kind())
}

/// Returns the query `value` in the kit's words, or `read` where it is no query of the form.
fn read_of(value: &Value) -> String {
    Query::try_from(value.clone()).map_or_else(|_| "read".to_owned(), |query| read(&query))
}

/// Returns the table: a row for each of `rows`, in their order, with how many of `vectors`, each
/// a name and what it holds, hold it, and how many of those `passes` names on each list; then a
/// last row for every vector. A name on a list that is no vector here is counted nowhere.
#[must_use]
pub fn table(rows: &[Row], vectors: &[(String, BTreeSet<String>)], passes: &Passes) -> String {
    let count = |holding: &dyn Fn(&BTreeSet<String>) -> bool| {
        let named: Vec<&String> = (vectors.iter())
            .filter(|(_, held)| holding(held))
            .map(|(name, _)| name)
            .collect();
        let on = |list: &BTreeSet<String>| named.iter().filter(|n| list.contains(**n)).count();
        format!(
            "{} | {} | {}",
            named.len(),
            on(&passes.kernel),
            on(&passes.machine)
        )
    };
    let mut lines = vec![HEADER.to_owned(), RULE.to_owned()];
    for row in rows {
        let counted = count(&|held: &BTreeSet<String>| held.contains(&row.held));
        lines.push(format!("| `{}` | {} | {counted} |", row.served, row.kind));
    }
    lines.push(format!(
        "| every vector | | {} |",
        count(&|_: &BTreeSet<String>| true)
    ));
    lines.join("\n")
}

/// Returns `text` with `table` in place of the table under its header row.
///
/// # Errors
///
/// What to do, where the text holds the header row on no line or on more than one.
pub fn place(text: &str, table: &str) -> Result<String, String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let found: Vec<usize> = (lines.iter().enumerate())
        .filter(|(_, line)| **line == HEADER)
        .map(|(at, _)| at)
        .collect();
    let [first] = found.as_slice() else {
        return Err(format!(
            "the text holds the served profile's header row on {} lines, and the table is written under it once: put the row `{HEADER}` on a line of its own where the table goes, once",
            found.len()
        ));
    };
    let first = *first;
    let last = (lines.iter().skip(first))
        .position(|line| !line.starts_with('|'))
        .map_or(lines.len(), |past| first + past);
    // prose that follows the last row on its own line, after its last `|`, stays where it was
    let kept = (lines.get(last.saturating_sub(1)))
        .and_then(|row| row.rfind('|').and_then(|bar| row.get(bar + 1..)))
        .unwrap_or_default();
    let mut written: Vec<String> = (lines.get(..first).unwrap_or_default().iter())
        .map(|line| (*line).to_owned())
        .collect();
    written.extend(table.split('\n').map(str::to_owned));
    if let Some(row) = written.last_mut() {
        row.push_str(kept);
    }
    written.extend((lines.get(last..).unwrap_or_default().iter()).map(|line| (*line).to_owned()));
    Ok(written.join("\n"))
}
