// SPDX-License-Identifier: Apache-2.0
//! What the answer that ended a task says: the second read a wait makes of it, which gives its
//! text beside the ending, or the ending alone where that message cannot be read for good, with the
//! schema of what the wait then prints; and the next actions that a read of the task names, the read
//! of that message, and, for the task's sender, the wait on the message the task copies.

use serde_json::{Map, Value, json};
use wire::{Code, NextAction, Outcome, Output, Text};

use crate::bound::ARGUMENT;
use crate::session::Stopped;
use crate::{Error, shell};

/// The key of the answer that ended a task: in what is seen of the task, its message's id; in what
/// a wait prints, what that message says.
const ANSWER: &str = "answer";

/// Returns the schema of what `wait` prints: the wire's answer to a wait, and beside it the message
/// of the answer that ended the task, where one did.
///
/// # Errors
///
/// [`Error`] when the wire's schema is no JSON object of `properties`, a fault of the program.
pub(super) fn schema() -> Result<Map<String, Value>, Error> {
    let mut schema: Map<String, Value> = serde_json::from_str(wire::WAITED_SCHEMA)?;
    let mut properties: Map<String, Value> =
        serde_json::from_value(schema.remove("properties").unwrap_or_default())?;
    properties.insert(
        ANSWER.to_owned(),
        json!({
            "$ref": "#/$defs/MessageSeen",
            "description": "The message that answered the task, read once the wait ended, its `text` what the answer says; left out where the wait saw several tasks, a message's, whose endings `seen` gives each; where the task ended otherwise, as its `ending` and `detail` say, or has not ended; where the waiter is not shown that message; and where its read failed for good, as `munus read message` of the task's `answer` then says."
        }),
    );
    schema.insert("properties".to_owned(), Value::from(properties));
    Ok(schema)
}

/// Returns what `wait` prints of `waited`, what the wait answered, and what may follow it. Where it
/// saw several tasks, those a message opened, it prints each one's ending as `seen` has it and no
/// answer, since one answer printed for several would mislead. Where an answer ended the one task
/// it saw, `read` reads that message, by its id, and what it says is printed
/// beside the ending. Where it does not come:
///
/// - the waiter is not shown that message: the ending alone;
/// - the read failed, and the same call may succeed later, its code `transient`: the read's refusal,
///   since the whole line is safe to run again, a wait on a task that ended being answered at once;
/// - the read failed for good, or a line cannot hold what it read, which nests too deep: the ending
///   alone, and the read of that message as what may follow, which says why.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn beside(
    waited: Value,
    read: impl FnOnce(&str) -> Result<Value, Stopped>,
) -> Result<(Result<Value, Stopped>, Vec<NextAction>), Error> {
    let one = waited
        .pointer("/seen")
        .and_then(Value::as_array)
        .is_some_and(|seen| seen.len() == 1);
    let Some(answer) = waited
        .pointer("/seen/0/task/answer")
        .filter(|_| one)
        .cloned()
    else {
        return Ok((Ok(waited), Vec::new()));
    };
    let whole = match read(answer.as_str().unwrap_or_default()) {
        Ok(mut seen) => match seen.pointer_mut("/message").map(Value::take) {
            Some(message) => with(&waited, message),
            None => return Ok((Ok(waited), Vec::new())),
        },
        Err(Stopped::Refused(refusal)) if refusal.code() == Code::Transient => {
            return Ok((Err(Stopped::Refused(refusal)), Vec::new()));
        }
        Err(Stopped::Refused(_) | Stopped::Fault(_)) => None,
    };
    match whole {
        Some(whole) => Ok((Ok(whole), Vec::new())),
        None => Ok((Ok(waited), following(Some(&answer))?)),
    }
}

/// Returns `waited` with `message` beside it, where a line can hold it: none where the line would
/// nest deeper than a reader reads.
fn with(waited: &Value, message: Value) -> Option<Value> {
    let mut result = waited.clone();
    result.as_object_mut()?.insert(ANSWER.to_owned(), message);
    let outcome = Outcome::Result {
        args: Map::new(),
        result: result.clone(),
    };
    let line = Output::new(Text::new("wait").ok()?, outcome, Vec::new());
    line.is_ok().then_some(result)
}

/// Returns what may follow a line that names `answer`, the id of the message that answered a task,
/// where it names one: the read of that message, where its id is a word a line takes.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn following(answer: Option<&Value>) -> Result<Vec<NextAction>, Error> {
    let answer =
        (answer.and_then(Value::as_str)).filter(|answer| answer.chars().count() <= ARGUMENT);
    let Some(answer) = answer else {
        return Ok(Vec::new());
    };
    Ok(vec![NextAction::new(
        Text::new(&shell::line(["read", "message", answer]))?,
        Text::new("Read what the answer says")?,
    )])
}

/// Returns the wait on the message that `task`, as a read shows it, copies, where `reader`, the seat
/// that read it, sent it: that wait lists what became of each address the message was sent to,
/// and is answered to its author alone, so no other reader is offered it.
pub(super) fn sent(
    task: Option<&Value>,
    reader: Option<&String>,
) -> Result<Vec<NextAction>, Error> {
    let field = |name: &str| task.and_then(|task| task.get(name)).and_then(Value::as_str);
    let message = field("message").filter(|message| message.chars().count() <= ARGUMENT);
    match (field("from"), message, reader) {
        (Some(from), Some(message), Some(reader)) if from == reader => Ok(vec![NextAction::new(
            Text::new(&shell::line(["wait", message, "--seconds", "0"]))?,
            Text::new("Read what became of each address the message was sent to")?,
        )]),
        _ => Ok(Vec::new()),
    }
}
