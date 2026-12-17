// SPDX-License-Identifier: Apache-2.0
//! The statements that drain a store into an export's records and fill a store from them: each
//! kind of record is read by one statement in its fields' order and in the order of its key, and
//! written by one statement, but for an entry and its content, the regions a fact covers, whose
//! rows `cover` builds again, the store's time, which never goes back, and a refusal's count,
//! which keeps the larger of the two.

use std::collections::BTreeMap;

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, params, params_from_iter};
use store::Error;
use store::kept::export::{Kind, Record};
use store::records::Field;

use crate::cover::{Cover, Covering, fork, number_of};
use crate::fault::fault;
use crate::keys::{natural, number};

/// Returns the statement that reads every record of a kind, in its fields' order and the order
/// of its key; none for what a store does not keep, since this one keeps every kind.
pub(crate) const fn drained(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Time => "SELECT latest FROM clock",
        Kind::Head => "SELECT space, generation, revision, time FROM head ORDER BY space",
        Kind::Entry => {
            "SELECT entry.space, generation, entry.revision, time, author, id, written, content
             FROM entry LEFT JOIN content ON content.space = entry.space
                 AND content.revision = entry.revision
             ORDER BY entry.space, entry.revision"
        }
        Kind::Fact => "SELECT space, id, written, revision, due FROM fact ORDER BY space, id",
        Kind::Party => "SELECT space, fact, party FROM fact_party ORDER BY space, fact, party",
        Kind::Seat => {
            "SELECT space, fact, role, point FROM cover_seat ORDER BY space, fact, role, point"
        }
        Kind::Prefix => {
            "SELECT space, fact, role, prefix FROM cover_prefix
             ORDER BY space, fact, role, prefix"
        }
        Kind::Interval => {
            "SELECT space, fact, role, within, first, last FROM cover_interval
             ORDER BY space, fact, role, within, first, last"
        }
        Kind::Every => "SELECT space, fact, role FROM cover_every ORDER BY space, fact, role",
        Kind::Appended => {
            "SELECT space, revision, place, measure, grouped, time, amount FROM appended
             ORDER BY space, revision, place"
        }
        Kind::SeatHead => "SELECT space, seat, advanced FROM seat_head ORDER BY space, seat",
        Kind::Signal => {
            "SELECT space, signal, about, at, value, due FROM signal
             ORDER BY space, signal, about"
        }
        Kind::Refusal => {
            "SELECT space, code, rule, author, count FROM refusal
             ORDER BY space, code, rule, author"
        }
        Kind::LastAble => "SELECT space, at FROM last_able ORDER BY space",
        Kind::Cursor => {
            "SELECT space, follower, generation, revision FROM cursor ORDER BY space, follower"
        }
        Kind::Served => {
            "SELECT space, seat, place, word, fact FROM served ORDER BY space, seat, place"
        }
        Kind::Worked => "SELECT space, hold, at FROM worked ORDER BY space, hold",
        Kind::Begun => "SELECT space, region, fact FROM begun ORDER BY space, region, fact",
        Kind::Counted => {
            "SELECT space, fact, measure, grouped, once, since FROM counted
             ORDER BY space, fact, measure, grouped, once"
        }
        Kind::Turn => {
            "SELECT space, registration, incarnation, name, open, written FROM turn
             ORDER BY space, registration, incarnation, name"
        }
        Kind::Fetched => {
            "SELECT space, registration, incarnation, name, task, revision FROM turn_fetched
             ORDER BY space, registration, incarnation, name, place"
        }
        Kind::Lacks => return None,
    })
}

/// Says whether this store keeps records of a kind.
pub(crate) const fn keeps(kind: Kind) -> bool {
    drained(kind).is_some()
}

/// Returns the statement that writes one record of a kind from its fields, in their order; none
/// for the regions a fact covers, which `cover` writes.
const fn filled(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Time => "UPDATE clock SET latest = max(latest, ?1)",
        Kind::Head => {
            "INSERT INTO head (space, generation, revision, time) VALUES (?1, ?2, ?3, ?4)"
        }
        Kind::Entry => {
            "INSERT INTO entry (space, generation, revision, time, author, id, written)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        }
        Kind::Fact => {
            "INSERT INTO fact (space, id, written, revision, due) VALUES (?1, ?2, ?3, ?4, ?5)"
        }
        Kind::Party => "INSERT INTO fact_party (space, fact, party) VALUES (?1, ?2, ?3)",
        Kind::Seat | Kind::Prefix | Kind::Interval | Kind::Every | Kind::Lacks => return None,
        Kind::Appended => {
            "INSERT INTO appended (space, revision, place, measure, grouped, time, amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        }
        Kind::SeatHead => "INSERT INTO seat_head (space, seat, advanced) VALUES (?1, ?2, ?3)",
        Kind::Signal => {
            "INSERT INTO signal (space, signal, about, at, value, due)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
        }
        Kind::Refusal => REFUSAL,
        Kind::LastAble => "INSERT INTO last_able (space, at) VALUES (?1, ?2)",
        Kind::Cursor => {
            "INSERT INTO cursor (space, follower, generation, revision) VALUES (?1, ?2, ?3, ?4)"
        }
        Kind::Served => {
            "INSERT INTO served (space, seat, place, word, fact) VALUES (?1, ?2, ?3, ?4, ?5)"
        }
        Kind::Worked => "INSERT INTO worked (space, hold, at) VALUES (?1, ?2, ?3)",
        Kind::Counted => {
            "INSERT INTO counted (space, fact, measure, grouped, once, since)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
        }
        Kind::Begun => "INSERT INTO begun (space, region, fact) VALUES (?1, ?2, ?3)",
        Kind::Turn => {
            "INSERT INTO turn (space, registration, incarnation, name, open, written)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
        }
        Kind::Fetched => FETCHED,
    })
}

/// Writes a task a turn fetched, at the next place of the turn's list: an export holds each
/// turn's tasks in their order.
const FETCHED: &str = "INSERT INTO turn_fetched
         (space, registration, incarnation, name, task, revision, place)
     SELECT ?1, ?2, ?3, ?4, ?5, ?6, count(*) FROM turn_fetched
     WHERE space = ?1 AND registration = ?2 AND incarnation = ?3 AND name = ?4";

/// Writes a count of refusals, keeping the larger where the store already counts it: a refusal's
/// count never goes back, as the plane's counts of ids do not (§9, clause 3).
pub(crate) const REFUSAL: &str = "INSERT INTO refusal (space, code, rule, author, count)
     VALUES (?1, ?2, ?3, ?4, ?5)
     ON CONFLICT (space, code, rule, author) DO UPDATE SET count = max(count, excluded.count)";

/// Returns every record a store holds, kind by kind, read on `connection` in whatever
/// transaction it holds.
pub(crate) fn drain(connection: &Connection) -> Result<Vec<Record>, Error> {
    let mut records = Vec::new();
    for kind in Kind::ALL {
        let Some(query) = drained(kind) else {
            continue;
        };
        let mut statement = connection.prepare(query).map_err(fault)?;
        let width = statement.column_count();
        let mut rows = statement.query([]).map_err(fault)?;
        while let Some(row) = rows.next().map_err(fault)? {
            let fields = (0..width)
                .map(|column| field(row.get_ref(column).map_err(fault)?, kind, column))
                .collect::<Result<Vec<Field>, Error>>()?;
            records.push(Record { kind, fields });
        }
    }
    Ok(records)
}

/// Returns the field a column holds: an amount is the measure's own, a time or a due time that
/// may be none is a number or none, and every other integer is a number of the kernel.
fn field(value: ValueRef<'_>, kind: Kind, column: usize) -> Result<Field, Error> {
    let maybe = matches!((kind, column), (Kind::Fact, 4) | (Kind::Signal, 5));
    Ok(match value {
        ValueRef::Null if maybe => Field::Maybe(None),
        ValueRef::Integer(kept) if maybe => Field::Maybe(Some(natural(kept)?)),
        ValueRef::Integer(kept) if matches!((kind, column), (Kind::Appended, 6)) => {
            Field::Amount(kept)
        }
        ValueRef::Integer(kept) => Field::Number(natural(kept)?),
        ValueRef::Text(text) => {
            Field::Text(String::from_utf8(text.to_vec()).map_err(|_| Error::Unreadable)?)
        }
        ValueRef::Blob(bytes) => Field::Bytes(bytes.to_vec()),
        ValueRef::Null | ValueRef::Real(_) => return Err(Error::Unreadable),
    })
}

/// Returns the value a field is written as.
fn value(field: &Field) -> Result<Value, Error> {
    Ok(match field {
        Field::Number(kept) | Field::Maybe(Some(kept)) => Value::Integer(number(*kept)?),
        Field::Amount(amount) => Value::Integer(*amount),
        Field::Text(text) => Value::Text(text.clone()),
        Field::Bytes(bytes) => Value::Blob(bytes.clone()),
        Field::Maybe(None) => Value::Null,
    })
}

/// Returns a record's text field at a place.
fn text(record: &Record, place: usize) -> Result<String, Error> {
    match record.fields.get(place) {
        Some(Field::Text(text)) => Ok(text.clone()),
        Some(Field::Number(_) | Field::Amount(_) | Field::Bytes(_) | Field::Maybe(_)) | None => {
            Err(Error::Unreadable)
        }
    }
}

/// Returns a record's number field at a place, as SQLite's integer.
fn integer(record: &Record, place: usize) -> Result<i64, Error> {
    match record.fields.get(place) {
        Some(Field::Number(kept)) => number(*kept).map_err(|_| Error::Unreadable),
        Some(Field::Text(_) | Field::Amount(_) | Field::Bytes(_) | Field::Maybe(_)) | None => {
            Err(Error::Unreadable)
        }
    }
}

/// Returns the row a record of a region writes, its space, and its fact.
fn covered(record: &Record) -> Result<(String, String, Cover), Error> {
    let (space, fact, role) = (text(record, 0)?, text(record, 1)?, text(record, 2)?);
    let cover = match record.kind {
        Kind::Seat => {
            let point = text(record, 3)?;
            let numbered = number_of(&kernel::shape::ledger::Name(point.clone()));
            Cover::Seat {
                role,
                point,
                numbered,
            }
        }
        Kind::Prefix => {
            let prefix = text(record, 3)?;
            let numbered = number_of(&kernel::shape::ledger::Name(prefix.clone()));
            Cover::Prefix {
                role,
                prefix,
                numbered,
            }
        }
        Kind::Interval => {
            let (first, last) = (integer(record, 4)?, integer(record, 5)?);
            if first > last {
                return Err(Error::Unreadable);
            }
            Cover::Interval {
                role,
                within: text(record, 3)?,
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
    Ok((space, fact, cover))
}

/// Writes every record into a store on `connection`, in whatever transaction it holds, building
/// again the rows of what each fact covers, and nothing of a kind the export's store did not keep.
/// A record the store cannot take, one that repeats a key among them, is unreadable.
pub(crate) fn fill(connection: &Connection, records: &[Record]) -> Result<(), Error> {
    let mut covers: BTreeMap<(String, String), Vec<Cover>> = BTreeMap::new();
    let mut prepared =
        Kind::ALL.map(|kind| filled(kind).map(|query| connection.prepare(query).map_err(fault)));
    let mut content = connection
        .prepare("INSERT INTO content (space, revision, content) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    for record in records {
        // A kind the export's store did not keep is none of it, which writes nothing.
        if record.kind == Kind::Lacks {
            continue;
        }
        let place = Kind::ALL.iter().position(|kind| *kind == record.kind);
        let Some(statement) = place
            .and_then(|place| prepared.get_mut(place))
            .and_then(Option::as_mut)
        else {
            let (space, fact, cover) = covered(record)?;
            covers.entry((space, fact)).or_default().push(cover);
            continue;
        };
        let statement = statement.as_mut().map_err(|failed| *failed)?;
        let values = record
            .fields
            .iter()
            .map(value)
            .collect::<Result<Vec<Value>, Error>>()?;
        if let (Kind::Entry, [space, generation, revision, written @ .., kept]) =
            (record.kind, values.as_slice())
        {
            let entry = [space, generation, revision].into_iter().chain(written);
            statement
                .execute(params_from_iter(entry))
                .map_err(|_| Error::Unreadable)?;
            content
                .execute(params![space, revision, kept])
                .map_err(|_| Error::Unreadable)?;
        } else {
            statement
                .execute(params_from_iter(&values))
                .map_err(|_| Error::Unreadable)?;
        }
    }
    let mut covering = Covering::on(connection)?;
    for ((space, fact), rows) in &covers {
        covering.write(space, fact, rows)?;
    }
    Ok(())
}
