// SPDX-License-Identifier: Apache-2.0
//! A read, as a client sends it: who reads, and what.

use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ledger::party::FORMS;
use crate::{Capacity, MadeAs, Text, Unknown, expect};

/// A read: what its reader reads as, the capacity it names, and the thing it reads (§8.3).
///
/// A reader reads as the seat it attends, and as a seat that seat holds in
/// the capacity it names (§2), or as the scope's owner, as an act is made: its
/// `as` is the same closed choice, and a read that does not say it is refused,
/// never read as the owner's. A read writes nothing and takes no revision. A
/// wait sends a read too: it names the thing whose ending it waits on (§1.3).
///
/// # Examples
///
/// ```
/// use munus_wire::{MadeAs, Read, Text, Thing};
///
/// let read = Read::new(MadeAs::Seat(Text::new("agent/bo")?), Thing::Task(Text::new("t1")?));
/// let line = serde_json::to_string(&read)?;
/// assert_eq!(line, r#"{"as":{"seat":"agent/bo"},"of":{"task":"t1"}}"#);
/// assert_eq!(serde_json::from_str::<Read>(&line)?, read);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "ReadLine")]
#[non_exhaustive]
pub struct Read {
    /// What it is made as: an agent's seat its reader attends, or no seat, for the scope's owner (§2, §8.3).
    #[serde(rename = "as")]
    pub made_as: MadeAs,
    /// The capacity it names, where it names one (§2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<Capacity>,
    /// What it reads.
    pub of: Thing,
}

/// A read, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Read", transform = made_as_required)]
struct ReadLine {
    // jscpd:ignore-start: a read says what it is made as and the capacity it names in the fields an act says them in, read the same way
    /// What it is made as: an agent's seat its reader attends, or no seat, for the scope's owner (§2, §8.3).
    #[serde(
        rename = "as",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "MadeAs")]
    made_as: Option<MadeAs>,
    /// The capacity it names, where it names one (§2).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Capacity")]
    capacity: Option<Capacity>,
    // jscpd:ignore-end
    /// What it reads.
    of: Thing,
}

expect::own_object!(Read, checked ReadLine, "a read, which is a JSON object");

/// Lists `as` first among the fields a read requires: the reader takes the field as optional only to refuse its absence in its own words, which name the two forms.
fn made_as_required(schema: &mut Schema) {
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        required.insert(0, Value::from("as"));
    }
}

impl TryFrom<ReadLine> for Read {
    type Error = String;

    fn try_from(line: ReadLine) -> Result<Self, String> {
        let made_as = line
            .made_as
            .ok_or_else(|| format!("missing field `as`: a read is made as {FORMS}"))?;
        Ok(Self {
            made_as,
            capacity: line.capacity,
            of: line.of,
        })
    }
}

impl Read {
    /// Returns the read of `of`, made as `made_as`, naming no capacity.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{MadeAs, Read, Text, Thing};
    ///
    /// let read = Read::new(MadeAs::Owner, Thing::Head(Text::new("agent/bo")?));
    /// assert!(read.capacity.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(made_as: MadeAs, of: Thing) -> Self {
        Self {
            made_as,
            capacity: None,
            of,
        }
    }
}

/// What a read names: a task, a message, a set, a hold, a gated act or a registration's door by its id, or a seat, the head of one or an address's card by its seat (§8.3, §12; §13, the reads).
///
/// On the wire it is an object of one key, which names what is read, whose
/// value is its id or its seat. A later version may name another thing: this
/// one keeps a key it does not know, as an [`Unknown<Thing>`], with its value
/// as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{Text, Thing};
///
/// let thing: Thing = serde_json::from_str(r#"{"head":"agent/bo"}"#)?;
/// assert_eq!(thing, Thing::Head(Text::new("agent/bo")?));
/// assert_eq!(serde_json::to_string(&Thing::Set(Text::new("s1")?))?, r#"{"set":"s1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Thing {
    /// A task, by its id.
    Task(Text),
    /// A message, by its id.
    Message(Text),
    /// A set of copies, or an ask's, by its id (§4.7).
    Set(Text),
    /// A seat: its counts of open tasks (§6.7).
    Seat(Text),
    /// What a seat's head has been served (§4.6).
    Head(Text),
    /// A hold its reader holds, by its id: a replica learns the live incarnation so (§3.3).
    Hold(Text),
    /// An address's card, by its seat: what the runtime that serves it says of itself (§12). It is shown to whoever the server lets in, whatever its read is made as.
    Card(Text),
    /// A gated act, by the id the plane made for it, as a plan's answer names it: shown to its author alone until it passes (§5).
    Gated(Text),
    /// A registration's door, by the registration's id, as `bell.unanswered` names it: shown to its registrant alone (§8.3, §8.4; §13, the read `{door}`).
    Door(Text),
    /// A thing that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Thing {
    /// The key of a task.
    pub const TASK: &'static str = "task";
    /// The key of a message.
    pub const MESSAGE: &'static str = "message";
    /// The key of a set.
    pub const SET: &'static str = "set";
    /// The key of a seat.
    pub const SEAT: &'static str = "seat";
    /// The key of a seat's head.
    pub const HEAD: &'static str = "head";
    /// The key of a hold.
    pub const HOLD: &'static str = "hold";
    /// The key of an address's card.
    pub const CARD: &'static str = "card";
    /// The key of a gated act.
    pub const GATED: &'static str = "gated";
    /// The key of a registration's door.
    pub const DOOR: &'static str = "door";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[
        Self::TASK,
        Self::MESSAGE,
        Self::SET,
        Self::SEAT,
        Self::HEAD,
        Self::HOLD,
        Self::CARD,
        Self::GATED,
        Self::DOOR,
    ];
}

crate::open::keyed_sum!(
    Thing,
    Things,
    "a thing read, which is a JSON object of one key",
    "a thing read holds one key, `task`, `message`, `set`, `seat`, `head`, `hold`, `card`, `gated` or `door`",
    "What a read names: an object of one key, `task`, `message`, `set`, `hold`, `gated` or `door` with its id, or `seat`, `head` or `card` with its seat.",
    [
        Task(Text) = TASK: "A task, the one record of what is owed about a message, by its id (§4.2).",
        Message(Text) = MESSAGE: "A message, what one party says to another on its author's own word, by its id (§4.1).",
        Set(Text) = SET: "A set of copies, or an ask's expected set, by its id (§4.7).",
        Seat(Text) = SEAT: "A seat, a role at one point of its scope, whose open tasks the read counts (§3.1, §6.7).",
        Head(Text) = HEAD: "A seat, whose head, the counter of what is served to it, the read gives (§4.6).",
        Hold(Text) = HOLD: "A hold that its reader holds, by its id (§3.3).",
        Card(Text) = CARD: "An agent's seat, whose card, its signed description of itself, the read gives (§12).",
        Gated(Text) = GATED: "A gated act, recorded as an entry and not in effect, by the id the plane made for it (§5).",
        Door(Text) = DOOR: "A registration, by its id, whose door, how the plane reaches a runtime, the read gives (§3.4).",
    ]
);
