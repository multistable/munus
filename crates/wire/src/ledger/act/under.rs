// SPDX-License-Identifier: Apache-2.0
//! The hold an act says it is made under.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// The hold an act is made under, as its author's runtime knows it: the registration its take of the seat was answered with, and that registration's incarnation (§3.3, rule 3).
///
/// # Examples
///
/// ```
/// use munus_wire::{Natural, Text, Under};
///
/// let mut under = Under::new(Text::new("hold-1")?);
/// under.incarnation = Some(Natural::from(2));
/// assert_eq!(serde_json::to_string(&under)?, r#"{"hold":"hold-1","incarnation":"2"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Under {
    /// The hold, by its id: an act is refused `not_holder` where it is no live registration of its author's that covers the seat the act is made as.
    pub hold: Text,
    /// The incarnation its runtime holds it at, as the receipt of its take says: an act is refused `superseded` where the registration is at another. Absent where the receipt said none, and then the hold alone is judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub incarnation: Option<Natural>,
}

/// How the fields of the hold an act is made under are read.
#[derive(Deserialize)]
#[serde(remote = "Under")]
struct UnderFields {
    /// The hold.
    hold: Text,
    /// The incarnation, where it says one.
    #[serde(default, deserialize_with = "expect::present")]
    incarnation: Option<Natural>,
}

expect::own_object!(Under, fields UnderFields, "the hold an act is made under, which is a JSON object");

impl Under {
    /// Returns the hold `hold`, at no incarnation said.
    #[must_use]
    pub const fn new(hold: Text) -> Self {
        Self {
            hold,
            incarnation: None,
        }
    }
}
