// SPDX-License-Identifier: Apache-2.0
//! The reads by many ids held to the port's order on a real Postgres, over a store of 100,000
//! facts and entries in 100 spaces, its statistics taken, where the order the server finds rows in
//! is neither: it keeps the facts in the order of their numbers, not their ids' bytes, and finds
//! entries by an index on their ids, not their revisions.

use tokio_postgres::types::{ToSql, Type};

use super::{BY_ENTRIES, BY_FACTS, reading};
use crate::courier::tests::{dropped, loaded};
use crate::migration::written;
use crate::scratch::{connected, made, named, quoted, runtime};

/// The ids of the facts or entries of the space `s10` numbered `n` for each of `numbers`, with the
/// prefix given: the store's keys of them.
fn ids(prefix: &str, numbers: &[u32]) -> Vec<Vec<u8>> {
    (numbers.iter())
        .map(|n| format!("{prefix}{n}").into_bytes())
        .collect()
}

/// A read by many ids finds facts in the order of their ids, by their bytes, and entries in the
/// order of their revisions, where the server keeps and finds them in other orders.
///
/// Scenario: a store on a real Postgres holding 100,000 facts and entries in 100 spaces, fact and
/// entry `n` written at revision `n`, its statistics taken. In the space `s10`, the facts of all
/// its thousand numbers are read by their ids, and the entries numbered 110, 1,010 and 10,010.
///
/// Expected behavior:
/// - the facts are found in the order of their ids' bytes, `f10`, `f1010`, `f10010` and so on, not
///   of their numbers;
/// - the three entries are found in the order of their revisions, 110, 1,010, 10,010, not of
///   their ids.
#[test]
fn a_read_by_many_ids_finds_facts_by_their_ids_and_entries_by_their_revisions() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("by_ids_order", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        loaded(&client, &schema).await;
        let space = b"s10".to_vec();
        let numbers: Vec<u32> = (0..1000).map(|k| k * 100 + 10).collect();
        let facts = ids("f", &numbers);
        let entries = ids("e", &[10_010, 110, 1010]);
        let found = |body: &'static str, keys: Vec<Vec<u8>>| {
            let (client, schema, space) = (&client, &schema, &space);
            async move {
                let values: [(&(dyn ToSql + Sync), Type); 2] =
                    [(space, Type::BYTEA), (&keys, Type::BYTEA_ARRAY)];
                let rows = client
                    .query_typed(&written(&reading(body), schema), &values)
                    .await
                    .unwrap();
                rows.iter()
                    .filter_map(|row| row.get::<_, Option<Vec<u8>>>(4))
                    .collect::<Vec<Vec<u8>>>()
            }
        };
        let by_facts = found(BY_FACTS, facts.clone()).await;
        let by_entries = found(BY_ENTRIES, entries).await;
        dropped(&client, &schema).await;

        let mut sorted = facts;
        sorted.sort();
        assert_eq!(by_facts, sorted);
        assert_eq!(by_entries, ids("e", &[110, 1010, 10_010]));
    });
}
