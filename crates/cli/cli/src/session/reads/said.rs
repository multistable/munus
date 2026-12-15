// SPDX-License-Identifier: Apache-2.0
//! What the answer that ended a task says: the second read a wait makes of it, which gives its
//! text beside the ending, with the schema of what the wait then prints; and the next action that a
//! read of the task names, the read of that message.

use serde_json::{Map, Value, json};
use wire::{MadeAs, NextAction, Read, Seen, Text, Thing, Waited};

use super::valued;
use crate::bound::ARGUMENT;
use crate::{Call, Error, Plane, Unanswered, shell};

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
            "description": "The message that answered the task, read once the wait ended, its `text` what the answer says; left out where the task ended otherwise, as its `ending` and `detail` say, or has not ended."
        }),
    );
    schema.insert("properties".to_owned(), Value::from(properties));
    Ok(schema)
}

/// Returns `waited` as the wire writes it, and, where an answer ended the task it saw, what that
/// message says, read through `plane` by the same `call`, made as `made_as`.
///
/// # Errors
///
/// What the read answered, where it gave none. A wait on a task that ended is answered at once, so
/// the whole line is safe to run again.
pub(super) fn beside(
    plane: &dyn Plane,
    call: &Call<'_>,
    made_as: MadeAs,
    waited: Waited,
) -> Result<Value, Unanswered> {
    let answer = (waited.seen().iter()).find_map(|seen| {
        let Seen::Task(task) = seen else {
            return None;
        };
        task.answer.clone()
    });
    let mut result = valued(Ok(waited))?;
    if let (Some(answer), Some(result)) = (answer, result.as_object_mut()) {
        let seen = plane.read(call, &Read::new(made_as, Thing::Message(answer)))?;
        if let Seen::Message(message) = seen {
            let said = serde_json::to_value(message)
                .map_err(|fault| Unanswered::Fault(fault.to_string()))?;
            result.insert(ANSWER.to_owned(), said);
        }
    }
    Ok(result)
}

/// Returns what may follow a read of a task that printed `seen`: the read of the message that
/// answered it, where one did, and where its id is a word a line takes.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn following(seen: &Value) -> Result<Vec<NextAction>, Error> {
    let answer = (seen.pointer("/task/answer").and_then(Value::as_str))
        .filter(|answer| answer.chars().count() <= ARGUMENT);
    let Some(answer) = answer else {
        return Ok(Vec::new());
    };
    Ok(vec![NextAction::new(
        Text::new(&shell::line(["read", "message", answer]))?,
        Text::new("Read what the answer says")?,
    )])
}
