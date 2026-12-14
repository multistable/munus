// SPDX-License-Identifier: Apache-2.0
//! A store a release before this one wrote, moved forward at its opening: each task it holds still
//! waiting is found within its seat, where a door opened over it reads what waits (§8.4); and one
//! at the version before keeps what a step carries once moved, and what it held beside the ledger
//! once `munus migrate` moved it; and a backup and an export such a store gave are taken as
//! holding none of what it did not keep.

use kernel::shape::ledger::{Bookmark, Generation, Id, Signal, Space, Time};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::{Author, Principal};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::{Item, Served};
use munus_store_postgres::{Connect, Migration, Postgres, Schema, version};
use store::kept::export::{self, Kind};
use store::records::{self, Format};
use store::{
    Beside, By, Commit, Era, Followers, Kept, Keys, Ledger, Operator, Turn, TurnBy, TurnOver,
};

use crate::factory::{behind, connected, emptied, named, opened, quoted, runtime, url};
use crate::fixture::{fact, head, home, name, seat, step};
use crate::operating::{BACKUP, Bytes, supply};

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

/// Returns the value `bytes` that came at 5, stating `due`.
fn value(bytes: &[u8], due: Option<Time>) -> Kept {
    Kept {
        at: Time(5),
        value: bytes.to_vec(),
        due,
    }
}

/// Returns the refusal the owner `o` is counted for.
fn counting() -> (Refusal, Author) {
    let refusal = Refusal {
        code: name("not_holder"),
        rule: None,
        values: Values::None,
    };
    (refusal, Author::Owner(Principal(name("o"))))
}

/// Holds what a store holds beside the ledger of the space `a`.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    /// The heartbeat about `h`.
    beat: Option<Kept>,
    /// The cursor's value about `f`.
    cursor: Option<Kept>,
    /// The follower `reader`'s saved cursor.
    saved: Option<Bookmark>,
    /// The last time the plane could admit anything.
    able: Option<Time>,
    /// The count of [`counting`]'s refusal, once more counted.
    counted: u64,
}

/// Returns what the store holds beside the ledger of the space `a`.
async fn beside(store: &Postgres) -> Held {
    let space = home();
    let (h, f) = (Id("h".to_owned()), Id("f".to_owned()));
    let beat = store.signal(&space, Signal::Heartbeat, &h).await.unwrap();
    let cursor = store.signal(&space, Signal::Cursor, &f).await.unwrap();
    let saved = store.cursor(&name("reader"), &space).await.unwrap();
    let able = store.last_able(&space).await.unwrap();
    let (refusal, author) = counting();
    let counted = store.count(&space, &refusal, &author).await.unwrap();
    Held {
        beat,
        cursor,
        saved,
        able,
        counted,
    }
}

/// A store at the sixth version keeps what it holds beside the ledger once `munus migrate` moves it
/// forward.
///
/// Scenario: a store in a schema holds one step, a heartbeat about `h` stating a due time, a
/// cursor's value about `f`, the follower `reader`'s saved cursor, the last time the plane could
/// admit anything and one refusal counted; the tests' own connection sets the schema back to
/// version 6, as a release at that version made it. `munus migrate`'s call then moves it, and the
/// store is opened (§1.3; §9, clause 7).
///
/// Expected behavior:
/// - the migration moves the store from 6 to the version the store reads;
/// - each of those reads back as it was written, and the refusal counts 2 once counted again.
#[test]
fn a_store_at_the_sixth_version_keeps_what_it_holds_beside_the_ledger_once_migrated() {
    runtime().block_on(async {
        let admin = connected().await;
        let schema = named("sixth beside", 0);
        emptied(&admin, &schema).await;
        let made = Schema::new(&url(), &schema).await.unwrap();
        let store = made.open().await.unwrap();
        let space = home();
        store.commit(step(0, &["first"])).await.unwrap();
        let (h, f) = (Id("h".to_owned()), Id("f".to_owned()));
        let beat = value(b"beat", Some(Time(150)));
        store
            .keep(&space, Signal::Heartbeat, &h, beat, head(1))
            .await
            .unwrap();
        let cursor = value(b"pos1", None);
        store
            .keep(&space, Signal::Cursor, &f, cursor, head(1))
            .await
            .unwrap();
        store.save(&name("reader"), &space, head(1)).await.unwrap();
        store.keep_last_able(&space, Time(7)).await.unwrap();
        let (refusal, author) = counting();
        store.count(&space, &refusal, &author).await.unwrap();
        drop((store, made));
        behind(&admin, &schema, 6).await;

        let migrated = Schema::migrate(&Connect::new(url()), &schema).await;
        let store = Schema::at(&url(), &schema)
            .await
            .unwrap()
            .open()
            .await
            .unwrap();
        let held = beside(&store).await;

        assert_eq!(
            migrated,
            Ok(Migration::Moved {
                from: 6,
                to: version()
            })
        );
        assert_eq!(
            held,
            Held {
                beat: Some(value(b"beat", Some(Time(150)))),
                cursor: Some(value(b"pos1", None)),
                saved: Some(head(1)),
                able: Some(Time(7)),
                counted: 2,
            }
        );
    });
}

/// The kinds a store at the sixth version did not keep, each of a table the seventh made.
const UNKEPT: [Kind; 6] = [
    Kind::Served,
    Kind::Worked,
    Kind::Begun,
    Kind::Counted,
    Kind::Turn,
    Kind::Fetched,
];

/// Returns the bytes in `format` of the records `bytes` holds in it, with the records that say
/// their store kept none of [`UNKEPT`] among them at their kind's place, as a store at the sixth
/// version wrote them.
fn sixth(format: &Format, bytes: &[u8]) -> Vec<u8> {
    let mut held: Vec<export::Record> = records::read(format, bytes).unwrap();
    let at = held.iter().position(|record| record.kind > Kind::Lacks);
    let at = at.unwrap_or(held.len());
    held.splice(at..at, export::lacking(&UNKEPT));
    records::written(format, &held).unwrap()
}

/// A backup and an export a store at the sixth version gave are taken as holding none of what it
/// did not keep: a backup taken before `munus migrate` restores after it.
///
/// Scenario: a store holds one step; its backup and its export, each with the records that say its
/// store kept no item served, no work under a hold, no hold begun, nothing counted, no turn and no
/// task a turn fetched, as a store at the sixth version wrote them; the backup restored into the
/// store at era 1, and the export imported into an empty store at era 1.
///
/// Expected behavior:
/// - each is taken, the space's head at revision 1.
#[test]
fn a_backup_and_an_export_of_the_sixth_version_are_taken_as_holding_none_of_what_it_did_not_keep() {
    runtime().block_on(async {
        let (_place, store) = opened("sixth taken").await;
        let (_empty, empty) = opened("sixth into").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let (mut backup, mut export) = (Bytes::default(), Bytes::default());
        store.backup(&mut backup).await.unwrap();
        store.export(&mut export).await.unwrap();
        let opening = b"munus export\n";
        let number = records::numbered(opening, &export.0).unwrap();
        let backup = sixth(&BACKUP, &backup.0);
        let export = sixth(&Format { opening, number }, &export.0);

        let restored = store.restore(&mut supply(&backup), Era(1)).await;
        let imported = empty.import(&mut supply(&export), Era(1)).await;

        let heads = Ok(vec![(home(), head(1))]);
        assert_eq!((restored, imported), (heads.clone(), heads));
    });
}
