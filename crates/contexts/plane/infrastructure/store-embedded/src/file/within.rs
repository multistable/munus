// SPDX-License-Identifier: Apache-2.0
//! The thirteenth migration, which makes no table and writes rows: each task still waiting is
//! found within its seat by the read by overlap of regions, so that a door opened over it finds it
//! (§8.4). A step writes that row with each task since; a file written before holds none, so the
//! opening of a file at the twelfth version moves it forward, the one migration a store applies
//! to a file made before, since it adds only what the facts it holds already say. The file's
//! `user_version`, 13 once it has run, is the record that it ran.
//!
//! A task is waiting where the bytes the plane wrote of it, in its spelling 1 or 2, hold the case
//! `Waiting` with no time it was set aside, as a step's keys find it within its seat; its seat is
//! that case's `to`. The store reads that much of them, in SQLite's own reading of JSON, and
//! nothing else; each row it writes is the row a step writes for the seat (`store::kept::cover`).

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use rusqlite::{Connection, TransactionBehavior};
use store::kept::cover;

use super::Attempt;
use crate::cover::Covering;
use crate::fault::Unopened;

/// The version a file is moved forward from at its opening.
pub(crate) const PREVIOUS: i64 = 12;

/// The facts that are tasks waiting and not set aside, with their space, their id and their seat.
const WAITING: &str = "
SELECT space, id,
    json_extract(CAST(written AS TEXT), '$.task.Waiting.to.space'),
    json_extract(CAST(written AS TEXT), '$.task.Waiting.to.role'),
    json_extract(CAST(written AS TEXT), '$.task.Waiting.to.point')
FROM fact
WHERE json_valid(CAST(written AS TEXT))
    AND json_type(CAST(written AS TEXT), '$.task.Waiting') = 'object'
    AND json_type(CAST(written AS TEXT), '$.task.Waiting.aside') = 'null'
";

/// A waiting task's space, id and seat, as the file keeps them.
type Waiting = (String, String, String, String, String);

/// Moves a file at the version [`PREVIOUS`] forward to the next: in one transaction that waits
/// on any other writer and reads the version again inside it, the row of each task waiting within
/// its seat, and then the version. A file at any other version is left as it is, for its opening
/// to hold, and costs one read.
///
/// # Errors
///
/// A failure of SQLite's, `SQLITE_BUSY` among them, or the store's error where a seat is past what
/// a row holds; nothing is written then.
pub(crate) fn forward(connection: &mut Connection) -> Result<(), Attempt> {
    let version = |connection: &Connection| -> Result<i64, rusqlite::Error> {
        connection.query_row("PRAGMA user_version", [], |row| row.get(0))
    };
    if version(connection)? != PREVIOUS {
        return Ok(());
    }
    let moving = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if version(&moving)? != PREVIOUS {
        return Ok(());
    }
    let waiting: Vec<Waiting> = moving
        .prepare(WAITING)?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let refused = |error| Attempt::Refused(Unopened::Store(error));
    {
        let mut covering = Covering::on(&moving).map_err(refused)?;
        for (space, id, within, role, point) in waiting {
            let seat = Seat {
                space: Space(Name(within)),
                role: Name(role),
                point: Name(point),
            };
            let rows: Vec<_> = cover::cover(&Region::Seat(seat))
                .map_err(refused)?
                .into_iter()
                .collect();
            covering.write(&space, &id, &rows).map_err(refused)?;
        }
    }
    moving.pragma_update(None, "user_version", PREVIOUS + 1)?;
    Ok(moving.commit()?)
}
