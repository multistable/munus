// SPDX-License-Identifier: Apache-2.0
//! The door's port: what the plane asks of what rings a registration's door (§8.4).
//!
//! The plane records a hand, then rings the door ([`Door::ring`]) with a bell: the bell's bytes,
//! as the wire spells them, at the door's URL, within the time left until a reply counts for
//! nothing. What rings it answers what the door said ([`Rang::Answered`]), the body of an answer
//! of status 200, which the plane reads as its reply; or why there is none ([`Unrung`]): an answer
//! of another status, no answer in time, an answer too large, an address it refuses to call, or a
//! credential it could not read. A door that gives no reply is not rung again for the hand: its
//! wait runs out, as the plane's courier records (§8.4, rules 2 and 8).
//!
//! Before a door is opened, the plane asks whether a bell may ever be rung at its URL
//! ([`Door::admits`]), so that a door no bell can reach is refused as it opens, never charged as a
//! door that does not answer.
//!
//! The port carries bytes and the door's URL, never a type of the wire, so that what rings a door
//! neither reads nor writes the published spelling.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

/// What [`Door::ring`] answers: a future the plane awaits.
pub type Ringing<'a> = Pin<Box<dyn Future<Output = Rang> + Send + 'a>>;

/// What rings a registration's door.
pub trait Door: Send + Sync {
    /// Rings the door at `url` with `bell`, the bell's bytes, within `within`, and answers what
    /// it said.
    fn ring<'a>(&'a self, url: &'a str, bell: &'a str, within: Duration) -> Ringing<'a>;

    /// Says whether a bell may ever be rung at `url`, as far as can be told without calling it.
    ///
    /// # Errors
    ///
    /// Words that say why no bell is ever rung there.
    fn admits(&self, url: &str) -> Result<(), String>;
}

/// What a door said to a bell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rang {
    /// It answered with status 200: the body, which the plane reads as its reply.
    Answered(Vec<u8>),
    /// It gave no reply, and why.
    Unanswered(Unrung),
}

/// Why a door gave no reply to a bell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unrung {
    /// It answered with this status, not 200: a redirect among them, never followed.
    Status(u16),
    /// No whole answer came within the time given.
    TimedOut,
    /// No connection was made.
    Unreached,
    /// The answer's body was past the cap.
    TooLarge,
    /// The connection broke, or what came back was no HTTP answer.
    Broken,
    /// The door's URL is one that is never called, or names an address that is refused, or a
    /// server it does not trust: in words that say which.
    Refused(String),
    /// The credential that a bell carries could not be read: in words that say which.
    Credential(String),
}
