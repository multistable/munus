// SPDX-License-Identifier: Apache-2.0
//! What the operator's calls do that the suite does not ask: a backup's bytes, the bytes a
//! restore and an import each take, the entries' trigger after a restore, what waits beside a
//! restore and in which order its locks are taken, a backup beside a commit, a restore by a role
//! that does not own the store's tables, and the store's time across a restore and an import.

use std::sync::Arc;

use kernel::shape::ledger::{Id, Measure, Signal, Space, Time};
use store::kept::export::{self, Kind};
use store::records::{self, Field, Format};
use store::{Appended, Beside, By, Cause, Code, Era, Error, Kept, Ledger, Operator, Sink, Supply};
use tokio_postgres::Client;
use tokio_postgres::types::Type;

use crate::factory::{connected, named, opened, quoted, runtime, url, waiting};
use crate::fixture::{head, home, name, step};

/// The format of a backup of the store on Postgres, as its bytes state it.
pub const BACKUP: Format = Format {
    opening: b"munus postgres backup\n",
    number: 1,
};

/// Bytes kept in memory: a sink that keeps every chunk, and a supply that gives them back whole.
#[derive(Clone, Debug, Default)]
pub struct Bytes(pub Vec<u8>, pub bool);

impl Sink for Bytes {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        self.0.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

impl Supply for Bytes {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        let given = (!self.1).then(|| self.0.clone());
        self.1 = true;
        std::future::ready(Ok(given))
    }
}

/// Returns the bytes given, as a supply.
pub fn supply(bytes: &[u8]) -> Bytes {
    Bytes(bytes.to_vec(), false)
}

/// Returns a step on the head at revision `after` of one entry, `id`, that appends 1 to the
/// measure `sends`.
fn sending(after: u64, id: &str) -> store::Step {
    let mut made = step(after, &[id]);
    made.measures = vec![Appended {
        measure: Measure {
            name: name("sends"),
        },
        group: Vec::new(),
        amount: 1,
    }];
    made
}

/// Returns what the server answers for a removal and a change of every entry of a schema, each
/// as the message the server gives, or none where it took them.
async fn changed(client: &Client, schema: &str) -> [Option<String>; 2] {
    let mut answered = [None, None];
    for (slot, statement) in answered.iter_mut().zip([
        format!("DELETE FROM {schema}.entry"),
        format!("UPDATE {schema}.entry SET time = 0"),
    ]) {
        *slot = client
            .query_typed(&statement, &[])
            .await
            .err()
            .and_then(|failure| failure.as_db_error().map(|db| db.message().to_owned()));
    }
    answered
}

/// The trigger's two refusals: of a removal, then of a change.
fn refused() -> [Option<String>; 2] {
    [
        Some("an entry is never removed".to_owned()),
        Some("an entry never changes".to_owned()),
    ]
}

/// A backup is the export's records under the store's own opening, at format 1.
///
/// Scenario: a store on a real Postgres whose space holds three entries and a signal's last value;
/// a backup of it and an export of it, each into bytes kept in memory.
///
/// Expected behavior:
/// - the backup's bytes open with `munus postgres backup` and a line feed, then the number 1 in
///   eight bytes, big-endian;
/// - read under that opening, they hold the records the export holds, each the same;
/// - the backup and the export each give the space's head at revision 3.
#[test]
fn a_backup_is_the_export_s_records_under_the_store_s_own_opening_at_format_1() {
    runtime().block_on(async {
        let (_place, store) = opened("bytes").await;
        store
            .commit(step(0, &["one", "two", "three"]))
            .await
            .unwrap();
        let kept = Kept {
            at: Time(5),
            value: b"beat".to_vec(),
            due: None,
        };
        let t = Id("t".to_owned());
        store
            .keep(&home(), Signal::Heartbeat, &t, kept, head(3))
            .await
            .unwrap();
        let (mut backup, mut exported) = (Bytes::default(), Bytes::default());

        let backed = store.backup(&mut backup).await;
        let given = store.export(&mut exported).await;

        let mut opening = b"munus postgres backup\n".to_vec();
        opening.extend_from_slice(&1_u64.to_be_bytes());
        assert!(backup.0.starts_with(&opening), "{:?}", backup.0.get(..32));
        let held: Result<Vec<export::Record>, Error> = records::read(&BACKUP, &backup.0);
        let records = export::read(&exported.0);
        assert!(
            records.as_ref().is_ok_and(|all| all.len() > 4),
            "{records:?}"
        );
        assert_eq!(held, records);
        assert_eq!(backed, Ok(vec![(home(), head(3))]));
        assert_eq!(given, Ok(vec![(home(), head(3))]));
    });
}

/// A restore takes only a backup of this store, and an import only an export.
///
/// Scenario: a store on a real Postgres whose space holds one entry, its backup and its export,
/// and a new store; the store is restored from the export's bytes and from the opening of a
/// database file of SQLite, as the embedded store's backup opens, and the new store imports the
/// backup's bytes, each at era 1.
///
/// Expected behavior:
/// - each is refused as `unreadable`;
/// - the store reads at era 0 at its head, and the new store at era 0 with no entry.
#[test]
fn a_restore_takes_only_this_store_s_backup_and_an_import_only_an_export() {
    runtime().block_on(async {
        let (_place, store) = opened("taken").await;
        let (_other, empty) = opened("untaken").await;
        store.commit(step(0, &["one"])).await.unwrap();
        let (mut backup, mut exported) = (Bytes::default(), Bytes::default());
        store.backup(&mut backup).await.unwrap();
        store.export(&mut exported).await.unwrap();

        let refused = [
            store.restore(&mut supply(&exported.0), Era(1)).await,
            store
                .restore(&mut supply(b"SQLite format 3\0"), Era(1))
                .await,
            empty.import(&mut supply(&backup.0), Era(1)).await,
        ];
        let first = Id("one".to_owned());
        let reads = [
            store
                .read(&home(), By::Entries(vec![first.clone()]))
                .await
                .unwrap(),
            empty.read(&home(), By::Entries(vec![first])).await.unwrap(),
        ];

        assert_eq!(
            refused,
            [
                Err(Error::Unreadable),
                Err(Error::Unreadable),
                Err(Error::Unreadable)
            ]
        );
        let at: Vec<(Era, _, usize)> = reads
            .iter()
            .map(|read| (read.era, read.head, read.rows.len()))
            .collect();
        assert_eq!(at, [(Era(0), head(1), 1), (Era(0), head(0), 0)]);
    });
}

/// The entries' trigger stands after a restore, whether the restore lands or fails.
///
/// Scenario: a store on a real Postgres whose space holds one entry, and its backup; a restore at
/// era 1 from that backup with its space's head written twice, which the store's table of heads
/// cannot take; then a restore at era 1 from the backup as it was. After each, a connection of the
/// tests removes and changes every entry, as no call of the port does.
///
/// Expected behavior:
/// - the restore whose records the store cannot take is refused as `unreadable`, and the store
///   then reads at era 0 at its head, its entry there;
/// - the restore from the backup lands, giving the space's head, and the store reads at era 1;
/// - after each, the trigger refuses the removal and the change of an entry: it was turned off
///   inside the restore's transaction alone.
#[test]
fn the_entries_trigger_stands_after_a_restore_whether_it_lands_or_fails() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("trigger").await;
        let schema = quoted(&named("trigger", 0));
        store.commit(step(0, &["one"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        let mut twice = records::read::<Kind>(&BACKUP, &backup.0).unwrap();
        let at = twice.iter().position(|record| record.kind == Kind::Head);
        let head_record = at.and_then(|at| twice.get(at).cloned()).unwrap();
        twice.insert(at.unwrap(), head_record);
        let doubled = records::written(&BACKUP, &twice).unwrap();
        let first = || By::Entries(vec![Id("one".to_owned())]);

        let failed = store.restore(&mut supply(&doubled), Era(1)).await;
        let after_failed = store.read(&home(), first()).await.unwrap();
        let refused_after_failed = changed(&admin, &schema).await;
        let landed = store.restore(&mut supply(&backup.0), Era(1)).await;
        let after_landed = store.read(&home(), first()).await.unwrap();
        let refused_after_landed = changed(&admin, &schema).await;

        assert_eq!(failed, Err(Error::Unreadable));
        assert_eq!(
            (after_failed.era, after_failed.head, after_failed.rows.len()),
            (Era(0), head(1), 1)
        );
        assert_eq!(landed, Ok(vec![(home(), head(1))]));
        assert_eq!((after_landed.era, after_landed.head), (Era(1), head(1)));
        assert_eq!(refused_after_failed, refused());
        assert_eq!(refused_after_landed, refused());
    });
}

/// A first commit and a keep beside a restore wait for it, and then find the era it began.
///
/// Scenario: a store on a real Postgres whose space `a` holds one entry, and its backup; a
/// connection of the tests holds the table of followers' cursors, the last a restore locks, so
/// that a restore at era 1 from the backup holds the table of heads and every table before that
/// one and waits; meanwhile one handle commits a first step of era 0 in the space `b`, from the
/// empty head, and another keeps a heartbeat about `t`; then the tests' connection lets go.
///
/// Expected behavior:
/// - the restore, the commit and the keep each come to wait on a lock;
/// - the restore lands, giving the space `a`'s head;
/// - the commit, which waited on the table of heads, is refused as `stale_era`: it read the era the
///   restore began, and the space `b` holds no entry;
/// - the keep, which waited on the table of signals, lands after the restore, and its value is the
///   one kept, though the backup held none.
#[test]
fn a_first_commit_and_a_keep_beside_a_restore_wait_for_it_and_then_find_the_era_it_began() {
    runtime().block_on(async {
        let admin = connected().await;
        let (place, store) = opened("beside").await;
        let schema = quoted(&named("beside", 0));
        store.commit(step(0, &["one"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        admin
            .query_typed(
                &format!("LOCK TABLE {schema}.cursor IN ROW SHARE MODE"),
                &[],
            )
            .await
            .unwrap();
        let b = Space(name("b"));
        let mut first = step(0, &["first"]);
        first.space = b.clone();
        let t = Id("t".to_owned());
        let kept = Kept {
            at: Time(5),
            value: b"beat".to_vec(),
            due: None,
        };
        let (writer, keeper) = (place.open().await.unwrap(), place.open().await.unwrap());

        let restoring = tokio::spawn(async move {
            let restored = store.restore(&mut supply(&backup.0), Era(1)).await;
            (restored, store)
        });
        let restore_waited = waiting(&named("beside", 0), 1).await;
        let committing = tokio::spawn(async move { writer.commit(first).await });
        let (about, value) = (t.clone(), kept.clone());
        let keeping = tokio::spawn(async move {
            keeper
                .keep(&home(), Signal::Heartbeat, &about, value, head(1))
                .await
        });
        let all_waited = waiting(&named("beside", 0), 3).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let (restored, store) = restoring.await.unwrap();
        let committed = committing.await.unwrap();
        let keeps = keeping.await.unwrap();
        let in_b = store
            .read(&b, By::Entries(vec![Id("first".to_owned())]))
            .await
            .unwrap();
        let signal = store.signal(&home(), Signal::Heartbeat, &t).await;

        assert!(restore_waited && all_waited);
        assert_eq!(restored, Ok(vec![(home(), head(1))]));
        assert_eq!(committed, Err(Error::StaleEra));
        assert_eq!(
            (in_b.era, in_b.head, in_b.rows),
            (Era(1), head(0), Vec::new())
        );
        assert_eq!(keeps, Ok(()));
        assert_eq!(signal, Ok(Some(kept)));
    });
}

/// A restore takes the table of signals before that of facts, so a keep under way ends before it.
///
/// Scenario: a store on a real Postgres whose space holds one entry, and its backup; a
/// connection of the tests holds the table of signals as a keep under way does, so that a restore
/// at era 1 from the backup waits on it; then, still in its transaction, it takes the table of
/// facts as the same keep's move of a due time does, and commits.
///
/// Expected behavior:
/// - the restore comes to wait on the table of signals;
/// - the tests' connection takes the table of facts at once, since the restore holds nothing it
///   needs: no deadlock is found;
/// - the restore then lands, giving the space's head.
#[test]
fn a_restore_takes_the_table_of_signals_before_that_of_facts_so_a_keep_under_way_ends_first() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("order").await;
        let schema = quoted(&named("order", 0));
        store.commit(step(0, &["one"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        admin
            .batch_execute("BEGIN; SET LOCAL lock_timeout = '10s'")
            .await
            .unwrap();
        admin
            .query_typed(
                &format!("LOCK TABLE {schema}.signal IN ROW EXCLUSIVE MODE"),
                &[],
            )
            .await
            .unwrap();

        let restoring =
            tokio::spawn(async move { store.restore(&mut supply(&backup.0), Era(1)).await });
        let waited = waiting(&named("order", 0), 1).await;
        let facts = admin
            .query_typed(
                &format!("LOCK TABLE {schema}.fact IN ROW EXCLUSIVE MODE"),
                &[],
            )
            .await
            .map(drop)
            .map_err(|failure| failure.code().map(|code| code.code().to_owned()));
        admin.batch_execute("COMMIT").await.unwrap();
        let restored = restoring.await.unwrap();

        assert!(waited);
        assert_eq!(facts, Ok(()));
        assert_eq!(restored, Ok(vec![(home(), head(1))]));
    });
}

/// A backup beside a commit is of the one snapshot it began in.
///
/// Scenario: a store on a real Postgres whose space holds one step that appends to a measure; a
/// connection of the tests holds the table of facts whole, so that a backup on one handle reads
/// the store's time, the heads and the entries and then waits on it; meanwhile another handle
/// commits a second step that appends to the measure and moves no fact, which needs nothing the
/// tests hold; then the tests' connection lets go.
///
/// Expected behavior:
/// - the backup comes to wait, and the second step lands meanwhile, at revision 2;
/// - the backup gives the head at revision 1, and its records hold the entry and the amount of
///   revision 1 alone: what it read after the second step landed is of the snapshot it began in.
#[test]
fn a_backup_beside_a_commit_is_of_the_one_snapshot_it_began_in() {
    runtime().block_on(async {
        let admin = connected().await;
        let (place, store) = opened("snapshot").await;
        let schema = quoted(&named("snapshot", 0));
        store.commit(sending(0, "one")).await.unwrap();
        let writer = place.open().await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        admin
            .query_typed(
                &format!("LOCK TABLE {schema}.fact IN ACCESS EXCLUSIVE MODE"),
                &[],
            )
            .await
            .unwrap();
        let store = Arc::new(store);
        let backing = Arc::clone(&store);

        let taking = tokio::spawn(async move {
            let mut backup = Bytes::default();
            let heads = backing.backup(&mut backup).await;
            (heads, backup)
        });
        let waited = waiting(&named("snapshot", 0), 1).await;
        let second = writer.commit(sending(1, "two")).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let (heads, backup) = taking.await.unwrap();

        let held = records::read::<Kind>(&BACKUP, &backup.0).unwrap();
        let revisions = |kind: Kind, at: usize| -> Vec<Field> {
            held.iter()
                .filter(|record| record.kind == kind)
                .filter_map(|record| record.fields.get(at).cloned())
                .collect()
        };
        assert!(waited);
        assert_eq!(second, Ok(store::Commit::Landed(head(2))));
        assert_eq!(heads, Ok(vec![(home(), head(1))]));
        assert_eq!(revisions(Kind::Entry, 2), [Field::Number(1)]);
        assert_eq!(revisions(Kind::Appended, 1), [Field::Number(1)]);
    });
}

/// Returns the tests' address with another role as its user, in the driver's form of keys and
/// values.
fn as_role(role: &str) -> String {
    let config: tokio_postgres::Config = url().parse().unwrap();
    let host = match config.get_hosts().first() {
        Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
        _ => "127.0.0.1".to_owned(),
    };
    let port = config.get_ports().first().copied().unwrap_or(5432);
    let database = config.get_dbname().unwrap_or("postgres");
    format!("host={host} port={port} dbname={database} user={role}")
}

/// A restore by a role that does not own the store's tables is unusable and puts nothing back:
/// no call made again by that role restores.
///
/// Scenario: a store on a real Postgres whose space holds one entry, and its backup; a role the
/// tests make, given every right on the store's tables but their ownership, opens the store and
/// restores it from the backup at era 1, which turns the entries' trigger off, an owner's alone;
/// the role is then removed.
///
/// Expected behavior:
/// - the restore answers `unusable`, unopenable, named `SQLSTATE 42501`, the server's refusal of
///   a privilege;
/// - the store reads at era 0 at its head, its entry there, and its trigger refuses a removal and
///   a change of an entry.
#[test]
fn a_restore_by_a_role_that_does_not_own_the_store_s_tables_is_unusable() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("owner").await;
        let schema = quoted(&named("owner", 0));
        store.commit(step(0, &["one"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        let role = format!("munus_reader_{}", std::process::id());
        let quoted_role = quoted(&role);
        for statement in [
            format!("DROP ROLE IF EXISTS {quoted_role}"),
            format!("CREATE ROLE {quoted_role} LOGIN"),
            format!("GRANT USAGE ON SCHEMA {schema} TO {quoted_role}"),
            format!(
                "GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON ALL TABLES IN SCHEMA {schema} \
                 TO {quoted_role}"
            ),
        ] {
            admin.query_typed(&statement, &[]).await.unwrap();
        }
        let name = named("owner", 0);
        let other = munus_store_postgres::Schema::at(&as_role(&role), &name).await;

        let restored = match &other {
            Ok(other) => match other.open().await {
                Ok(handle) => handle.restore(&mut supply(&backup.0), Era(1)).await,
                Err(error) => Err(error),
            },
            Err(unopened) => Err(Error::from(unopened.clone())),
        };
        drop(other);
        for statement in [
            format!("DROP OWNED BY {quoted_role}"),
            format!("DROP ROLE {quoted_role}"),
        ] {
            admin.query_typed(&statement, &[]).await.unwrap();
        }
        let read = store
            .read(&home(), By::Entries(vec![Id("one".to_owned())]))
            .await;
        let refused_after = changed(&admin, &schema).await;

        let denied = Cause::Unopenable(Code::Sqlstate(*b"42501"));
        assert_eq!(restored, Err(Error::Unusable(denied)));
        let read = read.unwrap();
        assert_eq!((read.era, read.head, read.rows.len()), (Era(0), head(1), 1));
        assert_eq!(refused_after, refused());
    });
}

/// Sets the time a store's schema keeps as the latest it gave, as a clock that ran back leaves it
/// ahead of the database's.
async fn kept_at(client: &Client, word: &str, latest: i64) {
    let statement = format!("UPDATE {}.clock SET latest = $1", quoted(&named(word, 0)));
    client
        .query_typed(&statement, &[(&latest, Type::INT8)])
        .await
        .unwrap();
}

/// The store's time never goes back across a restore or an import: the later of the store's and
/// the one the bytes bring stands.
///
/// Scenario: stores on a real Postgres whose kept time a connection of the tests sets ahead of the
/// database's clock, as a clock that ran back leaves it. One store, its time a day ahead, gives a
/// backup and an export; its time is then set a week ahead and it is restored from its backup. A
/// new store is restored from the backup; a new store imports the export; and a new store, its time
/// a week ahead, imports the export (§1.1). What varies is which of the two times is the later.
///
/// Expected behavior:
/// - the store restored while a week ahead gives the week, its own;
/// - the new store restored from the backup, and the new store that imports, give the day the
///   bytes bring;
/// - the new store that imports while a week ahead gives the week, its own.
#[test]
fn the_store_s_time_never_goes_back_across_a_restore_or_an_import() {
    runtime().block_on(async {
        let admin = connected().await;
        let clock = admin
            .query_typed_one(
                "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",
                &[],
            )
            .await
            .unwrap()
            .get::<_, i64>(0);
        let (day, week) = (clock + 86_400, clock + 604_800);
        let (_one, store) = opened("clock_back").await;
        let (_two, restored) = opened("clock_restored").await;
        let (_three, imported) = opened("clock_imported").await;
        let (_four, ahead) = opened("clock_ahead").await;
        store.commit(step(0, &["one"])).await.unwrap();
        kept_at(&admin, "clock_back", day).await;
        let (mut backup, mut exported) = (Bytes::default(), Bytes::default());
        store.backup(&mut backup).await.unwrap();
        store.export(&mut exported).await.unwrap();
        kept_at(&admin, "clock_back", week).await;
        kept_at(&admin, "clock_ahead", week).await;

        store.restore(&mut supply(&backup.0), Era(1)).await.unwrap();
        restored
            .restore(&mut supply(&backup.0), Era(1))
            .await
            .unwrap();
        imported
            .import(&mut supply(&exported.0), Era(1))
            .await
            .unwrap();
        ahead
            .import(&mut supply(&exported.0), Era(1))
            .await
            .unwrap();
        let mut times = Vec::new();
        for each in [&store, &restored, &imported, &ahead] {
            times.push(each.time().await.unwrap().0);
        }

        let at = |seconds: i64| u64::try_from(seconds).unwrap();
        assert_eq!(times, [at(week), at(day), at(day), at(week)]);
    });
}
