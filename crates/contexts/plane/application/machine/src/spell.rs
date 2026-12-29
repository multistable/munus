// SPDX-License-Identifier: Apache-2.0
//! The bytes the machine writes of an entry and of a fact for the store: each in a spelling of
//! the machine's own, numbered ([`SPELLING`]), read back into the kernel's own value whole. The
//! spelling names every field of the kernel's type it holds, with no field left to a default, so
//! that a field the kernel gains stops the build of this module until the spelling says what
//! becomes of it. One value has one spelling: its fields are written in the order the kernel
//! declares them, in every build (the manifest pins `serde_json`'s `preserve_order`).
//!
//! A fact of seven kinds is spelled: a role, a hold, a message and a task, the kinds the plane's
//! first path makes, a clause of the space's own scope, which an owner's limit puts, and a gated
//! act and a plan's index, which a plan makes. An offer and a set are refused, by their kind, and
//! whoever spells one stops there as not built. A role, a clause and a plan's index have no id of
//! their own and are written under a key made from what names them, [`role`], [`clause`] and
//! [`plan`], each holding a blank and so no id the plane makes, which never does.
//!
//! A turn is no fact: it is spelled apart ([`turn`]), with what the store finds it by, its key,
//! whether it is open and what it fetched, each read off it by the kernel's own functions. A cursor
//! shown through is a signal's value, kept under a key made from its registration and its seat
//! ([`cursor`]), which holds a blank as a role's does. A heartbeat's value is the time it came
//! ([`beat`]), kept under its hold's id.
//!
//! Spelling 2 is spelling 1 with a task's hands at doors and a closed task's set-aside time,
//! spelling 3 is spelling 2 with what a task's message said and a door's queue, spelling 4 is
//! spelling 3 with the wake decided for a task, and spelling 5 is spelling 4 with when a task's
//! open question was asked and how many of its questions went unanswered, spelling 6 is spelling
//! 5 with a wake for each arrival on a task, each named by what arrived, spelling 7 is spelling 6
//! with a gated act, a plan's index and when a closed task's seat first took it on, and spelling 8
//! is spelling 7 with when each pull of a turn was made; a store written in spelling 1, 2, 3, 4, 5,
//! 6 or 7 is still read ([`first`], [`second`], [`third`], [`fourth`], [`fifth`], [`sixth`],
//! [`seventh`]), and nothing writes any of them.
//!
//! The spelling is the machine's and is published nowhere: what a surface serves is the wire's,
//! and the wire's entry, which names no owner as an author and no chain of holds, is a published
//! edge that this spelling does not round-trip through.

pub mod door;
pub mod fifth;
pub mod first;
pub mod fourth;
pub mod mark;
mod said;
mod scanned;
pub mod second;
pub mod seventh;
pub mod sixth;
mod spelling;
pub mod third;

use kernel::saying::{task, turn as turned};
use kernel::shape::ledger::{Digest, Entry, Fact, Id, Name, Time};
use kernel::shape::rules::Scope;
use kernel::shape::seats::{Hold, Seat};
use kernel::shape::turn::{Head, Turn};
use kernel::time::gated;
use serde_json::{Map, Value};
use store::Keys;

pub use said::{
    ScannedEntry, ScannedMessage, entry_only, message_only, of_entry, of_message, scanned_entry,
    scanned_message,
};
pub use scanned::{Scanned, of_task, scan_only, scanned};
pub use spelling::Unread;

use spelling::Spelling;

/// The number of the spelling this module writes. It reads it and the seven before it, spelling 7
/// ([`seventh`]), spelling 6 ([`sixth`]), spelling 5 ([`fifth`]), spelling 4 ([`fourth`]), spelling
/// 3 ([`third`]), spelling 2 ([`second`]) and spelling 1 ([`first`]).
pub const SPELLING: u64 = 8;

/// Each spelling before [`SPELLING`] that is still read, by its number, with how its object is
/// read as the next one's, oldest first.
type Upgrade = (u64, fn(Map<String, Value>) -> Map<String, Value>);

/// The spellings read and no longer written, oldest first, each read as the next.
const EARLIER: [Upgrade; 7] = [
    (first::FIRST, first::upgraded),
    (second::SECOND, second::upgraded),
    (third::THIRD, third::upgraded),
    (fourth::FOURTH, fourth::upgraded),
    (fifth::FIFTH, fifth::upgraded),
    (sixth::SIXTH, sixth::upgraded),
    (seventh::SEVENTH, seventh::upgraded),
];

/// Says that a fact is of a kind the machine does not spell yet, and which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotSpelled(pub &'static str);

/// Returns the kind of the value `bytes` hold, as the spelling writes it right after its number,
/// without reading the value: what a read that keeps one kind of what it finds, as the holds by
/// overlap of regions beside the tasks waiting within them, sorts by first. None where the bytes
/// do not open as the spelling writes them, which a full read then refuses.
#[must_use]
pub fn kind(bytes: &[u8]) -> Option<&str> {
    opened(bytes).map(|(kind, _)| kind)
}

/// Returns the case of the value `bytes` hold, where the value is one of a sum's cases, as the
/// spelling writes it right after its kind, without reading the value: what a read by overlap of
/// regions that keeps the tasks of one position, among those waiting or gated within a region,
/// sorts by first. None where the bytes do not open as the spelling writes a case.
#[must_use]
pub fn case(bytes: &[u8]) -> Option<&str> {
    let (_, rest) = opened(bytes)?;
    let rest = rest.strip_prefix(":{\"")?;
    rest.split_once('"').map(|(case, _)| case)
}

/// Returns the kind the spelling writes right after its number in `bytes`, and what follows it.
fn opened(bytes: &[u8]) -> Option<(&str, &str)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let rest = text.strip_prefix("{\"spelling\":")?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = rest.strip_prefix(",\"")?;
    rest.split_once('"')
}

/// Returns each hold the rows `written` hold, read back, where a read by overlap of regions found
/// them beside other facts, the tasks waiting within a region among them: a row whose kind the
/// spelling names as another is left unread ([`kind`]); one whose kind cannot be told is read, and
/// refused.
///
/// # Errors
///
/// An [`Unread`] where a row that may be a hold is no fact of a spelled kind.
pub fn holds(written: &[&[u8]]) -> Result<Vec<Hold>, Unread> {
    let mut holds = Vec::new();
    for bytes in written {
        if kind(bytes).is_some_and(|kind| kind != "hold") {
            continue;
        }
        if let Fact::Hold(hold) = read_fact(bytes)? {
            holds.push(hold);
        }
    }
    Ok(holds)
}

/// Returns the bytes of `entry`, in the spelling [`SPELLING`].
#[must_use]
pub fn entry(entry: &Entry) -> Vec<u8> {
    written("entry", entry.put())
}

/// Reads an entry back from the bytes [`entry`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no entry in the spelling [`SPELLING`].
pub fn read_entry(bytes: &[u8]) -> Result<Entry, Unread> {
    let object = object(bytes)?;
    let entry = object
        .get("entry")
        .ok_or_else(|| Unread("bytes that hold no entry".to_owned()))?;
    Spelling::get(entry)
}

/// Returns the fact the store is given of `fact`: the id it is found under, its bytes in the
/// spelling [`SPELLING`], and `keys`, as they are given, as a fact a step moves: the step says
/// which of its facts it makes. The keys are the kernel's to give (`kernel::ledger::keys::of`);
/// nothing here makes them, and nothing here holds that a caller did not.
///
/// # Errors
///
/// A [`NotSpelled`] naming the kind of an offer or a set, and for a clause of a scope other than a
/// space's.
pub fn fact(fact: &Fact, keys: Keys) -> Result<store::Fact, NotSpelled> {
    let (id, kind, value) = match fact {
        Fact::Role(role) => (self::role(&role.name), "role", role.put()),
        Fact::Hold(hold) => (held(hold).clone(), "hold", hold.put()),
        Fact::Message(message) => (message.id.clone(), "message", message.put()),
        Fact::Task(task) => (task::id(task).clone(), "task", task.put()),
        Fact::Clause(clause) => (
            self::clause(&clause.scope, &clause.name)?,
            "clause",
            clause.put(),
        ),
        Fact::Gated(gated) => (gated::id(gated).clone(), "gated", gated.put()),
        Fact::PlanIndex(index) => (plan(&index.seat, &index.digest), "plan", index.put()),
        Fact::Wakes(wakes) => (wakes.id.clone(), "wakes", wakes.put()),
        Fact::Offer(_) => return Err(NotSpelled("an offer")),
        Fact::Set(_) => return Err(NotSpelled("a set")),
    };
    Ok(store::Fact {
        id,
        made: false,
        written: written(kind, value),
        keys,
    })
}

/// Reads a fact back from the bytes [`fact`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no fact of a spelled kind in the spelling [`SPELLING`].
pub fn read_fact(bytes: &[u8]) -> Result<Fact, Unread> {
    fact_in(&object(bytes)?)
}

/// Gives the history of the task `object` holds the field `field`, at none, where it holds none:
/// how a reader of an earlier spelling reads a field a task's history gained since, which no task
/// of that spelling had.
fn gained(object: &mut Map<String, Value>, field: &str) {
    for history in histories(object) {
        if !history.contains_key(field) {
            history.insert(field.to_owned(), Value::Null);
        }
    }
}

/// Returns the history of the task `object` holds, as its fields; none where it holds no task.
fn histories(object: &mut Map<String, Value>) -> impl Iterator<Item = &mut Map<String, Value>> {
    tasks(object).filter_map(|task| task.get_mut("history").and_then(Value::as_object_mut))
}

/// The task `object` holds, in its position, where it holds one: the fields of its case.
fn tasks(object: &mut Map<String, Value>) -> impl Iterator<Item = &mut Map<String, Value>> {
    (object
        .get_mut("task")
        .and_then(Value::as_object_mut)
        .into_iter())
    .flat_map(|task| task.iter_mut())
    .filter_map(|(_, value)| value.as_object_mut())
}

/// Reads a fact back from the object [`fact`] wrote, once read from its bytes ([`object`]).
///
/// # Errors
///
/// An [`Unread`] where the object holds no fact of a spelled kind.
pub(crate) fn fact_in(object: &Map<String, Value>) -> Result<Fact, Unread> {
    if let Some(role) = object.get("role") {
        return Spelling::get(role).map(Fact::Role);
    }
    if let Some(hold) = object.get("hold") {
        return Spelling::get(hold).map(Fact::Hold);
    }
    if let Some(message) = object.get("message") {
        return Spelling::get(message).map(Fact::Message);
    }
    if let Some(task) = object.get("task") {
        return Spelling::get(task).map(Fact::Task);
    }
    if let Some(clause) = object.get("clause") {
        return Spelling::get(clause).map(Fact::Clause);
    }
    if let Some(gated) = object.get("gated") {
        return Spelling::get(gated).map(Fact::Gated);
    }
    if let Some(index) = object.get("plan") {
        return Spelling::get(index).map(Fact::PlanIndex);
    }
    if let Some(wakes) = object.get("wakes") {
        return Spelling::get(wakes).map(Fact::Wakes);
    }
    Err(Unread("a fact of no kind the machine spells".to_owned()))
}

/// Returns the turn the store is given of `turn`: its key, whether it is open, each task it
/// fetched, each read off it by the kernel's own functions, and its bytes in the spelling
/// [`SPELLING`].
#[must_use]
pub fn turn(turn: &Turn) -> store::Turn {
    let (registration, incarnation, name) = turned::key(turn);
    let open = match turn {
        Turn::Open(_) => true,
        Turn::Ended(_) => false,
    };
    store::Turn {
        registration,
        incarnation,
        name,
        open,
        fetched: (turned::fetched(turn).iter())
            .map(|fetched| store::Fetched {
                task: fetched.task.clone(),
                revision: fetched.revision,
            })
            .collect(),
        written: written("turn", turn.put()),
    }
}

/// Reads a turn back from the bytes [`turn`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no turn in the spelling [`SPELLING`].
pub fn read_turn(bytes: &[u8]) -> Result<Turn, Unread> {
    let object = object(bytes)?;
    let turn = object
        .get("turn")
        .ok_or_else(|| Unread("bytes that hold no turn".to_owned()))?;
    Spelling::get(turn)
}

/// Returns the key a registration's cursor at a seat is kept under: the registration and the
/// seat in the store's kept form after `cursor `, which holds a blank and so is no id the plane
/// makes.
#[must_use]
pub fn cursor(registration: &Id, seat: &Seat) -> Id {
    Id(format!(
        "cursor {} {}",
        registration.0,
        store::kept::keys::seat(seat)
    ))
}

/// Returns the bytes of a cursor's position on a seat's head, in the spelling [`SPELLING`].
#[must_use]
pub fn position(position: Head) -> Vec<u8> {
    written("cursor", position.put())
}

/// Reads a cursor's position back from the bytes [`position`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no position in the spelling [`SPELLING`].
pub fn read_position(bytes: &[u8]) -> Result<Head, Unread> {
    let object = object(bytes)?;
    let position = object
        .get("cursor")
        .ok_or_else(|| Unread("bytes that hold no cursor".to_owned()))?;
    Spelling::get(position)
}

/// Returns the bytes of a heartbeat's value, the time it came, in the spelling [`SPELLING`]: what a
/// keep over the heartbeat read compares, so that two heartbeats that came at two times are two
/// values.
#[must_use]
pub fn beat(at: Time) -> Vec<u8> {
    written("heartbeat", at.put())
}

/// Reads a heartbeat's time back from the bytes [`beat`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no heartbeat in the spelling [`SPELLING`].
pub fn read_beat(bytes: &[u8]) -> Result<Time, Unread> {
    let object = object(bytes)?;
    let at = object
        .get("heartbeat")
        .ok_or_else(|| Unread("bytes that hold no heartbeat".to_owned()))?;
    Spelling::get(at)
}

/// What the key of every role starts with: `role `, which holds a blank and so starts no id the
/// plane makes.
pub const ROLES: &str = "role ";

/// Returns the key a role named `name` is found under: its name after [`ROLES`].
#[must_use]
pub fn role(name: &Name) -> Id {
    Id(format!("{ROLES}{}", name.0))
}

/// Returns the key the clause named `name` in `scope` is found under: its name after `clause `,
/// which holds a blank and so is no id the plane makes. The store keeps one space's facts, so a
/// clause of a space is found by its name alone; one of any other scope is not spelled.
///
/// # Errors
///
/// A [`NotSpelled`] for a clause of a scope other than a space.
pub fn clause(scope: &Scope, name: &Name) -> Result<Id, NotSpelled> {
    match scope {
        Scope::Space(_) => Ok(Id(format!("clause {}", name.0))),
        Scope::Installation(_) | Scope::Compartment(_) | Scope::Enactment(_) => {
            Err(NotSpelled("a clause of a scope other than a space"))
        }
    }
}

/// Returns the key the index of the plan of digest `digest` that `seat` made is found under, which
/// its author's `apply` reads: the seat in the store's kept form and the digest after `plan `,
/// which holds a blank and so is no id the plane makes. A plan made again under them replaces it.
#[must_use]
pub fn plan(seat: &Seat, digest: &Digest) -> Id {
    Id(format!(
        "plan {} {}",
        store::kept::keys::seat(seat),
        digest.0
    ))
}

/// A hold's id.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// The bytes of `value` under `kind`, with the spelling's number.
pub(crate) fn written(kind: &str, value: Value) -> Vec<u8> {
    let mut object = Map::new();
    object.insert("spelling".to_owned(), Value::from(SPELLING));
    object.insert(kind.to_owned(), value);
    Value::Object(object).to_string().into_bytes()
}

/// The object `bytes` hold, once its spelling's number is [`SPELLING`] and it holds one value
/// beside it.
pub(crate) fn object(bytes: &[u8]) -> Result<Map<String, Value>, Unread> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|error| Unread(format!("bytes that are no JSON: {error}")))?;
    let Value::Object(object) = value else {
        return Err(Unread("bytes that hold no object".to_owned()));
    };
    let Some(number) = object.get("spelling").and_then(Value::as_u64) else {
        return Err(Unread("bytes that name no spelling".to_owned()));
    };
    let from = if number == SPELLING {
        EARLIER.len()
    } else {
        let Some(from) = EARLIER.iter().position(|(earlier, _)| *earlier == number) else {
            let read: Vec<String> = EARLIER
                .iter()
                .map(|(earlier, _)| earlier.to_string())
                .collect();
            return Err(Unread(format!(
                "the spelling {number}, where {} and {SPELLING} are read",
                read.join(", ")
            )));
        };
        from
    };
    if object.len() != 2 {
        return Err(Unread(
            "a spelling that holds other than one value".to_owned(),
        ));
    }
    let upgrades = EARLIER.get(from..).unwrap_or_default();
    Ok((upgrades.iter()).fold(object, |object, (_, upgraded)| upgraded(object)))
}
