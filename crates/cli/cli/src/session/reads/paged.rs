// SPDX-License-Identifier: Apache-2.0
//! The page that `munus read seat`, `munus read head`, `munus read news` and `munus wait` ask for:
//! at most [`First::MOST`] items of each list, so that an agent is never printed a list of any
//! length; from where `--after`, an earlier answer's `more`, says; and the line that prints the
//! items after it.
//! A wait on the session's seat is no list to read on from, so what follows a full page of it is
//! the read of the seat.

use serde_json::{Map, Value, json};
use wire::{First, MadeAs, NextAction, Read, Text, Until};

use super::arg;
use crate::bound::ARGUMENT;
use crate::{Error, Unanswered, shell};

/// The option that says where a page starts, and its key in what a line gives.
pub(super) const AFTER: &str = "after";

/// Returns the schema of `--after` on a line that prints `what`.
pub(super) fn schema(what: &str) -> Value {
    json!({
        "description": format!("The `more` of an earlier answer to the same line: prints the items after it, {what}. A text that does not read as one is refused `malformed`."),
        "type": "string",
        "minLength": 1,
        "maxLength": ARGUMENT
    })
}

/// Returns `read` asking for the page that `args` say: from their `--after`, where they give it, at
/// most [`First::MOST`] items of each list.
///
/// # Errors
///
/// A fault, for an `--after` of no text, which no line holds.
pub(super) fn asking(read: Read, args: &Map<String, Value>) -> Result<Read, Unanswered> {
    let after = (args.get(AFTER).and_then(Value::as_str)).map(Text::new);
    let after = (after.transpose()).map_err(|said| Unanswered::Fault(said.to_string()))?;
    Ok(read.paged(Some(First::MOST), after))
}

/// Returns the line that prints what follows `seen`, the answer to `munus read <thing>` of `args`:
/// the same line, `--after` its `more`; none where it carries none.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn read_on(args: &Map<String, Value>, seen: &Value) -> Result<Vec<NextAction>, Error> {
    let thing = arg(args, "thing");
    let mut line = vec!["read", &thing];
    if arg(args, "as") == MadeAs::OWNER {
        line.extend(["--as", MadeAs::OWNER]);
    }
    after(line, seen.get(&thing).and_then(|seen| seen.get("more")))
}

/// Returns the line that prints what follows `waited`, the answer to `munus wait` of `args`: for a
/// message, the same wait for no second, `--after` its `more`, where it carries one; and for the
/// session's seat, the read of the seat, where it prints as many tasks as a page holds.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn wait_on(args: &Map<String, Value>, waited: &Value) -> Result<Vec<NextAction>, Error> {
    let waiting = (waited.pointer("/seen/0/seat/waiting")).and_then(Value::as_array);
    if waiting.is_some_and(|waiting| waiting.len() >= usize::from(First::MOST.get())) {
        return Ok(vec![NextAction::new(
            Text::new(&shell::line(["read", "seat"]))?,
            Text::new("List all that waits at the seat, a page at a time")?,
        )]);
    }
    let id = arg(args, "id");
    let mut line = vec!["wait", &id];
    let until = arg(args, "until");
    if Until::named(&until) == Some(Until::Asked) {
        line.extend(["--until", &until]);
    }
    line.extend(["--seconds", "0"]);
    after(line, waited.get("more"))
}

/// Returns `line` with `--after` the `more` of an answer, where it carries one that a line takes.
fn after<'line>(
    mut line: Vec<&'line str>,
    more: Option<&'line Value>,
) -> Result<Vec<NextAction>, Error> {
    let more = (more.and_then(Value::as_str)).filter(|more| more.chars().count() <= ARGUMENT);
    let Some(more) = more else {
        return Ok(Vec::new());
    };
    line.extend(["--after", more]);
    Ok(vec![NextAction::new(
        Text::new(&shell::line(line))?,
        Text::new("Print the items after these")?,
    )])
}
