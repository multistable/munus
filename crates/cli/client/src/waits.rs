// SPDX-License-Identifier: Apache-2.0
//! A wait that names what it waits for: until what it reads ends or has a question open, or, for a
//! task, until it changes past what its waiter saw.

use std::time::Duration;

use wire::{Position, Read, Text, Until, Waited};

use crate::Client;
use crate::failure::{Class, Failure, Withheld};
use crate::server::route;

impl Client {
    /// Waits as [`Client::wait`] does, until what `read` names has ended or, where `until` is
    /// [`Until::Asked`], has a question open, whoever asked it, which it answers `asked`.
    ///
    /// # Errors
    ///
    /// As [`Client::wait`].
    pub fn wait_until(
        &self,
        space: &Text,
        read: &Read,
        seconds: u16,
        until: Until,
    ) -> Result<Waited, Failure> {
        let asked = if until == Until::Asked {
            "&until=asked"
        } else {
            ""
        };
        self.held(space, read, seconds, asked)
    }

    /// Waits on the task `read` names until it changes past what its caller saw: `joined` messages
    /// joined to it and the position `position`. Whoever sees the task may wait so, its holder for
    /// the reply to a question it asked. Answered `changed` where a
    /// message joined it past those or it reads in another position, `ended` where it ended, or
    /// `not_ended` once `seconds` pass; at once where it already changed, so that a reply that
    /// came between two waits is never lost.
    ///
    /// # Errors
    ///
    /// As [`Client::wait`].
    pub fn wait_changed(
        &self,
        space: &Text,
        read: &Read,
        seconds: u16,
        (joined, position): (usize, Position),
    ) -> Result<Waited, Failure> {
        let position = (serde_json::to_value(position).ok())
            .and_then(|word| word.as_str().map(str::to_owned))
            .unwrap_or_default();
        let past = format!("&until=changed&joined={joined}&position={position}");
        self.held(space, read, seconds, &past)
    }

    /// Waits on what `read` names for `seconds`, with `more` after its route's `seconds`.
    fn held(&self, space: &Text, read: &Read, seconds: u16, more: &str) -> Result<Waited, Failure> {
        if seconds > Self::LONGEST_WAIT {
            return Err(Failure::of(Class::Withheld(Withheld::TooLong)));
        }
        let waits = route(space, "waits");
        self.sent(
            |left| format!("{waits}?seconds={}{more}", left.as_secs()),
            read,
            Duration::from_secs(u64::from(seconds)),
        )
    }
}
