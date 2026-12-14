// SPDX-License-Identifier: Apache-2.0
//! The rights the user an address names must hold on its schema: to serve the store, `USAGE` on
//! the schema and `SELECT`, `INSERT`, `UPDATE` and `DELETE` on each table there; to make it, or
//! move it forward, `CREATE` on the schema too. Each is read from the server's own functions
//! (`has_schema_privilege`, `has_table_privilege`), one right at a time, since a list of rights
//! asks whether any is held. The store never grants itself a right.

use tokio_postgres::Client;
use tokio_postgres::types::{ToSql, Type};

use crate::fault::fault;
use crate::handle::Shared;
use crate::unopened::{Unopened, opened};

/// Whether the user holds `USAGE` and `CREATE` on the schema, each null where the database holds
/// no such schema, and the first table there, by name, on which it lacks one of the rights a step
/// needs.
const HELD: &str = "SELECT
    (SELECT has_schema_privilege(named.oid, 'USAGE') FROM pg_catalog.pg_namespace AS named
        WHERE named.nspname = $1),
    (SELECT has_schema_privilege(named.oid, 'CREATE') FROM pg_catalog.pg_namespace AS named
        WHERE named.nspname = $1),
    (SELECT class.relname::text FROM pg_catalog.pg_class AS class
        JOIN pg_catalog.pg_namespace AS named ON named.oid = class.relnamespace
        WHERE named.nspname = $1 AND class.relkind = 'r'
            AND NOT (has_table_privilege(class.oid, 'SELECT')
                AND has_table_privilege(class.oid, 'INSERT')
                AND has_table_privilege(class.oid, 'UPDATE')
                AND has_table_privilege(class.oid, 'DELETE'))
        ORDER BY class.relname LIMIT 1)";

/// What the store asks of the user's rights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// Serving the store: `USAGE`, and each table's rights.
    Serving,
    /// Making it, or moving it forward, which makes tables: `CREATE` too.
    Making,
}

/// Holds that the user holds every right serving the store needs.
///
/// # Errors
///
/// [`Unopened::Rights`] naming the first right it lacks; [`Unopened::Store`] where the read fails.
pub(super) async fn serving(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    held(client, shared, Asked::Serving).await
}

/// Holds that the user holds every right `asked` needs, where the database holds the schema: one
/// it does not hold is left for the opening to refuse as missing.
///
/// # Errors
///
/// As [`serving`].
pub(super) async fn held(client: &Client, shared: &Shared, asked: Asked) -> Result<(), Unopened> {
    let named: [(&(dyn ToSql + Sync), Type); 1] = [(&shared.name, Type::TEXT)];
    let row = client
        .query_typed_one(HELD, &named)
        .await
        .map_err(|failure| Unopened::Store(fault(failure)))?;
    let (usage, create, table): (Option<bool>, Option<bool>, Option<String>) =
        (opened(&row, 0)?, opened(&row, 1)?, opened(&row, 2)?);
    let (Some(usage), Some(create)) = (usage, create) else {
        return Ok(());
    };
    let lacks = if !usage {
        Some("`USAGE`".to_owned())
    } else if asked == Asked::Making && !create {
        Some("`CREATE`".to_owned())
    } else {
        table
            .map(|table| format!("`SELECT`, `INSERT`, `UPDATE` or `DELETE` on its table `{table}`"))
    };
    lacks.map_or(Ok(()), |lacks| {
        Err(Unopened::Rights {
            schema: shared.name.clone(),
            lacks,
        })
    })
}
