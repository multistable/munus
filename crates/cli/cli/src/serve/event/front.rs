// SPDX-License-Identifier: Apache-2.0
//! What the log says of a front: `front.ready`, once it has read its agent's card; and
//! `front.through`, once munus took an act of the front's that one of its limits held back.

use serde_json::{Map, Value, json};

/// What `front.ready` says: the agent's name as its card gives it, the binding it is called in,
/// and the seat the front attends for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontReady {
    /// The agent's name, as its card gives it.
    pub card: String,
    /// The binding its interface is called in, as the card names it.
    pub binding: String,
    /// The seat attended.
    pub seat: String,
    /// How many of its tasks the front holds at the agent at once.
    pub at_once: u16,
}

impl FrontReady {
    /// Writes its fields into `value`, in their order: the card's name, the binding, the seat, and
    /// the bound, a count written as text.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("card".to_owned(), json!(self.card));
        value.insert("binding".to_owned(), json!(self.binding));
        value.insert("seat".to_owned(), json!(self.seat));
        value.insert("at_once".to_owned(), json!(self.at_once.to_string()));
    }
}

/// What `front.through` says: the seat the front attends, and the note of what munus took at last,
/// which one of its limits had held back: the task and the act, never what the act says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontThrough {
    /// The seat attended.
    pub seat: String,
    /// The front's own words of what went through: ids and states only.
    pub note: String,
}

impl FrontThrough {
    /// Writes its fields into `value`, in their order: the seat, then the note.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("seat".to_owned(), json!(self.seat));
        value.insert("note".to_owned(), json!(self.note));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::FrontReady;

    /// Returns the front of the agent `Translator`, ready at `agent/translator`.
    pub fn fronted() -> FrontReady {
        FrontReady {
            card: "Translator".to_owned(),
            binding: "JSONRPC".to_owned(),
            seat: "agent/translator".to_owned(),
            at_once: 4,
        }
    }
}
