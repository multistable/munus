// SPDX-License-Identifier: Apache-2.0
//! A bell, as munus rings a door over HTTP, and the reply a door gives it.
//!
//! The specification settles what a bell names and leaves its transport open (§8.4). Until its
//! next version settles that, munus rings a door with a `POST` to the door's URL whose body is a
//! [`Bell`] as JSON, and takes as its reply the body of an answer of status 200 that reads as a
//! [`Rung`]. Any other answer, or none, is no reply ([`Rung::read`]). Both shapes are munus's own,
//! outside what the specification's conformance covers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// A bell: what munus rings a door with for one hand, which carries nothing the task says
/// (§8.4, rule 1).
///
/// It names the hand, which a door may take as the bell's own id, since a bell rung again for one
/// hand names the hand again; the task; the task's address, the seat `<role>/<key>` it waits at;
/// the attempt, the count of hands made for the task at that door, from 1; and the time by which
/// a reply counts, in the store's seconds, past which the plane counts it for nothing. The two
/// numbers travel as a [`Natural`], a string.
///
/// # Examples
///
/// ```
/// use munus_wire::{Bell, Natural, Text};
///
/// let text = |text: &str| Text::new(text).unwrap();
/// let bell = Bell::new(text("h1"), text("t1"), text("prebind/d7"), Natural::from(1), Natural::from(1_800_000_030));
/// let line = serde_json::to_string(&bell)?;
/// assert_eq!(line, r#"{"hand":"h1","task":"t1","address":"prebind/d7","attempt":"1","counts_until":"1800000030"}"#);
/// assert_eq!(serde_json::from_str::<Bell>(&line)?, bell);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Bell {
    /// The hand, which a bell rung again names again.
    pub hand: Text,
    /// The task handed.
    pub task: Text,
    /// The seat the task waits at, `<role>/<key>`.
    pub address: Text,
    /// The count of hands made for the task at the door, from 1.
    pub attempt: Natural,
    /// The time by which a reply counts, in the store's seconds.
    pub counts_until: Natural,
}

/// How a bell's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Bell")]
struct BellFields {
    /// The hand.
    hand: Text,
    /// The task.
    task: Text,
    /// The seat the task waits at.
    address: Text,
    /// The attempt.
    attempt: Natural,
    /// The time by which a reply counts.
    counts_until: Natural,
}

expect::own_object!(Bell, fields BellFields, "a bell, which is a JSON object");

impl Bell {
    /// Returns the bell of the hand `hand` for the task `task` at `address`, its attempt
    /// `attempt`, whose reply counts until `counts_until`.
    #[must_use]
    pub const fn new(
        hand: Text,
        task: Text,
        address: Text,
        attempt: Natural,
        counts_until: Natural,
    ) -> Self {
        Self {
            hand,
            task,
            address,
            attempt,
            counts_until,
        }
    }
}

/// A door's reply to a bell (§8.4, rule 2): `taken`, the runtime takes the task; `refused`, it
/// declines it; `gone`, the task's key is gone at that door, which is never rung for it again
/// while the registration lives.
///
/// # Examples
///
/// ```
/// use munus_wire::Reply;
///
/// assert_eq!(serde_json::to_string(&Reply::Gone)?, r#""gone""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// The runtime takes the task.
    Taken,
    /// The runtime declines it.
    Refused,
    /// The task's key is gone at the door.
    Gone,
}

impl Reply {
    /// Every reply, in the specification's order.
    pub const ALL: [Self; 3] = [Self::Taken, Self::Refused, Self::Gone];
}

/// What a door answers a bell with, as the body of an answer of status 200: its reply.
///
/// # Examples
///
/// ```
/// use munus_wire::{Reply, Rung};
///
/// assert_eq!(Rung::read(br#"{"reply":"taken"}"#), Some(Reply::Taken));
/// assert_eq!(Rung::read(br#"{"reply":"later"}"#), None);
/// assert_eq!(Rung::read(b"taken"), None);
/// assert_eq!(serde_json::to_string(&Rung::new(Reply::Refused))?, r#"{"reply":"refused"}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Rung {
    /// The reply.
    pub reply: Reply,
}

/// How a door's answer's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Rung")]
struct RungFields {
    /// The reply.
    reply: Reply,
}

expect::own_object!(Rung, fields RungFields, "a door's reply, which is a JSON object");

impl Rung {
    /// Returns the answer that replies `reply`.
    #[must_use]
    pub const fn new(reply: Reply) -> Self {
        Self { reply }
    }

    /// Returns the reply that `body`, the body of a door's answer of status 200, gives: none
    /// where it is no answer of this shape, as an unknown reply, or a body that is no JSON, which
    /// is no reply (§8.4, rule 2).
    #[must_use]
    pub fn read(body: &[u8]) -> Option<Reply> {
        serde_json::from_slice::<Self>(body)
            .ok()
            .map(|rung| rung.reply)
    }
}
