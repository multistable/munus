// SPDX-License-Identifier: Apache-2.0
//! The turns (§4.6, §10): each kept as a step or a pull gives it, in place of the one before
//! under its key, with what it is found by, and read by one of its three keys. A turn is no fact:
//! the store keeps its bytes, whether it is open as written, and each task it fetched with the
//! revision its pull saw, in the order given, and decides nothing of it.
//!
//! A step writes its turns in its own transaction, after its facts, once it has found each the
//! turn it was read over (`commit`). A pull's turn is
//! one `BEGIN IMMEDIATE` transaction of its own, which compares the turn under the key with the one
//! its decider read, byte for byte, and writes it only where they are one, so that a pull decided
//! on a turn that a step or another pull has moved since writes nothing. A read is made in the
//! transaction `ledger` opens at a head, as every read of a step is.

use kernel::shape::ledger::{Generation, Id, Name, Revision, Space};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, TransactionBehavior, params};
use store::kept::form;
use store::{Error, Fetched, Keep, Turn, TurnBy, TurnOver};

use crate::fault::fault;
use crate::keys::{self, natural, number};

/// The columns a turn is read back by, which [`turned`] reads in this order.
const READ: &str = "SELECT registration, incarnation, name, open, written FROM turn";

/// Writes each turn in place of the one before under its key, and the tasks it fetched in place
/// of those it fetched before, in whatever transaction `connection` holds.
pub(crate) fn write<'t>(
    connection: &Connection,
    space: &Space,
    turns: impl IntoIterator<Item = &'t Turn>,
) -> Result<(), Error> {
    let space = keys::space(space);
    let mut turn = connection
        .prepare(
            "INSERT INTO turn (space, registration, incarnation, name, open, written)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (space, registration, incarnation, name)
             DO UPDATE SET open = excluded.open, written = excluded.written",
        )
        .map_err(fault)?;
    let mut cleared = connection
        .prepare(
            "DELETE FROM turn_fetched
             WHERE space = ?1 AND registration = ?2 AND incarnation = ?3 AND name = ?4",
        )
        .map_err(fault)?;
    let mut fetched = connection
        .prepare(
            "INSERT OR IGNORE INTO turn_fetched
                 (space, registration, incarnation, name, task, revision, place)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .map_err(fault)?;
    for each in turns {
        let incarnation = number(each.incarnation.0)?;
        let key = (
            each.registration.0.as_str(),
            incarnation,
            each.name.0.as_str(),
        );
        turn.execute(params![
            space,
            key.0,
            key.1,
            key.2,
            i64::from(each.open),
            each.written
        ])
        .map_err(fault)?;
        cleared
            .execute(params![space, key.0, key.1, key.2])
            .map_err(fault)?;
        for (place, task) in each.fetched.iter().enumerate() {
            fetched
                .execute(params![
                    space,
                    key.0,
                    key.1,
                    key.2,
                    task.task.0,
                    number(task.revision.0)?,
                    i64::try_from(place).map_err(|_| Error::TooLarge)?
                ])
                .map_err(fault)?;
        }
    }
    Ok(())
}

/// Keeps a pull's turn, in one transaction of its own, only where the turn under its key is still
/// the one whose bytes `read` holds, or there is none where `read` is none.
pub(crate) fn pull(
    connection: &mut Connection,
    space: &Space,
    turn: &Turn,
    read: Option<&[u8]>,
) -> Result<Keep, Error> {
    form::turn(turn)?;
    let keeping = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    if standing(&keeping, space, turn)?.as_deref() != read {
        return Ok(Keep::Moved);
    }
    write(&keeping, space, [turn])?;
    keeping.commit().map_err(fault)?;
    Ok(Keep::Kept)
}

/// Returns the bytes of the turn standing under `turn`'s key, or none where none stands.
fn standing(connection: &Connection, space: &Space, turn: &Turn) -> Result<Option<Vec<u8>>, Error> {
    connection
        .query_row(
            "SELECT written FROM turn
             WHERE space = ?1 AND registration = ?2 AND incarnation = ?3 AND name = ?4",
            params![
                keys::space(space),
                turn.registration.0,
                number(turn.incarnation.0)?,
                turn.name.0
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(fault)
}

/// Returns the key of each turn of `turns` that is not, under its key, the turn it was read over,
/// in their order, read in whatever transaction `connection` holds.
pub(crate) fn moved(
    connection: &Connection,
    space: &Space,
    turns: &[TurnOver],
) -> Result<Vec<(Id, Generation, Name)>, Error> {
    let mut changed = Vec::new();
    for over in turns {
        if standing(connection, space, &over.turn)? != over.read {
            let turn = &over.turn;
            changed.push((
                turn.registration.clone(),
                turn.incarnation,
                turn.name.clone(),
            ));
        }
    }
    Ok(changed)
}

/// Returns the turns of `space` that one of their three keys finds, read in whatever transaction
/// `at` holds, which `ledger` opens at a head.
pub(crate) fn found_by(
    at: &Transaction<'_>,
    space: &Space,
    by: &TurnBy,
) -> Result<Vec<Turn>, Error> {
    let kept = keys::space(space);
    let turns = match by {
        TurnBy::Key(registration, incarnation, name) => found(
            at,
            &format!(
                "{READ} WHERE space = ?1 AND registration = ?2 AND incarnation = ?3 AND name = ?4"
            ),
            params![kept, registration.0, number(incarnation.0)?, name.0],
        )?,
        TurnBy::Fetched(task) => found(
            at,
            "SELECT turn.registration, turn.incarnation, turn.name, turn.open, turn.written
             FROM turn_fetched JOIN turn ON turn.space = turn_fetched.space
                 AND turn.registration = turn_fetched.registration
                 AND turn.incarnation = turn_fetched.incarnation AND turn.name = turn_fetched.name
             WHERE turn_fetched.space = ?1 AND turn_fetched.task = ?2
             ORDER BY turn_fetched.revision, turn.registration, turn.incarnation, turn.name",
            params![kept, task.0],
        )?,
        TurnBy::Open(registration) => found(
            at,
            &format!(
                "{READ} WHERE space = ?1 AND registration = ?2 AND open = 1
                 ORDER BY incarnation, name"
            ),
            params![kept, registration.0],
        )?,
    };
    turns
        .into_iter()
        .map(|turn| fetched(at, kept, turn))
        .collect()
}

/// Returns the turns a query of [`READ`]'s columns finds, each with no task fetched yet.
fn found(connection: &Transaction<'_>, query: &str, keys: impl Params) -> Result<Vec<Turn>, Error> {
    let mut statement = connection.prepare(query).map_err(fault)?;
    let rows = statement
        .query_map(keys, |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Vec<u8>>(4)?,
            ))
        })
        .map_err(fault)?;
    rows.map(|row| {
        let (registration, incarnation, name, open, written) = row.map_err(fault)?;
        Ok(Turn {
            registration: Id(registration),
            incarnation: Generation(natural(incarnation)?),
            name: Name(name),
            open: open != 0,
            fetched: Vec::new(),
            written,
        })
    })
    .collect()
}

/// Returns `turn` with each task it fetched, in the order it was given.
fn fetched(connection: &Transaction<'_>, space: &str, mut turn: Turn) -> Result<Turn, Error> {
    let mut statement = connection
        .prepare(
            "SELECT task, revision FROM turn_fetched
             WHERE space = ?1 AND registration = ?2 AND incarnation = ?3 AND name = ?4
             ORDER BY place",
        )
        .map_err(fault)?;
    let rows = statement
        .query_map(
            params![
                space,
                turn.registration.0,
                number(turn.incarnation.0)?,
                turn.name.0
            ],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .map_err(fault)?;
    turn.fetched = rows
        .map(|row| {
            let (task, revision) = row.map_err(fault)?;
            Ok(Fetched {
                task: Id(task),
                revision: Revision(natural(revision)?),
            })
        })
        .collect::<Result<Vec<Fetched>, Error>>()?;
    Ok(turn)
}
