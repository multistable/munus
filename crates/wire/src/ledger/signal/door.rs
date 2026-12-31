// SPDX-License-Identifier: Apache-2.0
//! A registration's door and its card, as its runtime sends them: how the plane reaches it, and
//! what it says of itself (§3.4, §8.4, §12).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::card::Purpose;
use crate::{Natural, Text, expect};

/// A door opened on a registration: the URL the plane rings it at, with the wait for a reply and
/// the hands at once it states (§3.4; §8.4, rules 2 and 4).
///
/// Only the registration's own principal opens its door. A door names neither wait nor hands at
/// once where it leaves them to its card and the plane: the card's wait, else 30 seconds, never
/// past 300; one hand at once. A door opened again stands in place of the one before. A door
/// rings a bell; one that carries a task's content is not built.
///
/// # Examples
///
/// ```
/// use munus_wire::{Door, Natural, Text};
///
/// let door: Door = serde_json::from_str(r#"{"registration":"r1","url":"http://door.example/bell","wait":"30"}"#)?;
/// assert_eq!(door, Door::new(Text::new("r1")?, Text::new("http://door.example/bell")?, Some(Natural::from(30)), None));
/// assert_eq!(serde_json::to_string(&door)?, r#"{"registration":"r1","url":"http://door.example/bell","wait":"30"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Door {
    /// The registration whose door it is, by its id.
    pub registration: Text,
    /// Where the plane rings it.
    pub url: Text,
    /// The seconds a hand waits for a reply, where the door states them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub wait: Option<Natural>,
    /// How many hands it has outstanding at once, at most, where the door states it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub at_once: Option<Natural>,
}

/// How a door's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Door")]
struct DoorFields {
    /// The registration.
    registration: Text,
    /// The URL.
    url: Text,
    /// The wait.
    #[serde(default, deserialize_with = "expect::present")]
    wait: Option<Natural>,
    /// The hands at once.
    #[serde(default, deserialize_with = "expect::present")]
    at_once: Option<Natural>,
}

expect::own_object!(Door, fields DoorFields, "a door, which is a JSON object");

impl Door {
    /// Returns the door of `registration` at `url`, with the wait and the hands at once it states.
    #[must_use]
    pub const fn new(
        registration: Text,
        url: Text,
        wait: Option<Natural>,
        at_once: Option<Natural>,
    ) -> Self {
        Self {
            registration,
            url,
            wait,
            at_once,
        }
    }
}

/// A registration's card: what its runtime says of itself (§8.4, §12): the wait its door states
/// for a reply, whether a hand repeated is safe, whether its runtimes share state, whether what
/// runs at its door may be woken, and whether arrivals at its seat wake it (§8.4, rule 7); and what
/// its address is for, in words of its runtime's own that the plane keeps and never reads.
///
/// A card that says none of these is a runtime whose hands are not safe to repeat, whose runtimes
/// keep no state in common, and which is never woken. A card sent again stands in place of the
/// one before, whole: what it leaves out is no longer said. A wake is owed only where the card says the runtime may be woken: a door that
/// answers bells alone, and no wake's call, does not say so. A card that says arrivals wake its
/// runtime and that it may not be woken is not built.
///
/// # Examples
///
/// ```
/// use munus_wire::{Card, Text};
///
/// let card: Card = serde_json::from_str(r#"{"registration":"r1","repeat_safe":true}"#)?;
/// assert!(card.repeat_safe);
/// assert_eq!(serde_json::to_string(&card)?, r#"{"registration":"r1","repeat_safe":true}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Card {
    /// The registration whose card it is, by its id.
    pub registration: Text,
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
    /// What its address is for, each thing it says a field of the card.
    #[serde(flatten)]
    pub purpose: Purpose,
}

/// What a card declares of waking what runs at its door, its two declarations (§8.4, rule 7):
/// whether it may be woken, and whether each arrival at its seat wakes it, the two its JSON writes
/// as fields of the card. A card that declares neither is never woken; one that declares arrivals
/// wake it and that it may not be woken, the machine does not build. They are the specification's
/// two, and it may come to have another, so the type may grow: a program makes one from
/// [`Waking::default`], which declares neither, and sets the fields it wants.
///
/// # Examples
///
/// ```
/// use munus_wire::{Card, Waking};
///
/// let card: Card = serde_json::from_str(r#"{"registration":"r1","wakeable":true}"#)?;
/// let mut waking = Waking::default();
/// waking.wakeable = true;
/// assert_eq!(card.waking, waking);
/// assert!(card.waking.wakeable && !card.waking.arrivals_wake);
/// assert_eq!(serde_json::to_string(&card)?, r#"{"registration":"r1","wakeable":true}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct Waking {
    /// Whether what runs at its door may be woken (§8.4, rule 7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wakeable: bool,
    /// Whether each arrival at its seat wakes what runs at its door, where it may be woken (§8.4,
    /// rule 7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub arrivals_wake: bool,
}

/// How a card's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Card")]
struct CardFields {
    /// The registration.
    registration: Text,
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
    /// What its address is for.
    #[serde(flatten)]
    purpose: Purpose,
}

expect::own_object!(Card, fields CardFields, "a card, which is a JSON object");

impl Card {
    /// Returns the card of `registration`, stating `wait`, neither repeat-safe nor sharing state,
    /// never woken, and saying nothing of what its address is for.
    #[must_use]
    pub const fn new(registration: Text, wait: Option<Natural>) -> Self {
        Self {
            registration,
            wait,
            repeat_safe: false,
            shared_state: false,
            waking: Waking {
                wakeable: false,
                arrivals_wake: false,
            },
            purpose: Purpose::unsaid(),
        }
    }
}
