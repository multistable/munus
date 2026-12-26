// SPDX-License-Identifier: Apache-2.0
//! The read by overlap of regions and the start of an id held to its plan on a real Postgres: at a
//! seat where many tasks wait, the few holds over it are found by a range of a key, and each fact
//! is read by its own.

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use store::kept::keys;
use tokio_postgres::types::{ToSql, Type};

use super::super::Value;
use super::overlapping_begins;
use crate::courier::tests::{Node, dropped, nodes, ran};
use crate::ledger::reading;
use crate::migration::written;
use crate::scratch::{connected, made, named, quoted, runtime};

/// Loads a store's schema with 20,000 tasks in each of 3 spaces, those of the space `s1` waiting at
/// one seat of `role`, `busy`, and the others at 50 seats; and with 200 holds in `s1`, 5 of them
/// over `busy`; and takes the statistics of the tables that hold them.
async fn waited(client: &tokio_postgres::Client, schema: &str, role: &Vec<u8>) {
    for (statement, values) in [
        (
            "INSERT INTO {s}.fact (space, id, written, revision)
             SELECT convert_to('s' || (n % 3), 'UTF8'), convert_to('task-' || n, 'UTF8'),
                 '\\x00'::bytea, n FROM generate_series(1, 60000) AS n
             UNION ALL
             SELECT 's1'::bytea, convert_to('hold-' || n, 'UTF8'), '\\x00'::bytea, n
             FROM generate_series(1, 200) AS n",
            Vec::new(),
        ),
        (
            "INSERT INTO {s}.cover_seat (space, fact, role, point)
             SELECT space, id, $1, CASE
                 WHEN space = 's1'::bytea AND (id >= 'task-'::bytea OR revision <= 5)
                     THEN 'busy'::bytea
                 ELSE convert_to('p' || revision % 50, 'UTF8') END
             FROM {s}.fact",
            vec![(role as &(dyn ToSql + Sync), Type::BYTEA)],
        ),
        ("ANALYZE {s}.fact, {s}.cover_seat", Vec::new()),
    ] {
        client
            .query_typed(&written(statement, schema), &values)
            .await
            .unwrap();
    }
}

/// A read by overlap and the start of an id finds the holds over a seat by a range of the key of
/// what each fact covers, and reads none of the tasks that wait there.
///
/// Scenario: a store on a real Postgres in which 20,000 tasks wait at the seat `busy` of the space
/// `s1`, which 5 of the space's 200 holds are over, beside 40,000 tasks in 2 other spaces, its
/// statistics taken; the server's plan of the read by overlap of that seat of the facts that begin
/// `hold-`, and of those that begin `task-`, each run.
///
/// Expected behavior:
/// - the first finds the 5 holds, the second the 20,000 tasks;
/// - the first searches the seats that facts cover by their primary key alone, whose search gives
///   5 rows and whose condition holds the start of the id, and holds none back by a filter;
/// - no node of the first reads `cover_seat` whole, and none of either reads `fact` whole: `fact`
///   is read by its primary key alone.
#[test]
fn a_read_by_overlap_and_a_start_reads_the_holds_over_a_seat_and_no_task_waiting_there() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("overlap_begins_plans", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        let text = |text: &str| Name(text.to_owned());
        let (ledger, agent) = (Space(text("s1")), text("agent"));
        let role = keys::role(&ledger, &agent).into_bytes();
        waited(&client, &schema, &role).await;
        let busy = Region::Seat(Seat {
            space: ledger,
            role: agent,
            point: text("busy"),
        });
        let space = b"s1".to_vec();
        let mut plans = Vec::new();
        for start in ["hold-", "task-"] {
            let (body, found) = overlapping_begins(&busy, start).unwrap();
            let mut values = vec![(&space as &(dyn ToSql + Sync), Type::BYTEA)];
            values.extend(found.iter().map(Value::parameter));
            plans.push(nodes(
                &ran(&client, &schema, &reading(&body), &values).await,
            ));
        }
        dropped(&client, &schema).await;

        let found: Vec<String> = (plans.iter())
            .map(|plan| plan.first().map_or_default(|top| top.rows.clone()))
            .collect();
        assert_eq!(found, ["5", "20000"]);
        let holds = plans.first().map_or(&[][..], Vec::as_slice);
        let searched: Vec<(&str, &str, bool)> = (holds.iter())
            .filter(|node| node.index.starts_with("cover_seat"))
            .map(|node| {
                let begins = node.condition.contains("fact >= ");
                (node.index.as_str(), node.rows.as_str(), begins)
            })
            .collect();
        assert_eq!(searched, [("cover_seat_pkey", "5", true)], "{holds:?}");
        let held_back: Vec<&Node> = (holds.iter())
            .filter(|node| node.relation == "cover_seat" && !node.removed.is_empty())
            .collect();
        assert_eq!(held_back, Vec::<&Node>::new());
        let whole: Vec<&Node> = (holds.iter())
            .filter(|node| node.kind.contains("Seq Scan") && node.relation == "cover_seat")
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
