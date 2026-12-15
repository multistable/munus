// SPDX-License-Identifier: Apache-2.0
//! What munus kept of a door and of a card.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CardSeen, Natural, Purpose, Text, Waking, expect};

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
/// use munus_wire::{CardKept, CardSeen, Text};
///
/// let line = r#"{"registration":"r1","name":"Sums","wakeable":true}"#;
/// let kept: CardKept = serde_json::from_str(line)?;
/// assert!(kept.card.waking.wakeable);
/// assert_eq!(serde_json::to_string(&CardKept::standing(Text::new("r1")?, kept.card))?, line);
/// assert_eq!(serde_json::to_string(&CardKept::new(Text::new("r1")?))?, r#"{"registration":"r1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CardKept {
    /// The registration whose card it is.
    pub registration: Text,
    /// The card as it stands, each thing it says a field of it.
    #[serde(flatten)]
    pub card: CardSeen,
}

/// How a kept card's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CardKept")]
struct CardKeptFields {
    /// The registration.
    registration: Text,
    /// The card as it stands.
    #[serde(flatten)]
    card: CardSeen,
}

expect::own_object!(CardKept, fields CardKeptFields, "what a card kept, which is a JSON object");

impl CardKept {
    /// Returns what munus kept of the card of `registration`, where the card says nothing.
    #[must_use]
    pub const fn new(registration: Text) -> Self {
        let card = CardSeen {
            purpose: Purpose::unsaid(),
            wait: None,
            repeat_safe: false,
            shared_state: false,
            waking: Waking {
                wakeable: false,
                arrivals_wake: false,
            },
        };
        Self::standing(registration, card)
    }

    /// Returns what munus kept of the card of `registration`, which now says `card`.
    #[must_use]
    pub const fn standing(registration: Text, card: CardSeen) -> Self {
        Self { registration, card }
    }
}
