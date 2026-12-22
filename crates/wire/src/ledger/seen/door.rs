// SPDX-License-Identifier: Apache-2.0
//! What a door's registrant sees of its door: whether it is reached, its hands outstanding and its
//! wait, and what waits behind it.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Natural, Open, Text, expect};

/// What a door's registrant sees of its door (§8.4; §13, the read `{door}`): whether its last hand was answered, its hands outstanding, its wait, and the tasks waiting behind it, how long the oldest has been open, the attempt reached at the keys where they wait and when the next falls due.
///
/// Its first four fields are §13's; the last four are this version's own,
/// each resting on the rule of §8.4 it cites. A reader of this version reads a
/// door seen without `oldest` or `next` as having none.
///
/// # Examples
///
/// ```
/// use munus_wire::{DoorSeen, DoorState, Open, Seen};
///
/// let line = r#"{"door":{"state":"unreached","outstanding":[["task-7","3"]],"wait":"30","push":false,"waiting":"12","oldest":"5400","attempt":"3","next":"1800003600"}}"#;
/// let Seen::Door(seen) = serde_json::from_str(line)? else {
///     return Err("a door is seen".into());
/// };
/// assert_eq!(seen.state, Open::Known(DoorState::Unreached));
/// assert_eq!((seen.waiting.get(), seen.oldest.as_ref().map(|oldest| oldest.get())), (12, Some(5400)));
/// assert_eq!(serde_json::to_string(&Seen::Door(seen))?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct DoorSeen {
    /// Whether its last hand was answered: `present`, or `unreached` from a hand that ran out unanswered until the door next replies (§8.4, rule 8).
    #[schemars(with = "Open<DoorState>")]
    pub state: Open<DoorState>,
    /// Its hands awaiting a reply, in the order handed, each a pair of its task's id and the attempt it belongs to (§8.4, rules 4 and 9).
    pub outstanding: Vec<(Text, Natural)>,
    /// The seconds a hand waits for a reply (§8.4, rule 2).
    pub wait: Natural,
    /// Whether its hands carry the task's content: true for a push, false for a bell (§8.4, rule 1).
    pub push: bool,
    /// How many tasks wait under its registration to be handed at a key it still serves, its hands outstanding among them, those set aside and those at a key where it said `gone` not (§8.4, rules 2 and 4).
    pub waiting: Natural,
    /// How many seconds, by the store's clock, the oldest of those has been open; absent where none waits (§4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub oldest: Option<Natural>,
    /// The attempt reached at the keys where a task waits, since their last reply: the highest of its hands outstanding and of those keys' last hand that ran out; `0` where no such key has gone unanswered, as once the task that waited there is taken, though the door may still read `unreached` (§8.4, rules 4 and 9).
    pub attempt: Natural,
    /// When a key's next attempt first falls due, in seconds of the store's time since 1970, as a bell's `counts_until` is; absent where no key waits on the schedule of retries (§8.4, rule 9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub next: Option<Natural>,
}

/// How a door seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "DoorSeen")]
struct DoorSeenFields {
    /// Whether its last hand was answered.
    state: Open<DoorState>,
    /// Its hands outstanding.
    #[serde(deserialize_with = "expect::list")]
    outstanding: Vec<(Text, Natural)>,
    /// Its wait.
    wait: Natural,
    /// Whether it pushes.
    push: bool,
    /// How many tasks wait behind it.
    waiting: Natural,
    /// How long the oldest has been open.
    #[serde(default, deserialize_with = "expect::present")]
    oldest: Option<Natural>,
    /// The attempt reached at the keys where a task waits.
    attempt: Natural,
    /// When a key's next attempt falls due.
    #[serde(default, deserialize_with = "expect::present")]
    next: Option<Natural>,
}

expect::own_object!(DoorSeen, fields DoorSeenFields, "a door seen, which is a JSON object");

/// Whether a door's last hand was answered (§8.4, rule 8; §13, the read `{door}`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::DoorState::Unreached)?, r#""unreached""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DoorState {
    /// It replied to its last hand, or none has run out unanswered.
    Present,
    /// Its last hand ran out unanswered, and it has not replied since.
    Unreached,
}

impl<'de> Deserialize<'de> for Open<DoorState> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

impl DoorSeen {
    /// Returns what is seen of a bell's door in `state`, its hands `outstanding` and its `wait`,
    /// with `waiting` tasks behind it, at `attempt`; none waiting long or due again, which
    /// [`DoorSeen::oldest`] and [`DoorSeen::next`] say otherwise, and [`DoorSeen::pushed`] a push's.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{DoorSeen, DoorState, Natural, Open};
    ///
    /// let seen = DoorSeen::new(Open::Known(DoorState::Present), Vec::new(), Natural::from(30), Natural::from(0), Natural::from(0));
    /// assert_eq!(serde_json::to_string(&seen)?, r#"{"state":"present","outstanding":[],"wait":"30","push":false,"waiting":"0","attempt":"0"}"#);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn new(
        state: Open<DoorState>,
        outstanding: Vec<(Text, Natural)>,
        wait: Natural,
        waiting: Natural,
        attempt: Natural,
    ) -> Self {
        Self {
            state,
            outstanding,
            wait,
            push: false,
            waiting,
            oldest: None,
            attempt,
            next: None,
        }
    }

    /// Returns what is seen of a push's door.
    #[must_use]
    pub fn pushed(self) -> Self {
        Self { push: true, ..self }
    }

    /// Returns what is seen, the oldest task waiting open `seconds`.
    #[must_use]
    pub fn oldest(self, seconds: Natural) -> Self {
        Self {
            oldest: Some(seconds),
            ..self
        }
    }

    /// Returns what is seen, a key's next attempt first due at `at`.
    #[must_use]
    pub fn next(self, at: Natural) -> Self {
        Self {
            next: Some(at),
            ..self
        }
    }
}
