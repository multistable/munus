// SPDX-License-Identifier: Apache-2.0
//! What the log says of a front: `front.ready`, once it has read its agent's card.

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
