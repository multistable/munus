// SPDX-License-Identifier: Apache-2.0
//! The statements that drain a store on Postgres into an export's records, and fill one from them.
//!
//! Each kind of record is read by one statement in its fields' order and in the order of its key,
//! which orders keys by their bytes as the embedded store does, so that both stores give one
//! ledger's records in one order. A field is read and written by its kind's shape: a number and an
//! amount are a `bigint`, a text and bytes a `bytea`, and a number that may be none a `bigint` that
//! may be null, and whether a turn is open a `boolean`, read and written as the number 1 or 0.
//! Each kind is written by one statement over arrays, a batch of records at a time: an entry with
//! its content; a refusal's count keeping the larger where the store counts it already; the
//! store's time moving only forward; a task a turn fetched at the next place of its turn's list. The regions a fact covers are built again, for
//! each space, by the rows `cover` writes, an interval at its fork.

use std::collections::BTreeMap;

use kernel::shape::ledger::Name;
use store::Error;
use store::kept::cover::{Cover, fork, number_of};
use store::kept::export::{self, Kind, Record};
use store::kept::keys::{natural, number};
use store::records::{Field, Kind as _, Shape};
use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::cover::{self, Columns};
use crate::fault::{column, text};
use crate::flight::Parameters;

/// How many records of a kind one statement writes at most.
const BATCH: usize = 10_000;

/// Returns the statement that reads every record of a kind, in its fields' order and the order
/// of its key; none for the records that say what a store does not keep, since this one keeps
/// every kind.
pub(super) const fn drained(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Time => "SELECT latest FROM {s}.clock",
        Kind::Head => "SELECT space, generation, revision, time FROM {s}.head ORDER BY space",
        Kind::Entry => {
            "SELECT entry.space, generation, entry.revision, time, author, id, written, content
             FROM {s}.entry LEFT JOIN {s}.content ON content.space = entry.space
                 AND content.revision = entry.revision
             ORDER BY entry.space, entry.revision"
        }
        Kind::Fact => "SELECT space, id, written, revision, due FROM {s}.fact ORDER BY space, id",
        Kind::Party => "SELECT space, fact, party FROM {s}.fact_party ORDER BY space, fact, party",
        Kind::Seat => {
            "SELECT space, fact, role, point FROM {s}.cover_seat ORDER BY space, fact, role, point"
        }
        Kind::Prefix => {
            "SELECT space, fact, role, prefix FROM {s}.cover_prefix
             ORDER BY space, fact, role, prefix"
        }
        Kind::Interval => {
            "SELECT space, fact, role, within, first, last FROM {s}.cover_interval
             ORDER BY space, fact, role, within, first, last"
        }
        Kind::Every => "SELECT space, fact, role FROM {s}.cover_every ORDER BY space, fact, role",
        Kind::Appended => {
            "SELECT space, revision, place, measure, grouped, time, amount FROM {s}.appended
             ORDER BY space, revision, place"
        }
        Kind::SeatHead => "SELECT space, seat, advanced FROM {s}.seat_head ORDER BY space, seat",
        Kind::Signal => {
            "SELECT space, signal, about, at, value, due FROM {s}.signal
             ORDER BY space, signal, about"
        }
        Kind::Refusal => {
            "SELECT space, code, rule, author, count FROM {s}.refusal
             ORDER BY space, code, rule, author"
        }
        Kind::LastAble => "SELECT space, at FROM {s}.last_able ORDER BY space",
        Kind::Cursor => {
            "SELECT space, follower, generation, revision FROM {s}.cursor
             ORDER BY space, follower"
        }
        Kind::Served => {
            "SELECT space, seat, place, word, fact FROM {s}.served ORDER BY space, seat, place"
        }
        Kind::Worked => "SELECT space, hold, at FROM {s}.worked ORDER BY space, hold",
        Kind::Begun => "SELECT space, region, fact FROM {s}.begun ORDER BY space, region, fact",
        Kind::Counted => {
            "SELECT space, fact, measure, grouped, once, since FROM {s}.counted
             ORDER BY space, fact, measure, grouped, once"
        }
        Kind::Turn => {
            "SELECT space, registration, incarnation, name, open::integer::bigint, written
             FROM {s}.turn ORDER BY space, registration, incarnation, name"
        }
        Kind::Fetched => {
            "SELECT space, registration, incarnation, name, task, revision FROM {s}.turn_fetched
             ORDER BY space, registration, incarnation, name, place"
        }
        Kind::Lacks => return None,
    })
}

/// Returns the statement that writes a batch of records of a kind, each field an array in the
/// fields' order; none for the regions a fact covers, which `cover` writes, and for the records
/// that say what a store does not keep, which write nothing.
const fn filled(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Time => {
            "UPDATE {s}.clock SET latest = greatest(latest, (SELECT max(at) FROM unnest($1::bigint[])
                 AS at))"
        }
        Kind::Head => {
            "INSERT INTO {s}.head (space, generation, revision, time)
             SELECT * FROM unnest($1::bytea[], $2::bigint[], $3::bigint[], $4::bigint[])"
        }
        Kind::Entry => {
            "WITH made AS (SELECT * FROM unnest($1::bytea[], $2::bigint[], $3::bigint[],
                     $4::bigint[], $5::bytea[], $6::bytea[], $7::bytea[], $8::bytea[])
                 AS made (space, generation, revision, time, author, id, written, content)),
             entries AS (INSERT INTO {s}.entry (space, generation, revision, time, author, id,
                     written)
                 SELECT space, generation, revision, time, author, id, written FROM made)
             INSERT INTO {s}.content (space, revision, content)
             SELECT space, revision, content FROM made"
        }
        Kind::Fact => {
            "INSERT INTO {s}.fact (space, id, written, revision, due)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[], $4::bigint[],
                 $5::bigint[])"
        }
        Kind::Party => {
            "INSERT INTO {s}.fact_party (space, fact, party)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[])"
        }
        Kind::Seat | Kind::Prefix | Kind::Interval | Kind::Every | Kind::Lacks => return None,
        Kind::Appended => {
            "INSERT INTO {s}.appended (space, revision, place, measure, grouped, time, amount)
             SELECT * FROM unnest($1::bytea[], $2::bigint[], $3::bigint[], $4::bytea[],
                 $5::bytea[], $6::bigint[], $7::bigint[])"
        }
        Kind::SeatHead => {
            "INSERT INTO {s}.seat_head (space, seat, advanced)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bigint[])"
        }
        Kind::Signal => {
            "INSERT INTO {s}.signal (space, signal, about, at, value, due)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[], $4::bigint[],
                 $5::bytea[], $6::bigint[])"
        }
        Kind::Refusal => REFUSAL,
        Kind::LastAble => {
            "INSERT INTO {s}.last_able (space, at) SELECT * FROM unnest($1::bytea[], $2::bigint[])"
        }
        Kind::Cursor => {
            "INSERT INTO {s}.cursor (space, follower, generation, revision)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bigint[], $4::bigint[])"
        }
        Kind::Served => {
            "INSERT INTO {s}.served (space, seat, place, word, fact)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bigint[], $4::bytea[],
                 $5::bytea[])"
        }
        Kind::Worked => {
            "INSERT INTO {s}.worked (space, hold, at)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bigint[])"
        }
        Kind::Begun => {
            "INSERT INTO {s}.begun (space, region, fact)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[])"
        }
        Kind::Counted => {
            "INSERT INTO {s}.counted (space, fact, measure, grouped, once, since)
             SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[], $4::bytea[],
                 $5::bytea[], $6::bigint[])"
        }
        Kind::Turn => {
            "INSERT INTO {s}.turn (space, registration, incarnation, name, open, written)
             SELECT space, registration, incarnation, name, open <> 0, written
             FROM unnest($1::bytea[], $2::bytea[], $3::bigint[], $4::bytea[], $5::bigint[],
                 $6::bytea[]) AS made (space, registration, incarnation, name, open, written)"
        }
        Kind::Fetched => FETCHED,
    })
}

/// Writes the tasks turns fetched, each at the next place of its turn's list, in the order given:
/// an export holds each turn's tasks in their order, and a batch may begin within a turn's.
const FETCHED: &str =
    "INSERT INTO {s}.turn_fetched (space, registration, incarnation, name, task, revision, place)
    SELECT made.space, made.registration, made.incarnation, made.name, made.task, made.revision,
        (SELECT count(*) FROM {s}.turn_fetched AS listed WHERE listed.space = made.space
            AND listed.registration = made.registration
            AND listed.incarnation = made.incarnation AND listed.name = made.name)
        + row_number() OVER (PARTITION BY made.space, made.registration, made.incarnation,
            made.name ORDER BY made.at) - 1
    FROM unnest($1::bytea[], $2::bytea[], $3::bigint[], $4::bytea[], $5::bytea[], $6::bigint[])
        WITH ORDINALITY AS made (space, registration, incarnation, name, task, revision, at)";

/// Writes counts of refusals, keeping the larger where the store already counts one: a refusal's
/// count never goes back, as the plane's counts of ids do not (§9, clause 3).
const REFUSAL: &str = "INSERT INTO {s}.refusal (space, code, rule, author, count)
    SELECT * FROM unnest($1::bytea[], $2::bytea[], $3::bytea[], $4::bytea[], $5::bigint[])
    ON CONFLICT (space, code, rule, author)
    DO UPDATE SET count = greatest(refusal.count, excluded.count)";

/// Returns the record a row of a kind's statement holds, each field read as its kind's shape.
///
/// # Errors
///
/// [`Error::Unreadable`] when a column is missing or does not read as its shape: a number below
/// zero, a key that is no text, an entry with no content.
pub(super) fn record(kind: Kind, row: &Row) -> Result<Record, Error> {
    let fields = kind
        .shape()
        .iter()
        .enumerate()
        .map(|(at, shape)| field(row, at, *shape))
        .collect::<Result<Vec<Field>, Error>>()?;
    Ok(Record { kind, fields })
}

/// Returns the field a row's column holds, read as its shape.
fn field(row: &Row, at: usize, shape: Shape) -> Result<Field, Error> {
    Ok(match shape {
        Shape::Number => Field::Number(natural(column(row, at)?)?),
        Shape::Amount => Field::Amount(column(row, at)?),
        Shape::Text => Field::Text(text(column(row, at)?)?),
        Shape::Bytes => Field::Bytes(column(row, at)?),
        Shape::Maybe => {
            let kept: Option<i64> = column(row, at)?;
            Field::Maybe(kept.map(natural).transpose()?)
        }
    })
}

/// Holds one field of a batch of records, as one array a statement takes.
enum Values {
    /// Numbers and amounts, each a `bigint`.
    Numbers(Vec<i64>),
    /// Texts and bytes, each a `bytea`.
    Bytes(Vec<Vec<u8>>),
    /// Numbers that may be none, each a `bigint` that may be null.
    Maybes(Vec<Option<i64>>),
}

impl Values {
    /// Returns an empty array of a field of `shape`.
    const fn of(shape: Shape) -> Self {
        match shape {
            Shape::Number | Shape::Amount => Self::Numbers(Vec::new()),
            Shape::Text | Shape::Bytes => Self::Bytes(Vec::new()),
            Shape::Maybe => Self::Maybes(Vec::new()),
        }
    }

    /// Adds a field of `shape`, as the array takes it.
    fn push(&mut self, shape: Shape, field: &Field) -> Result<(), Error> {
        match (self, field) {
            (Self::Numbers(numbers), Field::Number(kept)) if shape == Shape::Number => {
                numbers.push(number(*kept).map_err(|_| Error::Unreadable)?);
            }
            (Self::Numbers(numbers), Field::Amount(amount)) if shape == Shape::Amount => {
                numbers.push(*amount);
            }
            (Self::Bytes(bytes), Field::Text(kept)) if shape == Shape::Text => {
                bytes.push(kept.as_bytes().to_vec());
            }
            (Self::Bytes(bytes), Field::Bytes(kept)) if shape == Shape::Bytes => {
                bytes.push(kept.clone());
            }
            (Self::Maybes(maybes), Field::Maybe(kept)) => {
                maybes.push(
                    kept.map(number)
                        .transpose()
                        .map_err(|_| Error::Unreadable)?,
                );
            }
            (Self::Numbers(_) | Self::Bytes(_) | Self::Maybes(_), _) => {
                return Err(Error::Unreadable);
            }
        }
        Ok(())
    }

    /// Returns the array as a statement's parameter, with its type.
    fn parameter(&self) -> (&(dyn ToSql + Sync), Type) {
        match self {
            Self::Numbers(numbers) => (numbers, Type::INT8_ARRAY),
            Self::Bytes(bytes) => (bytes, Type::BYTEA_ARRAY),
            Self::Maybes(maybes) => (maybes, Type::INT8_ARRAY),
        }
    }
}

/// Holds what an import or a restore writes from an export's records: each batch of a kind with
/// its statement, and the regions each space's facts cover.
#[derive(Default)]
pub(super) struct Filled {
    /// Each batch: the template of its statement and its fields' arrays.
    batches: Vec<(&'static str, Vec<Values>)>,
    /// The rows of the regions the facts of each space cover, by the space's kept form.
    covers: BTreeMap<Vec<u8>, Columns>,
}

impl Filled {
    /// Returns what the records write.
    ///
    /// # Errors
    ///
    /// [`Error::Unreadable`] when a record is not of its kind's shape, or an interval's first
    /// number is after its last; [`Error::Incomplete`] when they are of a store that does not keep
    /// a kind this one keeps, or hold items served past their seat's head.
    pub(super) fn of(records: &[Record]) -> Result<Self, Error> {
        export::complete(records, |kind| drained(kind).is_some())?;
        let mut made = Self::default();
        for kind in Kind::ALL {
            if kind == Kind::Lacks {
                continue;
            }
            let of_kind: Vec<&Record> = records.iter().filter(|each| each.kind == kind).collect();
            let Some(template) = filled(kind) else {
                for record in of_kind {
                    made.cover(record)?;
                }
                continue;
            };
            for batch in of_kind.chunks(BATCH) {
                let shape = kind.shape();
                let mut values: Vec<Values> = shape.iter().map(|each| Values::of(*each)).collect();
                for record in batch {
                    if record.fields.len() != shape.len() {
                        return Err(Error::Unreadable);
                    }
                    for ((array, each), field) in values.iter_mut().zip(shape).zip(&record.fields) {
                        array.push(*each, field)?;
                    }
                }
                made.batches.push((template, values));
            }
        }
        Ok(made)
    }

    /// Adds the row a record of a region writes, under its space and its fact.
    fn cover(&mut self, record: &Record) -> Result<(), Error> {
        // jscpd:ignore-start: each store builds again the rows of a region from an export's record by the port's `kept::cover`, as the embedded store does
        let at = |place: usize| match record.fields.get(place) {
            Some(Field::Text(text)) => Ok(text.clone()),
            Some(Field::Number(_) | Field::Amount(_) | Field::Bytes(_) | Field::Maybe(_))
            | None => Err(Error::Unreadable),
        };
        let numbered = |place: usize| match record.fields.get(place) {
            Some(Field::Number(kept)) => number(*kept).map_err(|_| Error::Unreadable),
            Some(Field::Text(_) | Field::Amount(_) | Field::Bytes(_) | Field::Maybe(_)) | None => {
                Err(Error::Unreadable)
            }
        };
        let (space, fact, role) = (at(0)?, at(1)?, at(2)?);
        let covered = match record.kind {
            Kind::Seat => {
                let point = at(3)?;
                let numbered = number_of(&Name(point.clone()));
                Cover::Seat {
                    role,
                    point,
                    numbered,
                }
            }
            Kind::Prefix => {
                let prefix = at(3)?;
                let numbered = number_of(&Name(prefix.clone()));
                Cover::Prefix {
                    role,
                    prefix,
                    numbered,
                }
            }
            Kind::Interval => {
                let (first, last) = (numbered(4)?, numbered(5)?);
                if first > last {
                    return Err(Error::Unreadable);
                }
                Cover::Interval {
                    role,
                    within: at(3)?,
                    fork: fork(first, last),
                    first,
                    last,
                }
            }
            Kind::Every => Cover::Every { role },
            Kind::Time
            | Kind::Head
            | Kind::Entry
            | Kind::Fact
            | Kind::Party
            | Kind::Appended
            | Kind::SeatHead
            | Kind::Signal
            | Kind::Refusal
            | Kind::LastAble
            | Kind::Cursor
            | Kind::Served
            | Kind::Worked
            | Kind::Begun
            | Kind::Lacks
            | Kind::Counted
            | Kind::Turn
            | Kind::Fetched => return Err(Error::Unreadable),
        };
        // jscpd:ignore-end
        self.covers
            .entry(space.into_bytes())
            .or_default()
            .add(fact.as_bytes(), &[covered]);
        Ok(())
    }

    /// Returns the statements that write it, each its text and its parameters.
    pub(super) fn statements<'a>(&'a self, store: &Postgres) -> Vec<(String, Parameters<'a>)> {
        let mut statements: Vec<(String, Parameters<'a>)> = self
            .batches
            .iter()
            .map(|(template, values)| {
                let parameters = values.iter().map(Values::parameter).collect();
                (store.sql(template), parameters)
            })
            .collect();
        for (space, columns) in &self.covers {
            statements.extend(cover::written(|text| store.sql(text), space, columns));
        }
        statements
    }
}
