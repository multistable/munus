// SPDX-License-Identifier: Apache-2.0
//! The sixth migration, which makes no table and writes rows: each task still waiting is found
//! within its seat by the read by overlap of regions, so that a door opened over it finds it
//! (§8.4). A step writes that row with each task since; a store written before holds none, so a
//! store at the fifth version is given them as it is moved forward (`forward`).
//!
//! A task is waiting where the bytes the plane wrote of it, in its spelling 1 or 2, hold the case
//! `Waiting` with no time it was set aside, as a step's keys find it within its seat; its seat is
//! that case's `to`. The store reads that much of them and nothing else, and reads it here rather
//! than in the server, whose text holds no U+0000 that a name may; each row it writes is the row a
//! step writes for the seat (`store::kept::cover`).

use std::collections::BTreeMap;

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use serde_json::Value;
use store::kept::cover::cover;
use tokio_postgres::Client;
use tokio_postgres::types::Type;

use crate::cover::{Columns, written as covering};
use crate::fault::fault;
use crate::handle::Shared;
use crate::migration::written;
use crate::unopened::{Unopened, opened};

/// The version whose migration these rows are: a store held at a version before it lacks them.
pub(super) const WITHIN: i64 = 6;

/// The facts whose bytes may be a waiting task's, with their space and id.
const FOUND: &str = "SELECT space, id, written FROM {s}.fact WHERE position($1 IN written) > 0";

/// Writes the row of each task waiting within its seat, in whatever transaction `client` holds.
///
/// # Errors
///
/// [`Unopened::Store`] when a statement fails, or a seat is past what a row holds.
pub(super) async fn within(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    let refused = |failure| Unopened::Store(fault(failure));
    let marker: &[u8] = br#""Waiting""#;
    let found = written(FOUND, &shared.quoted);
    let rows = client
        .query_typed(&found, &[(&marker, Type::BYTEA)])
        .await
        .map_err(refused)?;
    let mut spaces: BTreeMap<Vec<u8>, Columns> = BTreeMap::new();
    for row in &rows {
        let (space, id, bytes): (Vec<u8>, Vec<u8>, Vec<u8>) =
            (opened(row, 0)?, opened(row, 1)?, opened(row, 2)?);
        if let Some(seat) = waiting(&bytes) {
            let rows: Vec<_> = cover(&Region::Seat(seat))
                .map_err(Unopened::Store)?
                .into_iter()
                .collect();
            spaces.entry(space).or_default().add(&id, &rows);
        }
    }
    for (space, columns) in &spaces {
        for (text, parameters) in covering(|text| written(text, &shared.quoted), space, columns) {
            client
                .execute_typed(&text, &parameters)
                .await
                .map_err(refused)?;
        }
    }
    Ok(())
}

/// Returns the seat of the task the bytes `written` spell, where it is waiting and not set
/// aside; none for any other fact, or bytes that are no JSON.
fn waiting(written: &[u8]) -> Option<Seat> {
    let value: Value = serde_json::from_slice(written).ok()?;
    let task = value.get("task")?.get("Waiting")?;
    if !task.get("aside").is_some_and(Value::is_null) {
        return None;
    }
    let to = task.get("to")?;
    let name = |key: &str| Some(Name(to.get(key)?.as_str()?.to_owned()));
    Some(Seat {
        space: Space(name("space")?),
        role: name("role")?,
        point: name("point")?,
    })
}
