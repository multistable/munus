// SPDX-License-Identifier: Apache-2.0
//! A wake's call, as munus makes it at a door over HTTP, and the answer a door gives it.
//!
//! The specification settles what a wake's call names and leaves its transport open (§8.4, rule
//! 7). Until its next version settles that, munus calls a door as it rings one: a `POST` to the
//! door's URL whose body is a [`Call`] as JSON, and it takes as the door's answer the body of an
//! answer of status 200 that reads as [`Called`]. Any other answer, or none, is none
//! ([`Called::read`]), and the address is called again on the door's schedule, for 24 hours at most
//! after a wake was asked. A call is no [`Bell`](crate::Bell): a door that answers bells alone reads one as no bell, and
//! answers none. Both shapes are munus's own, outside what the specification's conformance covers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, Text, expect};

/// A wake's call: what munus makes at a door to wake what runs there for what arrived at its
/// address, which carries nothing that was said (§8.4, rule 7).
///
/// It names the last arrival the call is for, of those that owed a wake there: the task a send
/// opened, or a message that joined a task, its sender's or its holder's; a door does not take it as
/// the call's own id, since a repeated call may carry another name, that of what arrived since. Then
/// the address, the seat `<role>/<key>` it came to; the attempt, the count of the calls at that
/// address since its schedule of retries last started, from 1; and the time by which an answer
/// counts, in the store's seconds, past which the plane counts it for nothing. The two numbers travel as a
/// [`Natural`], a string.
///
/// # Examples
///
/// ```
/// use munus_wire::{Call, Natural, Text};
///
/// let text = |text: &str| Text::new(text).unwrap();
/// let call = Call::new(text("t1"), text("review/c7"), Natural::from(1), Natural::from(1_800_000_030));
/// let line = serde_json::to_string(&call)?;
/// assert_eq!(line, r#"{"wake":"t1","address":"review/c7","attempt":"1","counts_until":"1800000030"}"#);
/// assert_eq!(serde_json::from_str::<Call>(&line)?, call);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Call {
    /// The last arrival the call is for, of those that owed a wake there: the task a send opened, or
    /// the message that joined one. A repeated call may name another, which arrived since.
    pub wake: Text,
    /// The seat what owed the wake came to, `<role>/<key>`.
    pub address: Text,
    /// The count of the calls at the address since its schedule of retries last started, from 1.
    pub attempt: Natural,
    /// The time by which an answer counts, in the store's seconds.
    pub counts_until: Natural,
}

/// How a call's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Call")]
struct CallFields {
    /// The wake.
    wake: Text,
    /// The seat what owed the wake came to.
    address: Text,
    /// The attempt.
    attempt: Natural,
    /// The time by which an answer counts.
    counts_until: Natural,
}

expect::own_object!(Call, fields CallFields, "a wake's call, which is a JSON object");

impl Call {
    /// Returns the call of the wake owed to the task `wake` at `address`, its attempt `attempt`,
    /// whose answer counts until `counts_until`.
    #[must_use]
    pub const fn new(wake: Text, address: Text, attempt: Natural, counts_until: Natural) -> Self {
        Self {
            wake,
            address,
            attempt,
            counts_until,
        }
    }
}

/// A door's answer to a wake's call (§8.4, rule 7): `ok`, a turn will run. Any other answer is
/// none.
///
/// # Examples
///
/// ```
/// use munus_wire::Answer;
///
/// assert_eq!(serde_json::to_string(&Answer::Ok)?, r#""ok""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Answer {
    /// A turn will run.
    Ok,
}

impl Answer {
    /// Every answer, in the specification's order.
    pub const ALL: &'static [Self] = &[Self::Ok];
}

/// What a door answers a wake's call with, as the body of an answer of status 200: its answer,
/// under the key a bell's reply has.
///
/// # Examples
///
/// ```
/// use munus_wire::{Answer, Called};
///
/// assert_eq!(Called::read(br#"{"reply":"ok"}"#), Some(Answer::Ok));
/// assert_eq!(Called::read(br#"{"reply":"taken"}"#), None);
/// assert_eq!(Called::read(b"ok"), None);
/// assert_eq!(serde_json::to_string(&Called::new(Answer::Ok))?, r#"{"reply":"ok"}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Called {
    /// The answer.
    pub reply: Answer,
}

/// How a door's answer to a call is read.
#[derive(Deserialize)]
#[serde(remote = "Called")]
struct CalledFields {
    /// The answer.
    reply: Answer,
}

expect::own_object!(Called, fields CalledFields, "a door's answer to a wake's call, which is a JSON object");

impl Called {
    /// Returns the door's answer `reply`.
    #[must_use]
    pub const fn new(reply: Answer) -> Self {
        Self { reply }
    }

    /// Returns the answer that `body`, the body of a door's answer of status 200 to a call, gives:
    /// none where it is no answer of this shape, as a bell's reply, an unknown answer, or a body
    /// that is no JSON, which is no answer (§8.4, rule 7).
    #[must_use]
    pub fn read(body: &[u8]) -> Option<Answer> {
        serde_json::from_slice::<Self>(body)
            .ok()
            .map(|called| called.reply)
    }
}
