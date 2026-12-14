// SPDX-License-Identifier: Apache-2.0
//! A store a release before this one wrote, moved forward at its opening: each task it holds still
//! waiting is found within its seat, where a door opened over it reads what waits (§8.4); and one
//! at the version before keeps what a step carries once moved.

use kernel::shape::ledger::{Generation, Id, Space, Time};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::{Item, Served};
use munus_store_postgres::Schema;
use store::{By, Commit, Keys, Ledger, Turn, TurnBy, TurnOver};

use crate::factory::{behind, connected, emptied, named, quoted, runtime, url};
use crate::fixture::{fact, head, home, name, seat, step};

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

/// A store at the fifth version is moved forward when it is opened: each task still waiting, and
/// not set aside, is found within its seat, once, and the version records it.
///
/// Scenario: a store in a schema holds, from one step, two tasks as spelling 1 wrote them from the
/// pinned bytes, keyed as a release before this one keyed them, with nothing within a region: one
/// waiting, its set-aside time made none, and one set aside at 18; the tests' own connection sets
/// the schema back to version 5, as a release at that version made it. The store is opened again,
/// twice.
///
/// Expected behavior:
/// - the step lands, and a read within the tasks' seat, or the prefix of their role at that point,
///   then finds nothing;
/// - after the first opening, each read finds the waiting task alone, and the schema is at 7;
/// - after the second, each finds it once, as before.
#[test]
fn a_store_at_the_fifth_version_finds_each_task_still_waiting_within_its_seat_once_opened() {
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
        behind(&admin, &schema, 5).await;
        let table = quoted(&schema);

        let opened = Schema::at(&url(), &schema).await.unwrap();
        let first = found(&opened, &regions).await;
        let read = format!("SELECT version FROM {table}.version");
        let version: i64 = admin.query_typed_one(&read, &[]).await.unwrap().get(0);
        let again = found(&Schema::at(&url(), &schema).await.unwrap(), &regions).await;

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(unfound, [[""; 0]; 2]);
        assert_eq!((first, version), (vec![vec!["waiting".to_owned()]; 2], 7));
        assert_eq!(again, [["waiting"]; 2]);
    });
}

/// A store at the sixth version is moved forward when it is opened, keeping the ledger it holds,
/// and then keeps what a step carries.
///
/// Scenario: a store in a schema holds one step; the tests' own connection sets the schema back
/// to version 6, as a release at that version made it, without the tables of what a step carries.
/// The store is opened again, and a step serves an item to a seat, works under a hold and writes
/// a turn read as none.
///
/// Expected behavior:
/// - the first step lands at revision 1, and the schema is at 7 once the store is opened again;
/// - the second lands at revision 2;
/// - the seat's head reads the item, the hold its work, and the turn its bytes.
#[test]
fn a_store_at_the_sixth_version_keeps_its_ledger_and_then_what_a_step_carries_once_opened() {
    runtime().block_on(async {
        let admin = connected().await;
        let schema = named("sixth", 0);
        emptied(&admin, &schema).await;
        let made = Schema::new(&url(), &schema).await.unwrap();
        let first = made.open().await.unwrap().commit(step(0, &["first"])).await;
        drop(made);
        behind(&admin, &schema, 6).await;
        let (to, hold) = (seat("agent", "s1"), Id("h".to_owned()));
        let turn = Turn {
            registration: Id("r".to_owned()),
            incarnation: Generation(1),
            name: name("t"),
            open: true,
            fetched: Vec::new(),
            written: b"turn".to_vec(),
        };
        let mut carrying = step(1, &["carrying"]);
        carrying.heads = vec![Served {
            seat: to.clone(),
            word: Item::Task,
            fact: Id("task".to_owned()),
        }];
        carrying.worked = Some(Worked {
            hold: hold.clone(),
            at: Time(5),
            due: None,
        });
        carrying.turns = vec![TurnOver {
            turn: turn.clone(),
            read: None,
        }];

        let opened = Schema::at(&url(), &schema).await.unwrap();
        let read = format!("SELECT version FROM {}.version", quoted(&schema));
        let version: i64 = admin.query_typed_one(&read, &[]).await.unwrap().get(0);
        let store = opened.open().await.unwrap();
        let second = store.commit(carrying).await;
        let served = store.served(&home(), &to).await.unwrap().served;
        let worked = store.worked(&home(), &hold).await.unwrap().at;
        let by_key = TurnBy::Key(
            turn.registration.clone(),
            turn.incarnation,
            turn.name.clone(),
        );
        let turns = store.turns(&home(), by_key).await.unwrap().turns;

        assert_eq!((first, version), (Ok(Commit::Landed(head(1))), 7));
        assert_eq!(second, Ok(Commit::Landed(head(2))));
        assert_eq!(
            served.iter().map(|item| item.word).collect::<Vec<_>>(),
            [Item::Task]
        );
        assert_eq!((worked, turns), (Some(Time(5)), vec![turn]));
    });
}
