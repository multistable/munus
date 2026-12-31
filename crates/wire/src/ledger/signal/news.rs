// SPDX-License-Identifier: Apache-2.0
//! A cursor for what came back, as a runtime sends it: the last item of its seat's news that it has
//! shown its agent, by the mark that item carried.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AgentSeat, Text, expect};

/// A cursor for what came back, made as an agent's seat: its runtime reports that it has shown its
/// agent the seat's news through an item, after the showing (§4.6).
///
/// It moves the position shown at the seat to just past that item, and never
/// back, so one made again changes nothing. A mark that no item of the seat's
/// news carries now is refused `malformed`.
///
/// # Examples
///
/// ```
/// use munus_wire::{AgentSeat, News, Text};
///
/// let news: News = serde_json::from_str(r#"{"as":{"seat":"agent/ana"},"mark":"n1"}"#)?;
/// assert_eq!(news, News::new(AgentSeat::new(Text::new("agent/ana")?), Text::new("n1")?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct News {
    /// The agent's seat it is made as, whose registration reports it (§2, §4.6).
    #[serde(rename = "as")]
    pub made_as: AgentSeat,
    /// The `mark` of the last item of `news` shown, as the read of the seat's news gave it.
    pub mark: Text,
}

/// How the fields of a cursor for what came back are read.
#[derive(Deserialize)]
#[serde(remote = "News")]
struct NewsFields {
    /// The seat it is made as.
    #[serde(rename = "as")]
    made_as: AgentSeat,
    /// The mark of the last item shown.
    mark: Text,
}

expect::own_object!(News, fields NewsFields, "a cursor for what came back, which is a JSON object");

impl News {
    /// Returns the cursor made as `made_as` that says its seat's news was shown through the item
    /// that carried `mark`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{AgentSeat, News, Text};
    ///
    /// let news = News::new(AgentSeat::new(Text::new("agent/ana")?), Text::new("n1")?);
    /// assert_eq!(news.mark.as_str(), "n1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(made_as: AgentSeat, mark: Text) -> Self {
        Self { made_as, mark }
    }
}
