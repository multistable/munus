// SPDX-License-Identifier: Apache-2.0
//! A bell rung at a door (§8.4, rule 1): a hand that a landed pass recorded ([`Pass::bells`]),
//! its bell spelled as the wire spells it (`wire::Bell`), rung through the door's port within the
//! time left until a reply counts for nothing, and the door's reply, read as the wire reads one
//! (`wire::Rung::read`), taken as [`Machine::reply`] takes it.
//!
//! A hand is recorded, then rung, so a ring that fails, or a door that gives no reply, leaves the
//! hand to run out at its wait, which the courier records (§8.4, rules 2 and 8). A hand whose time
//! has passed by the store's clock is not rung. The ring decides nothing: whether the reply counts,
//! and what it makes, are the kernel's, through the reply.
//!
//! [`Pass::bells`]: crate::Pass::bells

use std::time::Duration;

use door::{Door, Rang, Unrung};
use kernel::seats::door::Replying;
use kernel::shape::ask::Replied;
use kernel::shape::hand::{Carries, Outstanding, Reply};
use store::{Anchor, Beside, Ledger};
use wire::{Bell, Natural, Text};

use crate::machine::{Failed, Machine};

mod call;

pub use call::Called;

/// What came of a bell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rung {
    /// The door replied, and the kernel took the reply as this.
    Replied(Box<Replied>),
    /// The door gave no reply: what came instead.
    Unreplied(Unreplied),
}

/// What came of a bell that the door gave no reply to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unreplied {
    /// The hand's time had passed by the store's clock, so it was not rung.
    Late,
    /// The door answered with status 200, and its body is no reply.
    Garbled,
    /// The door gave no answer of status 200: why.
    Door(Unrung),
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Rings the door of `hand` through `door`, and takes its reply.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a hand that carries a task's content; a fault, where the hand
    /// names a text the wire does not carry; and whatever [`Machine::reply`] and the store's time
    /// fail with.
    pub async fn ring<D: Door + ?Sized>(
        &self,
        door: &D,
        hand: &Outstanding,
    ) -> Result<Rung, Failed> {
        if hand.carries == Carries::Push {
            return Err(Failed::NotBuilt(
                "a hand that carries a task's content to its door".to_owned(),
            ));
        }
        let now = self.store.time().await.map_err(Failed::Store)?;
        let Some(left) = hand
            .counts_until
            .0
            .checked_sub(now.0)
            .filter(|left| *left > 0)
        else {
            return Ok(Rung::Unreplied(Unreplied::Late));
        };
        let bell = spelled(hand)?;
        let answer = match door
            .ring(&hand.door.address.0, &bell, Duration::from_secs(left))
            .await
        {
            Rang::Answered(body) => body,
            Rang::Unanswered(why) => return Ok(Rung::Unreplied(Unreplied::Door(why))),
        };
        let Some(reply) = wire::Rung::read(&answer) else {
            return Ok(Rung::Unreplied(Unreplied::Garbled));
        };
        let replying = Replying {
            door: hand.door.registration.clone(),
            hand: hand.id.clone(),
            task: hand.task.clone(),
            answer: Some(match reply {
                wire::Reply::Taken => Reply::Taken,
                wire::Reply::Refused => Reply::Refused,
                wire::Reply::Gone => Reply::Gone,
                // A reply this build does not know is no reply, as one the wire cannot read is
                // (§8.4, rule 2): the hand runs out at its wait.
                _ => return Ok(Rung::Unreplied(Unreplied::Garbled)),
            }),
        };
        Ok(Rung::Replied(Box::new(self.reply(&replying).await?)))
    }
}

/// Returns the bell of `hand`, as the wire spells it.
///
/// # Errors
///
/// A fault, where the hand names a text the wire does not carry.
fn spelled(hand: &Outstanding) -> Result<String, Failed> {
    let text = |value: &str| {
        Text::new(value).map_err(|error| Failed::Fault(format!("a bell's text `{value}`: {error}")))
    };
    let bell = Bell::new(
        text(&hand.id.0)?,
        text(&hand.task.0)?,
        text(&format!("{}/{}", hand.key.role.0, hand.key.point.0))?,
        Natural::from(u64::from(hand.attempt)),
        Natural::from(hand.counts_until.0),
    );
    serde_json::to_string(&bell).map_err(|error| Failed::Fault(format!("a bell: {error}")))
}
