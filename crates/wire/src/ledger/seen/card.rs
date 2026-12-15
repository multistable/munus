// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of an address's card: what the runtime that serves it says of itself.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Card, Natural, Purpose, Text, Waking, expect};

/// What a reader sees of an address's card: what its address is for, and how its runtime is reached, as the runtime that serves it said them (§8.4, §12).
///
/// It names neither the registration whose card it is, which its holder alone
/// sees, nor the principal that holds it. A card is its runtime's own word:
/// nothing here is checked, and nothing says who wrote it but the address it
/// was read at.
///
/// # Examples
///
/// ```
/// use munus_wire::{CardSeen, Seen};
///
/// let line = r#"{"card":{"name":"Sums","summary":"Answers sums.","wait":"60"}}"#;
/// let Seen::Card(seen) = serde_json::from_str(line)? else {
///     return Err("a card is seen".into());
/// };
/// assert_eq!(seen.purpose.name.as_ref().map(|name| name.as_str()), Some("Sums"));
/// assert!(!seen.repeat_safe && !seen.waking.wakeable);
/// assert_eq!(serde_json::to_string(&Seen::Card(seen))?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CardSeen {
    /// What its address is for, each thing it says a field of the card.
    #[serde(flatten)]
    pub purpose: Purpose,
    // jscpd:ignore-start: a card seen says how its runtime is reached in the fields a card says it in, read the same way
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

/// How a card seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CardSeen")]
struct CardSeenFields {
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

expect::own_object!(CardSeen, fields CardSeenFields, "a card seen, which is a JSON object");

impl CardSeen {
    /// Returns the card of `registration` that says all this says.
    #[must_use]
    pub fn card(self, registration: Text) -> Card {
        Card {
            registration,
            wait: self.wait,
            repeat_safe: self.repeat_safe,
            shared_state: self.shared_state,
            waking: self.waking,
            purpose: self.purpose,
        }
    }
}

impl From<Card> for CardSeen {
    /// Returns what is seen of `card`: all it says, and not whose it is.
    fn from(card: Card) -> Self {
        Self {
            purpose: card.purpose,
            wait: card.wait,
            repeat_safe: card.repeat_safe,
            shared_state: card.shared_state,
            waking: card.waking,
        }
    }
}
