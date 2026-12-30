// SPDX-License-Identifier: Apache-2.0
//! The format of an export, one for every store: what a store holds, as records of fixed kinds
//! in a fixed order, and their bytes. It names no database, so that one store's export is
//! another's import; each store fills it from its tables and builds them again from it.
//!
//! The bytes open with `munus export` and a line feed, then the format's number, 4, which promises
//! nothing until a command writes or reads one, and none does yet (2 added what a step serves, the
//! work under a hold and the holds begun at a region, which 1 did not hold, and what a store does
//! not keep, 3 what a fact counts in, and 4 the turns and what each fetched), and hold the records
//! of [`Kind::ALL`] in the port's form of records' bytes, [`crate::records`]: their fields, and an
//! end record with their count and a hash that finds an export torn, cut or changed by accident.

use std::collections::BTreeMap;

use crate::Error;
pub use crate::kind::Kind;
use crate::records::{self, Field, Format, Shape};

/// The opening of an export's bytes, and the number of its format.
const EXPORT: Format = Format {
    opening: b"munus export\n",
    number: 4,
};

impl records::Kind for Kind {
    fn every() -> &'static [Self] {
        &Self::ALL
    }

    fn shape(self) -> &'static [Shape] {
        use Shape::{Amount, Bytes, Maybe, Number, Text};
        match self {
            Self::Time | Self::Lacks => &[Number],
            Self::Head => &[Text, Number, Number, Number],
            Self::Entry => &[Text, Number, Number, Number, Text, Text, Bytes, Bytes],
            Self::Fact => &[Text, Text, Bytes, Number, Maybe],
            Self::Party | Self::Every | Self::Begun => &[Text, Text, Text],
            Self::Seat | Self::Prefix => &[Text, Text, Text, Text],
            Self::Interval => &[Text, Text, Text, Text, Number, Number],
            Self::Appended => &[Text, Number, Number, Text, Text, Number, Amount],
            Self::SeatHead | Self::Worked => &[Text, Text, Number],
            Self::Signal => &[Text, Text, Text, Number, Bytes, Maybe],
            Self::Refusal => &[Text, Text, Text, Text, Number],
            Self::LastAble => &[Text, Number],
            Self::Counted => &[Text, Text, Text, Text, Text, Number],
            Self::Turn => &[Text, Text, Number, Text, Number, Bytes],
            Self::Fetched => &[Text, Text, Number, Text, Text, Number],
            Self::Cursor => &[Text, Text, Number, Number],
            Self::Served => &[Text, Text, Number, Text, Text],
        }
    }
}

/// Holds one record of an export: its kind and its fields, of the kind's types.
pub type Record = records::Record<Kind>;

/// Returns the bytes of an export of these records, each of its kind's types and the kinds in
/// their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when a record is out of order or not of its kind's types, or a number is
/// not below 2^63: what the store holds does not read back as an export.
pub fn written(records: &[Record]) -> Result<Vec<u8>, Error> {
    records::written(&EXPORT, records)
}

/// Returns the records an export's bytes hold, in their order.
///
/// # Errors
///
/// [`Error::OtherFormat`] when the bytes are a whole export in another format, with its number;
/// [`Error::Unreadable`] when the bytes are no export: another opening, a kind out of order or unknown, a field that does not read, no end record, another count of
/// records, or another hash, as bytes torn, cut or changed give.
pub fn read(bytes: &[u8]) -> Result<Vec<Record>, Error> {
    let number = records::numbered(EXPORT.opening, bytes)?;
    if number != EXPORT.number {
        return Err(Error::OtherFormat(number));
    }
    records::read(&EXPORT, bytes)
}

/// Returns the records that say a store does not keep the kinds given, in their order.
#[must_use]
pub fn lacking(kinds: &[Kind]) -> Vec<Record> {
    kinds
        .iter()
        .map(|kind| Record {
            kind: Kind::Lacks,
            fields: vec![Field::Number(place(*kind))],
        })
        .collect()
}

/// Holds that an export's records are whole for a store that keeps the kinds `keeps` says. A kind
/// the store the export is of did not keep is taken as none of it: the same store, moved forward
/// to keep that kind, holds none of it either, since its migration writes nothing of a kind it did
/// not keep, so that a backup or an export taken before a migration is taken as the migration
/// leaves the store. Where the store taking it keeps the items served, each seat's head must have
/// advanced by the items the export holds for it, at the places from 1, so that a head is never
/// taken with items it was never given: of a store that did not keep them, none.
///
/// # Errors
///
/// [`Error::Incomplete`], with the items served, where a seat's head advanced past those it holds;
/// [`Error::Unreadable`] when a record names no kind a store can lack, or items stand at places
/// their head never reached.
pub fn complete(records: &[Record], keeps: impl Fn(Kind) -> bool) -> Result<(), Error> {
    for record in records.iter().filter(|record| record.kind == Kind::Lacks) {
        let [Field::Number(named)] = record.fields.as_slice() else {
            return Err(Error::Unreadable);
        };
        Kind::ALL
            .into_iter()
            .find(|kind| *kind != Kind::Lacks && place(*kind) == *named)
            .ok_or(Error::Unreadable)?;
    }
    if keeps(Kind::Served) {
        heads(records)?;
    }
    Ok(())
}

/// Holds that each seat's head advanced by exactly the items served to it, at the places from 1.
fn heads(records: &[Record]) -> Result<(), Error> {
    let mut items: BTreeMap<(&Field, &Field), u64> = BTreeMap::new();
    for record in records.iter().filter(|record| record.kind == Kind::Served) {
        let [space, seat, Field::Number(place), ..] = record.fields.as_slice() else {
            return Err(Error::Unreadable);
        };
        let last = items.entry((space, seat)).or_default();
        if *place != *last + 1 {
            return Err(Error::Unreadable);
        }
        *last = *place;
    }
    for record in records
        .iter()
        .filter(|record| record.kind == Kind::SeatHead)
    {
        let [space, seat, Field::Number(advanced)] = record.fields.as_slice() else {
            return Err(Error::Unreadable);
        };
        let given = items.remove(&(space, seat)).unwrap_or_default();
        if given < *advanced {
            return Err(Error::Incomplete(Kind::Served));
        }
        if given > *advanced {
            return Err(Error::Unreadable);
        }
    }
    if items.is_empty() {
        Ok(())
    } else {
        Err(Error::Unreadable)
    }
}

/// Returns a kind's place among the kinds, from 1.
fn place(kind: Kind) -> u64 {
    Kind::ALL
        .iter()
        .zip(1_u64..)
        .find(|(each, _)| **each == kind)
        .map_or(0, |(_, place)| place)
}

#[cfg(test)]
mod tests;
