// SPDX-License-Identifier: Apache-2.0
//! The operations of A2A, one sum for both of its HTTP bindings, and the name JSON-RPC calls each by.

use a2a::methods;
use serde_json::{Map, Value};

use crate::refused::Refused;

/// An operation of A2A (§9.4, §11.3), by whichever binding it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    /// Reads a task.
    GetTask,
    /// Sends a message.
    SendMessage,
    /// Sends a message, its answer a stream.
    SendStreamingMessage,
    /// Lists tasks.
    ListTasks,
    /// Cancels a task.
    CancelTask,
    /// Follows a task, as a stream.
    SubscribeToTask,
    /// Reads the extended card.
    GetExtendedAgentCard,
    /// Any of the four on a task's push notifications.
    PushNotifications,
}

impl Operation {
    /// Every operation, by the name JSON-RPC calls it, the four on push notifications each.
    const METHODS: [(&'static str, Self); 11] = [
        (methods::GET_TASK, Self::GetTask),
        (methods::SEND_MESSAGE, Self::SendMessage),
        (methods::SEND_STREAMING_MESSAGE, Self::SendStreamingMessage),
        (methods::LIST_TASKS, Self::ListTasks),
        (methods::CANCEL_TASK, Self::CancelTask),
        (methods::SUBSCRIBE_TO_TASK, Self::SubscribeToTask),
        (methods::GET_EXTENDED_AGENT_CARD, Self::GetExtendedAgentCard),
        (methods::CREATE_PUSH_CONFIG, Self::PushNotifications),
        (methods::GET_PUSH_CONFIG, Self::PushNotifications),
        (methods::LIST_PUSH_CONFIGS, Self::PushNotifications),
        (methods::DELETE_PUSH_CONFIG, Self::PushNotifications),
    ];

    /// Returns the operation JSON-RPC calls `method`; none where it calls none so.
    pub(crate) fn called(method: &str) -> Option<Self> {
        (Self::METHODS.iter())
            .find(|(name, _)| *name == method)
            .map(|(_, operation)| *operation)
    }
}

/// The fields whose value is free JSON, a `google.protobuf.Struct` or `Value`, whose own keys are
/// the sender's and never renamed: a part's `data`, and every `metadata`.
const FREE: [&str; 2] = ["data", "metadata"];

/// Returns `named`, an object a request's body holds, with each field named by the proto's own
/// name read as its JSON name, at every depth: `history_length` as `historyLength`, as a `ProtoJSON`
/// parser takes both (A2A 1.0, ADR-001), though munus writes the JSON name alone (§5.5). A free
/// field's value keeps its keys. A field that matches no field of the operation is ignored, as
/// §5.7 says an implementation SHOULD; renaming changes no field's value.
///
/// # Errors
///
/// `InvalidParameters` of an object that names one field by both of its names.
pub(crate) fn json_names(named: Map<String, Value>) -> Result<Map<String, Value>, Refused> {
    let mut read = Map::new();
    for (name, value) in named {
        let json = camel(&name);
        let value = if FREE.contains(&json.as_str()) {
            value
        } else {
            renamed(value)?
        };
        if read.insert(json.clone(), value).is_some() {
            return Err(Refused::InvalidParameters(
                "params",
                format!(
                    "the field `{json}` is named twice, once by the proto's name and once by its JSON name"
                ),
            ));
        }
    }
    Ok(read)
}

/// Returns `value` with each object in it read as [`json_names`] reads one.
fn renamed(value: Value) -> Result<Value, Refused> {
    Ok(match value {
        Value::Object(object) => Value::Object(json_names(object)?),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(renamed).collect::<Result<_, _>>()?)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value,
    })
}

/// Returns the JSON name of the proto's field `name`: each `_` taken out and the letter after it
/// made upper case, as `history_length` is `historyLength`; a name with no `_` as it is.
fn camel(name: &str) -> String {
    let mut json = String::with_capacity(name.len());
    let mut upper = false;
    for letter in name.chars() {
        if letter == '_' && !json.is_empty() {
            upper = true;
        } else if upper {
            json.extend(letter.to_uppercase());
            upper = false;
        } else {
            json.push(letter);
        }
    }
    json
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::json_names;
    use crate::refused::Refused;

    /// The proto's names are read as JSON names at every depth, a free field's keys kept, and one
    /// field named both ways refused.
    ///
    /// Scenario: a send's params named by the proto, its message's parts and its configuration
    /// among them, its metadata and a data part holding keys with `_`; then an object that names
    /// `history_length` and `historyLength`.
    ///
    /// Expected behavior:
    /// - each name of the proto is its JSON name, in the parts' list too;
    /// - the metadata's and the data part's own keys are as they came;
    /// - the object named twice is refused, naming `historyLength`.
    #[test]
    fn the_proto_s_names_are_read_and_free_keys_are_kept() {
        let given = json!({
            "message": {
                "message_id": "m1",
                "parts": [{ "media_type": "text/plain", "text": "hi" }, { "data": { "a_b": 1 } }],
                "metadata": { "c_d": 2 }
            },
            "configuration": { "return_immediately": true, "history_length": 0 }
        });
        let given = given.as_object().cloned().unwrap_or_default();
        let twice = json!({ "history_length": 1, "historyLength": 2 });
        let twice = twice.as_object().cloned().unwrap_or_default();

        let read = json_names(given).map(Value::Object);
        let refused = json_names(twice);

        assert_eq!(
            read,
            Ok(json!({
                "message": {
                    "messageId": "m1",
                    "parts": [{ "mediaType": "text/plain", "text": "hi" }, { "data": { "a_b": 1 } }],
                    "metadata": { "c_d": 2 }
                },
                "configuration": { "returnImmediately": true, "historyLength": 0 }
            }))
        );
        assert!(
            matches!(&refused, Err(Refused::InvalidParameters(_, why)) if why.contains("`historyLength`")),
            "{refused:?}"
        );
    }
}
