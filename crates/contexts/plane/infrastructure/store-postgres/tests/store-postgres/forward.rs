// SPDX-License-Identifier: Apache-2.0
//! A store a release before this one wrote, moved forward at its opening: each task it holds still
//! waiting is found within its seat, where a door opened over it reads what waits (§8.4).

use kernel::shape::ledger::Space;
use kernel::shape::seats::{Region, Seat};
use munus_store_postgres::Schema;
use store::{By, Commit, Keys, Ledger};

use crate::factory::{connected, emptied, named, quoted, runtime, url};
use crate::fixture::{fact, head, home, name, step};

/// Returns the line of the waiting task among the values the plane's spelling 1 wrote, pinned
/// beside the plane's own reader of them: set aside, at 18.
fn set_aside() -> &'static str {
    include_str!("../../../../application/machine/tests/machine/spell/spelling-1.txt")
        .lines()
        .find(|line| line.contains(r#""task":{"Waiting""#))
        .unwrap()
}

/// Returns the ids reads of the store in `schema` find within each region given.
async fn found(schema: &Schema, regions: &[Region]) -> Vec<Vec<String>> {
    let store = schema.open().await.unwrap();
    let mut found = Vec::new();
    for region in regions {
        let read = store.read(&home(), By::Region(region.clone())).await;
        found.push(read.unwrap().rows.into_iter().map(|row| row.id.0).collect());
    }
    found
}

/// A store at the version before the store's is moved forward when it is opened: each task still
/// waiting, and not set aside, is found within its seat, once, and the version records it.
///
/// Scenario: a store in a schema holds, from one step, two tasks as spelling 1 wrote them from the
/// pinned bytes, keyed as a release before this one keyed them, with nothing within a region: one
/// waiting, its set-aside time made none, and one set aside at 18; the tests' own connection sets
/// the schema back to version 5, the store's before, which differs from it in no table. The store
/// is opened again, twice.
///
/// Expected behavior:
/// - the step lands, and a read within the tasks' seat, or the prefix of their role at that point,
///   then finds nothing;
/// - after the first opening, each read finds the waiting task alone, and the schema is at 6;
/// - after the second, each finds it once, as before.
#[test]
fn a_store_at_the_version_before_finds_each_task_still_waiting_within_its_seat_once_opened() {
    let regions = [
        Region::Seat(Seat {
            space: Space(name("work")),
            role: name("agent"),
            point: name("bo"),
        }),
        Region::Prefix {
            space: Space(name("work")),
            role: name("agent"),
            prefix: name("bo"),
        },
    ];
    runtime().block_on(async {
        let admin = connected().await;
        let schema = named("forward", 0);
        emptied(&admin, &schema).await;
        let made = Schema::new(&url(), &schema).await.unwrap();
        let waiting = set_aside().replace(r#""aside":18"#, r#""aside":null"#);
        let mut sent = step(0, &["sent"]);
        sent.facts = vec![
            fact("waiting", &waiting, Keys::default()),
            fact("aside", set_aside(), Keys::default()),
        ];
        let landed = made.open().await.unwrap().commit(sent).await;
        let unfound = found(&made, &regions).await;
        drop(made);
        let table = quoted(&schema);
        let older = format!("UPDATE {table}.version SET version = 5");
        admin.query_typed(&older, &[]).await.unwrap();

        let opened = Schema::at(&url(), &schema).await.unwrap();
        let first = found(&opened, &regions).await;
        let read = format!("SELECT version FROM {table}.version");
        let version: i64 = admin.query_typed_one(&read, &[]).await.unwrap().get(0);
        let again = found(&Schema::at(&url(), &schema).await.unwrap(), &regions).await;

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(unfound, [[""; 0]; 2]);
        assert_eq!((first, version), (vec![vec!["waiting".to_owned()]; 2], 6));
        assert_eq!(again, [["waiting"]; 2]);
    });
}
