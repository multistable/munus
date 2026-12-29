// SPDX-License-Identifier: Apache-2.0
//! A wake's call at a door (§8.4, rule 7): a call that a landed pass recorded ([`Pass::calls`]),
//! spelled as the wire spells it (`wire::Call`), made through the door's port within the time
//! left until an answer counts, and the door's answer, read as the wire reads one
//! (`wire::Called::read`): an `ok`, taken as [`Machine::woke`] takes it.
//!
//! The port carries a call's bytes as it carries a bell's, by the bell's stopgap transport: a
//! POST of JSON, answered `200` with a body. A call is recorded, then made, so a call that fails,
//! or a door that gives no answer, leaves what it was made for owed, to be called for again at the
//! next attempt, which the courier records. A call whose time has passed by the store's clock
//! is not made. The call decides nothing: whether an `ok` counts, and what it makes, are the
//! kernel's.
//!
//! [`Pass::calls`]: crate::Pass::calls

use std::time::Duration;

use door::{Door, Rang};
use kernel::seats::door::Woke;
use kernel::shape::ask::Replied;
use kernel::shape::hand::Call;
use store::{Anchor, Beside, Ledger};
use wire::{Natural, Text};

use crate::machine::{Failed, Machine};
use crate::ring::Unreplied;

/// What came of a wake's call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Called {
    /// The door answered `ok`, and the kernel took it as this.
    Woke(Box<Replied>),
    /// The door gave no answer: what came instead.
    Unanswered(Unreplied),
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Makes the wake's call `call` at its door through `door`, and takes its answer.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: a fault, where the call names a text the wire does not carry; and whatever
    /// [`Machine::woke`] and the store's time fail with.
    pub async fn call<D: Door + ?Sized>(&self, door: &D, call: &Call) -> Result<Called, Failed> {
        let now = self.store.time().await.map_err(Failed::Store)?;
        let Some(left) = (call.counts_until.0.checked_sub(now.0)).filter(|left| *left > 0) else {
            return Ok(Called::Unanswered(Unreplied::Late));
        };
        let spelled = spelled(call)?;
        let answer = match door
            .ring(&call.door.address.0, &spelled, Duration::from_secs(left))
            .await
        {
            Rang::Answered(body) => body,
            Rang::Unanswered(why) => return Ok(Called::Unanswered(Unreplied::Door(why))),
        };
        let Some(wire::Answer::Ok) = wire::Called::read(&answer) else {
            return Ok(Called::Unanswered(Unreplied::Garbled));
        };
        let woke = Woke {
            door: call.door.registration.clone(),
            to: call.key.clone(),
            call: call.id.clone(),
        };
        Ok(Called::Woke(Box::new(self.woke(&woke).await?)))
    }
}

/// Returns `call` as the wire spells it, which carries nothing that was said.
///
/// # Errors
///
/// A fault, where the call names a text the wire does not carry.
fn spelled(call: &Call) -> Result<String, Failed> {
    let text = |value: &str| {
        Text::new(value).map_err(|error| Failed::Fault(format!("a call's text `{value}`: {error}")))
    };
    let spelled = wire::Call::new(
        text(&call.of.0)?,
        text(&format!("{}/{}", call.key.role.0, call.key.point.0))?,
        Natural::from(u64::from(call.attempt)),
        Natural::from(call.counts_until.0),
    );
    serde_json::to_string(&spelled).map_err(|error| Failed::Fault(format!("a call: {error}")))
}
