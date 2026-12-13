// SPDX-License-Identifier: Apache-2.0
//! What munus kept of a door and of a card.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// What munus kept of a door: the door as it stands, its wait and its hands at once as the plane
/// settled them, and how many tasks waiting under its registration it made due to be handed
/// (§8.4, rule 2).
///
/// # Examples
///
/// ```
/// use munus_wire::{DoorKept, Natural, Text};
///
/// let kept = DoorKept::new(Text::new("r1")?, Text::new("http://door.example/bell")?, Natural::from(30), Natural::from(1), Natural::from(2));
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"registration":"r1","url":"http://door.example/bell","wait":"30","at_once":"1","woken":"2"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct DoorKept {
    /// The registration whose door it is.
    pub registration: Text,
    /// Where the plane rings it.
    pub url: Text,
    /// The seconds a hand waits for a reply.
    pub wait: Natural,
    /// How many hands it has outstanding at once, at most.
    pub at_once: Natural,
    /// How many tasks waiting under the registration it made due to be handed.
    pub woken: Natural,
}

/// How a kept door's fields are read.
#[derive(Deserialize)]
#[serde(remote = "DoorKept")]
struct DoorKeptFields {
    /// The registration.
    registration: Text,
    /// The URL.
    url: Text,
    /// The wait.
    wait: Natural,
    /// The hands at once.
    at_once: Natural,
    /// The tasks woken.
    woken: Natural,
}

expect::own_object!(DoorKept, fields DoorKeptFields, "what a door kept, which is a JSON object");

impl DoorKept {
    /// Returns what munus kept of the door of `registration` at `url`, its wait `wait` and its
    /// hands at once `at_once`, having woken `woken` tasks.
    #[must_use]
    pub const fn new(
        registration: Text,
        url: Text,
        wait: Natural,
        at_once: Natural,
        woken: Natural,
    ) -> Self {
        Self {
            registration,
            url,
            wait,
            at_once,
            woken,
        }
    }
}

/// What munus kept of a card: the registration whose card it is.
///
/// # Examples
///
/// ```
/// use munus_wire::{CardKept, Text};
///
/// assert_eq!(serde_json::to_string(&CardKept::new(Text::new("r1")?))?, r#"{"registration":"r1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CardKept {
    /// The registration whose card it is.
    pub registration: Text,
}

/// How a kept card's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CardKept")]
struct CardKeptFields {
    /// The registration.
    registration: Text,
}

expect::own_object!(CardKept, fields CardKeptFields, "what a card kept, which is a JSON object");

impl CardKept {
    /// Returns what munus kept of the card of `registration`.
    #[must_use]
    pub const fn new(registration: Text) -> Self {
        Self { registration }
    }
}
