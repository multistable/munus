// SPDX-License-Identifier: Apache-2.0
//! A store made at an older version, moved forward to the version the store reads, by its opening
//! (`Schema::at`) and by `munus migrate`: in one transaction under the lock on the table
//! `version`, the version read again inside it, each migration after the one it holds applied in
//! order, and then the version, the record that they ran.
//!
//! A store at the fifth version is given the rows of the sixth (`within`). The seventh makes the
//! tables of what a step carries and of the turns, and writes nothing into them: a store at an
//! older version refused every step and every import that would have written them, so it holds
//! nothing they would hold, a hold begun among them, since no take landed on it.

use tokio_postgres::types::{ToSql, Type};

use super::within::{WITHIN, within};
use super::{BEGIN, LOCK};
use crate::fault::fault;
use crate::handle::{READ_VERSION, Shared, opening};
use crate::migration::{MIGRATIONS, version, written};
use crate::unopened::{Unopened, opened};

/// The oldest version a store is moved forward from.
const OLDEST: i64 = 5;

/// Writes the version the migrations reached.
const MOVED: &str = "UPDATE {s}.version SET version = $1";

/// Says whether a store held at the version `holds` is moved forward: one at [`OLDEST`] or after,
/// and before the version the store reads.
pub(crate) fn movable(holds: i64) -> bool {
    (OLDEST..version()).contains(&holds)
}

/// Moves a store at a version [`movable`] says forward to the version the store reads, in one
/// transaction under the lock on the table `version`, the version read again inside it. A store at
/// any other version, or none, is left as it is, for its opening to answer.
///
/// # Errors
///
/// [`Unopened::Store`] when the server is not reached, a statement fails, or a seat is past what a
/// row holds; nothing is written then, since the transaction ends with the connection.
pub(crate) async fn forward(shared: &Shared) -> Result<(), Unopened> {
    let refused = |failure| Unopened::Store(fault(failure));
    let client = opening(shared).await?;
    client.disarm();
    client.batch_execute(BEGIN).await.map_err(refused)?;
    let lock = written(LOCK, &shared.quoted);
    client.query_typed(&lock, &[]).await.map_err(refused)?;
    let read = written(READ_VERSION, &shared.quoted);
    let holds = client.query_typed_opt(&read, &[]).await.map_err(refused)?;
    let holds = holds.map(|row| opened::<i64>(&row, 0)).transpose()?;
    let Some(holds) = holds.filter(|holds| movable(*holds)) else {
        return client.batch_execute("ROLLBACK").await.map_err(refused);
    };
    if holds < WITHIN {
        within(&client, shared).await?;
    }
    let after =
        usize::try_from(holds).map_or(&[][..], |held| MIGRATIONS.get(held..).unwrap_or_default());
    for statement in after.iter().flat_map(|migration| migration.iter()) {
        let statement = written(statement, &shared.quoted);
        client
            .execute_typed(&statement, &[])
            .await
            .map_err(refused)?;
    }
    let reads = version();
    let moved: [(&(dyn ToSql + Sync), Type); 1] = [(&reads, Type::INT8)];
    let version = written(MOVED, &shared.quoted);
    client
        .execute_typed(&version, &moved)
        .await
        .map_err(refused)?;
    client.batch_execute("COMMIT").await.map_err(refused)
}
