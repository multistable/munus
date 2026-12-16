// SPDX-License-Identifier: Apache-2.0
//! The reads by many ids held to the port's order on a real Postgres, over a store of 100,000
//! facts and entries in 100 spaces, its statistics taken, where the order the server finds rows in
//! is neither: it keeps the facts in the order of their numbers, not their ids' bytes, and finds
//! entries by an index on their ids, not their revisions. And the read by a party and the start
//! of an id held to its plan: each fact by its key, never the space's facts read whole.

use tokio_postgres::types::{ToSql, Type};

use super::{BY_ENTRIES, BY_FACTS, BY_PARTY_BEGINS, reading};
use crate::courier::tests::{Node, dropped, loaded, nodes, ran};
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

/// Loads a store's schema with a seat of 20,000 tasks and 5 holds in the space `s1`, every one
/// named by it, beside 80,000 facts of other parties in 4 other spaces, and takes the statistics of
/// the tables the read reads.
async fn busy(client: &tokio_postgres::Client, schema: &str) {
    for statement in [
        "INSERT INTO {s}.fact (space, id, written, revision)
         SELECT convert_to('s' || (n % 5), 'UTF8'), convert_to('task-' || n, 'UTF8'),
             '\\x00'::bytea, n FROM generate_series(1, 100000) AS n",
        "INSERT INTO {s}.fact (space, id, written, revision)
         SELECT 's1'::bytea, convert_to('hold-' || n, 'UTF8'), '\\x00'::bytea, n
         FROM generate_series(1, 5) AS n",
        "INSERT INTO {s}.fact_party (space, party, fact)
         SELECT space, CASE WHEN space = 's1'::bytea THEN 'busy'::bytea
             ELSE convert_to('p' || revision % 50, 'UTF8') END, id FROM {s}.fact",
        "ANALYZE {s}.fact, {s}.fact_party",
    ] {
        client
            .query_typed(&written(statement, schema), &[])
            .await
            .unwrap();
    }
}

/// A read by a party and the start of an id reads each fact by its key, whatever share of the
/// party's facts the start holds.
///
/// Scenario: a store on a real Postgres in which a seat of the space `s1` is named by its 20,000
/// tasks and 5 holds, beside 80,000 facts of other parties in 4 spaces, its statistics taken; the
/// server's plan of the read of the seat's facts that begin `hold-`, and of those that begin
/// `task-`, each run.
///
/// Expected behavior:
/// - the first finds the 5 holds, the second the 20,000 tasks;
/// - no node of either reads `fact` or `fact_party` whole, and `fact` is read by its primary key
///   alone.
#[test]
fn a_read_by_a_party_and_a_start_reads_each_fact_by_its_key() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("party_begins_plans", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        busy(&client, &schema).await;
        let (space, party) = (b"s1".to_vec(), b"busy".to_vec());
        let mut plans = Vec::new();
        for start in [b"hold-".to_vec(), b"task-".to_vec()] {
            let values = [
                (&space as &(dyn ToSql + Sync), Type::BYTEA),
                (&party, Type::BYTEA),
                (&start, Type::BYTEA),
            ];
            plans.push(nodes(
                &ran(&client, &schema, &reading(BY_PARTY_BEGINS), &values).await,
            ));
        }
        dropped(&client, &schema).await;

        let found: Vec<String> = (plans.iter())
            .map(|plan| plan.first().map_or_default(|top| top.rows.clone()))
            .collect();
        assert_eq!(found, ["5", "20000"]);
        let whole: Vec<&Node> = (plans.iter().flatten())
            .filter(|node| node.kind.contains("Seq Scan"))
            .filter(|node| ["fact", "fact_party"].contains(&node.relation.as_str()))
            .collect();
        assert_eq!(whole, Vec::<&Node>::new());
        let facts: Vec<(&str, &str)> = (plans.iter().flatten())
            .filter(|node| node.relation == "fact")
            .map(|node| (node.kind.as_str(), node.index.as_str()))
            .collect();
        assert_eq!(
            facts,
            [("Index Scan", "fact_pkey"), ("Index Scan", "fact_pkey")]
        );
    });
}
