// SPDX-License-Identifier: Apache-2.0
//! What the machine writes of a door (§8.4). A door's and a card's values are their signals',
//! kept beside the ledger under the registration's id ([`door()`], [`card`]); a card that says what
//! its address is for is kept beside those words, in one value ([`carded`]). What the plane keeps
//! of a door between its calls is no fact, and is written in a step beside its facts, as rows of
//! the facts' table under keys of the machine's making, each holding a blank as a role's does: the
//! door's hands under `hands <registration>`, due when the earliest of them runs out, which is how
//! the courier finds a hand whose wait ran out (§8.2, step 8); and the last hand ended at each key
//! under `hand <registration> <seat>`, due at no time ([`hands`], [`ended`]). A read of the facts'
//! table meets them beside the facts, and tells them apart by their kind ([`read_row`]).

use kernel::seats::door::due;
use kernel::shape::hand::{Ended, Hands};
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::seats::wakes::Looked;
use kernel::shape::seats::{Card, Door, Seat};
use store::Keys;

use super::spelling::Spelling;
use super::{Unread, fact_in, object, written};

/// Returns the bytes of a door, the value its signal keeps.
#[must_use]
pub fn door(door: &Door) -> Vec<u8> {
    written("door", door.put())
}

/// Reads a door back from the bytes [`door()`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no door.
pub fn read_door(bytes: &[u8]) -> Result<Door, Unread> {
    one(bytes, "door")
}

/// Returns the bytes of a card, the value its signal keeps.
#[must_use]
pub fn card(card: &Card) -> Vec<u8> {
    written("card", card.put())
}

/// Returns the bytes of a card and of `says`, what it says its address is for, the one value its
/// signal keeps of the two: the words are a text the machine never reads here, as they came, as
/// what a message says is, so that neither stands without the other.
#[must_use]
pub fn carded(card: &Card, says: &str) -> Vec<u8> {
    written("carded", (*card, says.to_owned()).put())
}

/// Reads a card back from the bytes [`card`] or [`carded`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no card.
pub fn read_card(bytes: &[u8]) -> Result<Card, Unread> {
    read_carded(bytes).map(|(card, _)| card)
}

/// Reads a card back from the bytes [`card`] or [`carded`] wrote, with what it says its address is
/// for, none where it says nothing of it.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no card.
pub fn read_carded(bytes: &[u8]) -> Result<(Card, Option<String>), Unread> {
    let object = object(bytes)?;
    if let Some(carded) = object.get("carded") {
        return Spelling::get(carded).map(|(card, says): (Card, String)| (card, Some(says)));
    }
    let card = object
        .get("card")
        .ok_or_else(|| Unread("bytes that hold no card".to_owned()))?;
    Spelling::get(card).map(|card| (card, None))
}

/// Returns the bytes of what happened at an address where a wake is owed, `looked`, the value its
/// signal keeps.
#[must_use]
pub fn looked(looked: Looked) -> Vec<u8> {
    written("looked", looked.put())
}

/// Reads back what the bytes [`looked()`] wrote say.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no such value.
pub fn read_looked(bytes: &[u8]) -> Result<Looked, Unread> {
    one(bytes, "looked")
}

/// What the key of every door's hands begins with.
pub const HANDS: &str = "hands ";

/// Returns the key a door's hands are written under: its registration after [`HANDS`].
#[must_use]
pub fn hands_key(registration: &Id) -> Id {
    Id(format!("{HANDS}{}", registration.0))
}

/// Returns the key the last hand ended at a door's key is written under.
#[must_use]
pub fn ended_key(registration: &Id, key: &Seat) -> Id {
    Id(format!(
        "hand {} {}",
        registration.0,
        store::kept::keys::seat(key)
    ))
}

/// Returns the row of a door's hands, by its registration: due when the earliest of them runs out.
#[must_use]
pub fn hands(registration: &Id, hands: &Hands) -> store::Fact {
    store::Fact {
        id: hands_key(registration),
        made: false,
        written: written("hands", (registration.clone(), hands.clone()).put()),
        keys: Keys {
            due: due(hands),
            ..Keys::default()
        },
    }
}

/// Returns the row of the last hand ended at its door's key: due at no time.
#[must_use]
pub fn ended(ended: &Ended) -> store::Fact {
    store::Fact {
        id: ended_key(&ended.door.registration, &ended.key),
        made: false,
        written: written("ended", ended.put()),
        keys: Keys::default(),
    }
}

/// What one row of the facts' table holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A fact.
    Fact(Box<Fact>),
    /// A door's hands, by its registration.
    Hands(Id, Hands),
    /// The last hand ended at a door's key.
    Ended(Ended),
}

/// Reads a row of the facts' table back: a fact, a door's hands or the last hand ended at a key,
/// its bytes read once.
///
/// # Errors
///
/// An [`Unread`] where the bytes are none of them.
pub fn read_row(bytes: &[u8]) -> Result<Row, Unread> {
    let object = object(bytes)?;
    if let Some(hands) = object.get("hands") {
        let (registration, hands) = Spelling::get(hands)?;
        return Ok(Row::Hands(registration, hands));
    }
    if let Some(ended) = object.get("ended") {
        return Spelling::get(ended).map(Row::Ended);
    }
    fact_in(&object).map(|fact| Row::Fact(Box::new(fact)))
}

/// Reads the one value of kind `kind` that `bytes` hold.
fn one<T: Spelling>(bytes: &[u8], kind: &str) -> Result<T, Unread> {
    let object = object(bytes)?;
    let value = object
        .get(kind)
        .ok_or_else(|| Unread(format!("bytes that hold no {kind}")))?;
    Spelling::get(value)
}

/// Returns the rows a step writes of what it moved at doors: each door's hands, then each hand it
/// ended, the last at its key.
pub(crate) fn rows(doors: &[(Id, Hands)], ended: &[Ended]) -> Vec<store::Fact> {
    (doors.iter())
        .map(|(registration, moved)| hands(registration, moved))
        .chain(ended.iter().map(self::ended))
        .collect()
}
