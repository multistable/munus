// SPDX-License-Identifier: Apache-2.0
//! The edge's tables as the page `docs/a2a.md` writes them: the state of a task by where it stands
//! in munus, each operation and whether munus serves it, and A2A's error for each of munus's
//! reasons. Each row is read from the table the edge decides by, so that the page says what the
//! code does; the example `tables` writes them between their markers.

use std::fmt;

use serde_json::Value;

use crate::operation::Operation;
use crate::refused::{Kind, ROWS, Refused};
use crate::route::PATHS;
use crate::task::state::{ENDED, OPEN};

/// What writes a table.
type Writes = fn() -> String;

/// Each table, by the name its markers give it, and what writes it.
const TABLES: [(&str, Writes); 3] = [
    ("states", states),
    ("operations", operations),
    ("errors", errors),
];

/// A table whose markers the page does not hold once each, in order: `<!-- begin generated
/// <name> -->` on a line of its own, then `<!-- end generated <name> -->`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmarked {
    /// The table's name: `states`, `operations` or `errors`.
    pub table: &'static str,
}

impl fmt::Display for Unmarked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let table = self.table;
        write!(
            formatter,
            "the page does not mark the table `{table}` once: put `<!-- begin generated {table} -->` on a line of its own where the table goes, and `<!-- end generated {table} -->` after it"
        )
    }
}

impl std::error::Error for Unmarked {}

/// Returns `page`, the text of `docs/a2a.md`, with each of the edge's tables written between its
/// markers, and every other byte as it was.
///
/// ```
/// let page = "# A2A\n\n<!-- begin generated states -->\n<!-- end generated states -->\n\
///     <!-- begin generated operations -->\n<!-- end generated operations -->\n\
///     <!-- begin generated errors -->\n<!-- end generated errors -->\n";
///
/// let written = munus_api_a2a::tables(page)?;
///
/// assert!(written.contains("| `input_required` | | | `TASK_STATE_INPUT_REQUIRED` |"));
/// assert_eq!(munus_api_a2a::tables(&written)?, written);
/// # Ok::<(), munus_api_a2a::Unmarked>(())
/// ```
///
/// # Errors
///
/// [`Unmarked`], naming the first table whose markers the page does not hold once each.
pub fn tables(page: &str) -> Result<String, Unmarked> {
    let mut written = page.to_owned();
    for (table, write) in TABLES {
        written = between(&written, table, &write())?;
    }
    Ok(written)
}

/// Returns `page` with `text` between the markers of `table`.
fn between(page: &str, table: &'static str, text: &str) -> Result<String, Unmarked> {
    let begin = format!("<!-- begin generated {table} -->\n");
    let end = format!("<!-- end generated {table} -->");
    if page.matches(&begin).count() != 1 || page.matches(&end).count() != 1 {
        return Err(Unmarked { table });
    }
    let (before, rest) = page.split_once(&begin).ok_or(Unmarked { table })?;
    let (_, after) = rest.split_once(&end).ok_or(Unmarked { table })?;
    Ok(format!("{before}{begin}{text}{end}{after}"))
}

/// Returns a table of Markdown: `head`, then each of `rows`, a line each, an empty cell as `| |`.
fn table(head: &[&str], rows: Vec<Vec<String>>) -> String {
    let line = |cells: Vec<String>| {
        let mut line = "|".to_owned();
        for cell in cells {
            if !cell.is_empty() {
                line.push(' ');
                line.push_str(&cell);
            }
            line.push_str(" |");
        }
        line.push('\n');
        line
    };
    let rule = format!("|{}\n", "---|".repeat(head.len()));
    let head = line(head.iter().map(|cell| (*cell).to_owned()).collect());
    let rows: String = rows.into_iter().map(line).collect();
    format!("{head}{rule}{rows}")
}

/// Returns a value as its JSON, `json`, writes it, in code; nothing where that is no string.
fn word(json: serde_json::Result<Value>) -> String {
    (json.ok().as_ref())
        .and_then(Value::as_str)
        .map_or_else(String::new, |word| format!("`{word}`"))
}

/// The state of a task by where it stands in munus: [`OPEN`]'s rows, then [`ENDED`]'s.
fn states() -> String {
    let open = OPEN.iter().map(|(position, state, says)| {
        vec![
            word(serde_json::to_value(position)),
            String::new(),
            String::new(),
            word(serde_json::to_value(state)),
            says.words().to_owned(),
        ]
    });
    let ended = ENDED.iter().map(|(ending, detail, state, says)| {
        vec![
            "`closed`".to_owned(),
            word(serde_json::to_value(ending)),
            detail.map_or_else(String::new, |detail| word(serde_json::to_value(detail))),
            word(serde_json::to_value(state)),
            says.words().to_owned(),
        ]
    });
    let head = [
        "Position",
        "Ending",
        "Detail",
        "`status.state`",
        "The status's message",
    ];
    table(&head, open.chain(ended).collect())
}

/// Each operation, by its JSON-RPC methods in [`Operation::METHODS`]'s order, with its paths of
/// HTTP+JSON in [`PATHS`] and whether munus serves it.
fn operations() -> String {
    let mut rows: Vec<(Operation, Vec<String>)> = Vec::new();
    for (method, operation) in Operation::METHODS {
        match rows.last_mut() {
            Some((last, methods)) if *last == operation => methods.push(format!("`{method}`")),
            Some(_) | None => rows.push((operation, vec![format!("`{method}`")])),
        }
    }
    let rows = rows.into_iter().map(|(operation, methods)| {
        let paths: Vec<String> = (PATHS.iter())
            .filter(|(at, _, _)| *at == operation)
            .map(|(_, path, taken)| {
                let taken: Vec<String> = taken.iter().map(|method| format!("`{method}`")).collect();
                format!("{} `{path}`", taken.join(" or "))
            })
            .collect();
        let munus = if operation.served() {
            "served".to_owned()
        } else {
            let kind = Refused::Unserved(operation).error().kind;
            format!("answered `{}`", kind.named())
        };
        vec![methods.join(", "), paths.join("; "), munus]
    });
    let head = [
        "Operation, by its JSON-RPC method",
        "HTTP+JSON, under the agent's URL",
        "munus",
    ];
    table(&head, rows.collect())
}

/// Each class of error in [`Kind::ALL`]'s order, as each binding writes it, with munus's reasons
/// that [`ROWS`] gives it; a fault's own reasons are not listed, since none is one a call can meet.
fn errors() -> String {
    let rows = Kind::ALL.iter().map(|kind| {
        let (code, status, name, _) = kind.written();
        let reasons: Vec<String> = (ROWS.iter())
            .filter(|(of, _)| of == kind)
            .flat_map(|(_, reasons)| reasons.iter())
            .map(|reason| format!("[`{0}`](reasons/{0}.md)", reason.name()))
            .collect();
        let reasons = if *kind == Kind::Internal {
            "any other: a fault".to_owned()
        } else if reasons.is_empty() {
            "none: the edge's own".to_owned()
        } else {
            reasons.join(", ")
        };
        vec![
            format!("`{}`", kind.named()),
            code.to_string(),
            format!("{} `{name}`", status.as_u16()),
            reasons,
        ]
    });
    let head = [
        "Over JSON-RPC",
        "Its code",
        "Over HTTP+JSON",
        "munus's reasons",
    ];
    table(&head, rows.collect())
}

#[cfg(test)]
mod tests;
