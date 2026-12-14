// SPDX-License-Identifier: Apache-2.0
//! The turns on Postgres read (§4.6, §10): a turn by one of its three keys, in one statement, at
//! the head it is read at, as every read of a step is: each turn found with its tasks in their
//! order, the turns that showed a task in the order of the revision their pull saw it at and then
//! of their keys, and a registration's open turns in the order of their incarnation and name. How
//! they are written is `commit::turned`'s.

use kernel::shape::ledger::{Generation, Id, Name, Revision, Space};
use kernel::shape::turn::Fetched;
use store::kept::keys::{natural, number};
use store::{Error, Turn, TurnBy, Turns};
use tokio_postgres::Row;
use tokio_postgres::types::Type;

use super::headed;
use crate::Postgres;
use crate::fault::{column, text};
use crate::flight::Parameters;

/// The columns of a turn found, with the tasks it fetched and their revisions, in their order.
const FOUND: &str = "found.registration, found.incarnation, found.name, found.open,
    found.written, ARRAY(SELECT task FROM {s}.turn_fetched AS listed WHERE listed.space = $1
        AND listed.registration = found.registration AND listed.incarnation = found.incarnation
        AND listed.name = found.name ORDER BY listed.place),
    ARRAY(SELECT revision FROM {s}.turn_fetched AS listed WHERE listed.space = $1
        AND listed.registration = found.registration AND listed.incarnation = found.incarnation
        AND listed.name = found.name ORDER BY listed.place)";

/// A turn by its key.
const BY_KEY: &str = "LEFT JOIN LATERAL (SELECT * FROM {s}.turn WHERE space = $1
        AND registration = $2 AND incarnation = $3 AND name = $4) AS found ON true";

/// The turns that showed a task, in the order of the revision their pull saw it at, then of their
/// keys.
const BY_FETCHED: &str = "LEFT JOIN LATERAL (SELECT turn.*, showed.revision AS seen
        FROM {s}.turn_fetched AS showed JOIN {s}.turn ON turn.space = showed.space
            AND turn.registration = showed.registration
            AND turn.incarnation = showed.incarnation AND turn.name = showed.name
        WHERE showed.space = $1 AND showed.task = $2) AS found ON true
    ORDER BY found.seen, found.registration, found.incarnation, found.name";

/// A registration's turns open as they were last kept, in the order of their incarnation and name.
const BY_OPEN: &str = "LEFT JOIN LATERAL (SELECT * FROM {s}.turn
        WHERE space = $1 AND registration = $2 AND open) AS found ON true
    ORDER BY found.incarnation, found.name";

impl Postgres {
    /// Returns the turns of a space that one of their three keys finds, with the era and the head
    /// they were read at, in one statement.
    pub(super) async fn found(&self, space: &Space, by: &TurnBy) -> Result<Turns, Error> {
        let (body, first, name): (&str, &Id, Option<&Name>) = match by {
            TurnBy::Key(registration, _, name) => (BY_KEY, registration, Some(name)),
            TurnBy::Fetched(task) => (BY_FETCHED, task, None),
            TurnBy::Open(registration) => (BY_OPEN, registration, None),
        };
        let incarnation = match by {
            TurnBy::Key(_, incarnation, _) => number(incarnation.0)?,
            TurnBy::Fetched(_) | TurnBy::Open(_) => 0,
        };
        let first = first.0.as_bytes().to_vec();
        let name = name.map(|name| name.0.as_bytes().to_vec());
        let mut named: Parameters<'_> = vec![(&first, Type::BYTEA)];
        if let Some(name) = &name {
            named.push((&incarnation, Type::INT8));
            named.push((name, Type::BYTEA));
        }
        let rows = (self.carried(space, &format!("{FOUND} {{JOINED}} {body}"), &named)).await?;
        let (era, head) = headed(rows.first())?;
        let mut turns = Vec::new();
        for row in &rows {
            if let Some(turn) = turned(row)? {
                turns.push(turn);
            }
        }
        Ok(Turns { era, head, turns })
    }
}

/// Returns the turn a row of a read holds after the era and the head, none where the read found
/// none.
fn turned(row: &Row) -> Result<Option<Turn>, Error> {
    let registration: Option<Vec<u8>> = column(row, 4)?;
    let Some(registration) = registration else {
        return Ok(None);
    };
    let incarnation: i64 = column(row, 5)?;
    let tasks: Vec<Vec<u8>> = column(row, 9)?;
    let revisions: Vec<i64> = column(row, 10)?;
    if tasks.len() != revisions.len() {
        return Err(Error::Unreadable);
    }
    let fetched = tasks
        .into_iter()
        .zip(revisions)
        .map(|(task, revision)| {
            Ok(Fetched {
                task: Id(text(task)?),
                revision: Revision(natural(revision)?),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Some(Turn {
        registration: Id(text(registration)?),
        incarnation: Generation(natural(incarnation)?),
        name: Name(text(column(row, 6)?)?),
        open: column(row, 7)?,
        fetched,
        written: column(row, 8)?,
    }))
}
