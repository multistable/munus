// SPDX-License-Identifier: Apache-2.0
//! An act's literal retry as a client keeps it: what names the act at its server, and the bytes it was first sent as (§9, clause 3).

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Act, Text, expect};

/// An act's literal retry, as every client writes and reads it, so that a later process, of any
/// client, sends it again: its server, the principal it was made by, its space, its id, and the
/// bytes it was first sent as, which a retry sends again byte for byte (§9, clause 3).
///
/// It is one JSON object of those five, in that order, as the JSON library writes it: `server`,
/// the server's URL in its one written form, `<scheme>://<host>:<port>`, which each client makes
/// of the URL it was given; `principal`, left out where the client stated none, and read as none
/// where it is `null`; `space`; `id`; and `body`, the act's bytes as a text. A `body` that is no
/// act, or an act of another id than `id`, is refused; a field this version does not know is
/// ignored, as a digest that a client of an earlier release kept beside the body, which the body
/// gives again. It holds the act whole, the message's content among it, so its `Debug` leaves the
/// body out.
///
/// # Examples
///
/// ```
/// use munus_wire::{Retry, Text};
///
/// let text = |text: &str| Text::new(text).unwrap();
/// let body = text(r#"{"id":"a1","act":"attend","as":"owner","declared":[]}"#);
/// let retry = Retry::new(text("http://127.0.0.1:7117"), None, text("dev"), text("a1"), body);
/// let line = serde_json::to_string(&retry)?;
/// assert_eq!(line, r#"{"server":"http://127.0.0.1:7117","space":"dev","id":"a1","body":"{\"id\":\"a1\",\"act\":\"attend\",\"as\":\"owner\",\"declared\":[]}"}"#);
/// assert_eq!(serde_json::from_str::<Retry>(&line)?, retry);
///
/// let other = line.replace(r#""id":"a1","body""#, r#""id":"a2","body""#);
/// assert!(serde_json::from_str::<Retry>(&other).is_err());
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "RetryLine")]
#[non_exhaustive]
pub struct Retry {
    /// The URL of the server the act was sent to, in its one written form, `<scheme>://<host>:<port>`.
    pub server: Text,
    /// The principal the act was made by, where its client stated one, to which its id is scoped (§9, clause 3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub principal: Option<Text>,
    /// The space the act was sent to.
    pub space: Text,
    /// The act's id, which its author's client made before it was first sent.
    pub id: Text,
    /// The bytes the act was first sent as, as a text.
    pub body: Text,
}

/// A retry, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Retry")]
struct RetryLine {
    /// The URL of the server the act was sent to, in its one written form, `<scheme>://<host>:<port>`.
    server: Text,
    /// The principal the act was made by, where its client stated one, to which its id is scoped (§9, clause 3).
    #[serde(default)]
    principal: Option<Text>,
    /// The space the act was sent to.
    space: Text,
    /// The act's id, which its author's client made before it was first sent.
    id: Text,
    /// The bytes the act was first sent as, as a text.
    body: Text,
}

expect::own_object!(Retry, checked RetryLine, "a retry, which is a JSON object");

impl TryFrom<RetryLine> for Retry {
    type Error = String;

    fn try_from(line: RetryLine) -> Result<Self, String> {
        let act: Act = serde_json::from_str(line.body.as_str())
            .map_err(|said| format!("the retry's `body` is not an act: {said}"))?;
        if act.id != line.id {
            return Err(format!(
                "the retry's `body` is the act `{}`, and its `id` is `{}`",
                act.id.as_str(),
                line.id.as_str()
            ));
        }
        Ok(Self {
            server: line.server,
            principal: line.principal,
            space: line.space,
            id: line.id,
            body: line.body,
        })
    }
}

impl fmt::Debug for Retry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Retry")
            .field("server", &self.server)
            .field("principal", &self.principal)
            .field("space", &self.space)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Retry {
    /// Returns the retry of the act whose bytes are `body`, of the id `id`, sent to the space
    /// `space` of the server `server`, by `principal` where its client stated one.
    #[must_use]
    pub const fn new(
        server: Text,
        principal: Option<Text>,
        space: Text,
        id: Text,
        body: Text,
    ) -> Self {
        Self {
            server,
            principal,
            space,
            id,
            body,
        }
    }
}
