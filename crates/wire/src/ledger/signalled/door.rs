// SPDX-License-Identifier: Apache-2.0
//! What munus kept of a door and of a card.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Card, Natural, Purpose, Text, Waking, expect};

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

/// What munus kept of a card: the card as it stands, whose registration it names, each thing it says
/// a field of it (§8.4, §12). A card sent again stands in place of the one before, whole, so this is
/// all the card now says: what it left out, `wakeable` among it, is no longer said.
///
/// A server before cards said what their address is for answers with the registration alone,
/// which reads as a card that says nothing.
///
/// # Examples
///
/// ```
/// use munus_wire::{Card, CardKept, Text};
///
/// let line = r#"{"registration":"r1","name":"Sums","wakeable":true}"#;
/// let kept: CardKept = serde_json::from_str(line)?;
/// assert!(kept.waking.wakeable);
/// let card: Card = serde_json::from_str(line)?;
/// assert_eq!(serde_json::to_string(&CardKept::from(card))?, line);
/// assert_eq!(serde_json::to_string(&CardKept::new(Text::new("r1")?))?, r#"{"registration":"r1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CardKept {
    /// The registration whose card it is.
    pub registration: Text,
    /// What its address is for, each thing it says a field of the card.
    #[serde(flatten)]
    pub purpose: Purpose,
    // jscpd:ignore-start: a card kept says how its runtime is reached in the fields a card says it in, read the same way
    /// The seconds its door waits for a reply, where the card states them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub wait: Option<Natural>,
    /// Whether a hand repeated is safe (§8.4, rule 9).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat_safe: bool,
    /// Whether its runtimes share state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared_state: bool,
    /// What it declares of waking what runs at its door, each declaration a field of the card.
    #[serde(flatten)]
    pub waking: Waking,
    // jscpd:ignore-end
}

/// How a kept card's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CardKept")]
struct CardKeptFields {
    /// The registration.
    registration: Text,
    /// What its address is for.
    #[serde(flatten)]
    purpose: Purpose,
    // jscpd:ignore-start: as above
    /// The wait.
    #[serde(default, deserialize_with = "expect::present")]
    wait: Option<Natural>,
    /// Whether a hand repeated is safe.
    #[serde(default)]
    repeat_safe: bool,
    /// Whether its runtimes share state.
    #[serde(default)]
    shared_state: bool,
    /// What it declares of waking.
    #[serde(flatten)]
    waking: Waking,
    // jscpd:ignore-end
}

expect::own_object!(CardKept, fields CardKeptFields, "what a card kept, which is a JSON object");

impl CardKept {
    /// Returns what munus kept of the card of `registration`, where the card says nothing.
    #[must_use]
    pub const fn new(registration: Text) -> Self {
        Self {
            registration,
            purpose: Purpose::unsaid(),
            wait: None,
            repeat_safe: false,
            shared_state: false,
            waking: Waking {
                wakeable: false,
                arrivals_wake: false,
            },
        }
    }
}

impl From<Card> for CardKept {
    /// Returns what munus kept of `card`: all of it, as it now stands.
    fn from(card: Card) -> Self {
        Self {
            registration: card.registration,
            purpose: card.purpose,
            wait: card.wait,
            repeat_safe: card.repeat_safe,
            shared_state: card.shared_state,
            waking: card.waking,
        }
    }
}
