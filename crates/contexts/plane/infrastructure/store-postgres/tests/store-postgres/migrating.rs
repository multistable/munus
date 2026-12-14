// SPDX-License-Identifier: Apache-2.0
//! A server's opening and `munus migrate`'s: a store served only at the store's version, moving
//! nothing; a migration that makes an empty schema's store, moves one at an older version it moves
//! forward, does nothing to a current one, and refuses a newer one; two migrations at once, of
//! which one makes the store; one that waits on another's lock past its bound, refused, and one
//! that holds it, waiting on a table past that bound; the rights each needs; a password read from its file at each new
//! connection, and named by no refusal; and a pooled handle's connections.

use std::num::NonZeroUsize;
use std::time::Duration;

use munus_store_postgres::{Connect, Migration, Password, Schema, Unopened};
use tokio::time::Instant;
use tokio_postgres::types::Type;

use crate::factory::{behind, connected, emptied, named, quoted, runtime, url};

/// The version the store reads: the number of its migrations.
const READS: i64 = 7;

/// How long a migration of a test waits for another's lock.
const BOUND: Duration = Duration::from_millis(500);

/// How long a test waits for a migration before it finds it hung: past the bound, and within what
/// a test may take.
const LIMIT: Duration = Duration::from_secs(3);

/// Returns what an opening answered, without the place it opened.
fn answered(opened: Result<Schema, Unopened>) -> Result<(), Unopened> {
    opened.map(drop)
}

/// Returns the tests' address with the user `user` in place of its own, and `query` after it.
fn as_user(user: &str, query: &str) -> String {
    let url = url();
    let (scheme, rest) = url.split_once("://").unwrap();
    let rest = rest.split_once('@').map_or(rest, |(_, host)| host);
    format!("{scheme}://{user}@{rest}{query}")
}

/// Sets the store's version in `schema` to `version`, through the tests' own connection.
async fn versioned(schema: &str, version: i64) {
    let set = format!("UPDATE {}.version SET version = $1", quoted(schema));
    connected()
        .await
        .query_typed(&set, &[(&version, Type::INT8)])
        .await
        .unwrap();
}

/// A migration makes an empty schema's store, then does nothing; a store at the fifth or the sixth
/// version is moved forward; a server opens each only once it is at the store's version.
///
/// Scenario: an empty schema is served, planned, migrated twice, planned and served; then it is
/// set back to version 5, as a release at that version made it, and it is served, planned,
/// migrated and served again; then set back to version 6 so too, and planned and migrated.
///
/// Expected behavior:
/// - the empty schema is refused to the server as `Unmade`; the plan and the first migration say
///   `Made` at 7; the second migration and the plan after say `Current` at 7; the server opens it;
/// - at 5 the server refuses it as `Version`, holding 5 and reading 7; the plan and the migration
///   say `Moved` from 5 to 7; the server opens it;
/// - at 6 the plan and the migration say `Moved` from 6 to 7.
#[test]
fn a_migration_makes_or_moves_the_store_once_and_a_server_opens_it_only_then() {
    runtime().block_on(async {
        let schema = named("migrated", 0);
        emptied(&connected().await, &schema).await;
        let to = Connect::new(url());

        let unmade = answered(Schema::served(&to, &schema).await);
        let made = [
            Schema::planned(&to, &schema).await,
            Schema::migrate(&to, &schema).await,
            Schema::migrate(&to, &schema).await,
            Schema::planned(&to, &schema).await,
        ];
        let opened = answered(Schema::served(&to, &schema).await);
        behind(&connected().await, &schema, 5).await;
        let older = answered(Schema::served(&to, &schema).await);
        let moved = [
            Schema::planned(&to, &schema).await,
            Schema::migrate(&to, &schema).await,
        ];
        let reopened = answered(Schema::served(&to, &schema).await);
        behind(&connected().await, &schema, 6).await;
        let sixth = [
            Schema::planned(&to, &schema).await,
            Schema::migrate(&to, &schema).await,
        ];

        assert_eq!(
            unmade,
            Err(Unopened::Unmade {
                schema: schema.clone()
            })
        );
        assert_eq!(
            made,
            [
                Ok(Migration::Made { to: READS }),
                Ok(Migration::Made { to: READS }),
                Ok(Migration::Current { at: READS }),
                Ok(Migration::Current { at: READS }),
            ]
        );
        assert_eq!(opened, Ok(()));
        assert_eq!(
            older,
            Err(Unopened::Version {
                holds: 5,
                reads: READS
            })
        );
        let forward = Migration::Moved { from: 5, to: READS };
        assert_eq!(moved, [Ok(forward), Ok(forward)]);
        assert_eq!(reopened, Ok(()));
        let forward = Migration::Moved { from: 6, to: READS };
        assert_eq!(sixth, [Ok(forward), Ok(forward)]);
    });
}

/// A migration never moves a store back, nor makes a schema, nor takes one that holds another's.
///
/// Scenario: a store is made and its version set to 8, newer than the store reads; it is served,
/// planned and migrated. A schema the database does not hold, and one that holds a table of
/// another's, are each migrated.
///
/// Expected behavior:
/// - the newer store is refused by each as `Version`, holding 8 and reading 7, and stays at 8;
/// - the missing schema is refused as `Missing`, and not made;
/// - the other's schema is refused as `Holds`, naming its table.
#[test]
fn a_migration_never_moves_a_store_back_nor_makes_a_schema_nor_takes_another_s() {
    runtime().block_on(async {
        let admin = connected().await;
        let (newer, missing, other) = (named("newer", 0), named("nowhere", 0), named("another", 0));
        emptied(&admin, &newer).await;
        Schema::new(&url(), &newer).await.unwrap();
        versioned(&newer, 8).await;
        let dropped = format!("DROP SCHEMA IF EXISTS {} CASCADE", quoted(&missing));
        admin.query_typed(&dropped, &[]).await.unwrap();
        emptied(&admin, &other).await;
        let table = format!("CREATE TABLE {}.t (one int)", quoted(&other));
        admin.query_typed(&table, &[]).await.unwrap();
        let to = Connect::new(url());

        let refused = [
            answered(Schema::served(&to, &newer).await).map(|()| None),
            Schema::planned(&to, &newer).await.map(Some),
            Schema::migrate(&to, &newer).await.map(Some),
            Schema::migrate(&to, &missing).await.map(Some),
            Schema::migrate(&to, &other).await.map(Some),
        ];
        let still: i64 = admin
            .query_typed_one(
                &format!("SELECT version FROM {}.version", quoted(&newer)),
                &[],
            )
            .await
            .unwrap()
            .get(0);

        let ahead = Unopened::Version {
            holds: 8,
            reads: READS,
        };
        assert_eq!(
            refused,
            [
                Err(ahead.clone()),
                Err(ahead.clone()),
                Err(ahead),
                Err(Unopened::Missing { schema: missing }),
                Err(Unopened::Holds {
                    schema: other,
                    found: "the relation `t`".to_owned()
                }),
            ]
        );
        assert_eq!(still, 8);
    });
}

/// Two migrations at once make the store once: the second waits on the first's lock, then finds
/// it made.
///
/// Scenario: an empty schema; two migrations of it started together on the runtime, each on a
/// connection of its own.
///
/// Expected behavior:
/// - one says `Made` at 7 and the other `Current` at 7;
/// - the schema holds the store at 7, which a server opens.
#[test]
fn two_migrations_at_once_make_the_store_once() {
    runtime().block_on(async {
        let schema = named("raced", 0);
        emptied(&connected().await, &schema).await;
        let to = Connect::new(url());

        let racing = || {
            let (to, schema) = (to.clone(), schema.clone());
            tokio::spawn(async move { Schema::migrate(&to, &schema).await })
        };
        let (first, second) = (racing(), racing());
        let (first, second) = (first.await.unwrap(), second.await.unwrap());
        let mut said = [first.unwrap(), second.unwrap()];
        said.sort_by_key(|migration| migration.held());

        assert_eq!(
            said,
            [
                Migration::Made { to: READS },
                Migration::Current { at: READS }
            ]
        );
        assert_eq!(answered(Schema::served(&to, &schema).await), Ok(()));
    });
}

/// A migration waits for another's lock at most its bound on an answer, and is then refused as
/// locked; once the lock is let go, it makes the store.
///
/// Scenario: an empty schema; the tests' own connection takes the lock a migration of it takes,
/// as a migration still running holds it, or a killed one whose statement is still in flight. A
/// migration whose bound on an answer is half a second runs; the tests' connection lets the lock
/// go; the migration runs again.
///
/// Expected behavior:
/// - the first answers within the test's limit, three seconds, and not before its bound, refused
///   as `Locked`, naming the schema and the half second it waited;
/// - the second makes the store at 7.
#[test]
fn a_migration_waits_on_another_s_lock_at_most_its_bound_then_is_refused_as_locked() {
    runtime().block_on(async {
        let schema = named("locked", 0);
        let admin = connected().await;
        emptied(&admin, &schema).await;
        let key = format!("munus migrate {schema}");
        let held = [(
            &key as &(dyn tokio_postgres::types::ToSql + Sync),
            Type::TEXT,
        )];
        let lock = "SELECT pg_advisory_lock(hashtextextended($1, 0))";
        admin.query_typed(lock, &held).await.unwrap();
        let to = Connect::new(url()).answered(BOUND);

        let started = Instant::now();
        let waited = tokio::time::timeout(LIMIT, Schema::migrate(&to, &schema)).await;
        let took = started.elapsed();
        let unlock = "SELECT pg_advisory_unlock(hashtextextended($1, 0))";
        admin.query_typed(unlock, &held).await.unwrap();
        let after = Schema::migrate(&to, &schema).await;

        let locked = Unopened::Locked {
            schema: schema.clone(),
            waited: BOUND,
        };
        assert_eq!(waited.ok().map(Result::err), Some(Some(locked)));
        assert!(took >= BOUND);
        assert_eq!(after, Ok(Migration::Made { to: READS }));
    });
}

/// A migration's bound on its wait for the lock ends with the lock's transaction: holding the
/// lock, it waits on a table as long as another holds it, and moves the store.
///
/// Scenario: a store set back to version 6; the tests' own connection holds its table `version`
/// in a transaction for twice a bound on an answer of half a second, then ends it; a migration
/// with that bound runs meanwhile.
///
/// Expected behavior:
/// - the migration moves the store from 6 to 7, within the test's limit, three seconds, and not
///   before the table is let go.
#[test]
fn a_migration_holding_its_lock_waits_on_a_table_past_its_bound_and_moves_the_store() {
    runtime().block_on(async {
        let schema = named("waits", 0);
        let (admin, holder) = (connected().await, connected().await);
        emptied(&admin, &schema).await;
        drop(Schema::new(&url(), &schema).await.unwrap());
        behind(&admin, &schema, 6).await;
        let table = format!("{}.version", quoted(&schema));
        let holding = format!("BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE");
        holder.batch_execute(&holding).await.unwrap();
        let to = Connect::new(url()).answered(BOUND);

        let started = Instant::now();
        let let_go = tokio::spawn(async move {
            tokio::time::sleep(BOUND * 2).await;
            holder.batch_execute("COMMIT").await.unwrap();
        });
        let moved = tokio::time::timeout(LIMIT, Schema::migrate(&to, &schema)).await;
        let took = started.elapsed();
        let_go.await.unwrap();

        let from_6 = Migration::Moved { from: 6, to: READS };
        assert_eq!(moved.ok(), Some(Ok(from_6)));
        assert!(took >= BOUND * 2, "{took:?}");
    });
}

/// A server and a migration each need the rights they use, and say the first one the user lacks.
///
/// Scenario: a store is made in one schema, and another is left empty; a role of the test's own,
/// which may log in, is granted nothing, then `USAGE` on both, then each table's rights on the
/// store's. It is served and migrated as that role at each grant; then the store is set back to
/// version 6, as a release at that version made it, and migrated as that role.
///
/// Expected behavior:
/// - with nothing granted, the server is refused for lacking `USAGE`;
/// - with `USAGE`, the server is refused for lacking a table's rights, naming the table, and the
///   migration of the empty schema for lacking `CREATE`;
/// - with each table's rights, the server opens the store;
/// - the migration that would move it forward, which makes tables, is refused for lacking
///   `CREATE`.
#[test]
fn a_server_and_a_migration_each_need_their_rights_and_name_the_first_lacked() {
    runtime().block_on(async {
        let admin = connected().await;
        let (made, empty) = (named("granted", 0), named("ungranted", 0));
        let role = named("role", 0);
        emptied(&admin, &made).await;
        emptied(&admin, &empty).await;
        Schema::new(&url(), &made).await.unwrap();
        let (store, bare) = (quoted(&made), quoted(&empty));
        let ask = |text: String| {
            let admin = &admin;
            async move { admin.batch_execute(&text).await.unwrap() }
        };
        ask(format!("DROP ROLE IF EXISTS {}", quoted(&role))).await;
        ask(format!("CREATE ROLE {} LOGIN", quoted(&role))).await;
        let to = Connect::new(as_user(&role, ""));

        let ungranted = answered(Schema::served(&to, &made).await);
        ask(format!(
            "GRANT USAGE ON SCHEMA {store}, {bare} TO {}",
            quoted(&role)
        ))
        .await;
        let used = [
            answered(Schema::served(&to, &made).await),
            Schema::migrate(&to, &empty).await.map(drop),
        ];
        ask(format!(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA {store} TO {}",
            quoted(&role)
        ))
        .await;
        let granted = answered(Schema::served(&to, &made).await);
        behind(&admin, &made, 6).await;
        let moving = Schema::migrate(&to, &made).await.map(drop);
        ask(format!("DROP OWNED BY {}", quoted(&role))).await;
        ask(format!("DROP ROLE {}", quoted(&role))).await;

        let lacks = |schema: &str, lacks: &str| {
            Err(Unopened::Rights {
                schema: schema.to_owned(),
                lacks: lacks.to_owned(),
            })
        };
        assert_eq!(ungranted, lacks(&made, "`USAGE`"));
        assert_eq!(
            used,
            [
                lacks(
                    &made,
                    "`SELECT`, `INSERT`, `UPDATE` or `DELETE` on its table `appended`"
                ),
                lacks(&empty, "`CREATE`"),
            ]
        );
        assert_eq!(granted, Ok(()));
        assert_eq!(moving, lacks(&made, "`CREATE`"));
    });
}

/// A password given in a file is read at each new connection, and no refusal or `Debug` says it.
///
/// Scenario: a store is made; a place is served whose password is a file that does not exist yet,
/// then once the file holds a password the run makes, and a handle is opened on it; the file is
/// then removed and a second handle opened. Another place gives another such password as a value.
///
/// Expected behavior:
/// - the place is refused as `Password`, naming the file, before the file is there, and opens once
///   it is; its first handle opens, and the second is refused once the file is gone;
/// - no refusal's words and neither place's `Debug` hold either password.
#[test]
fn a_password_file_is_read_at_each_new_connection_and_never_said() {
    runtime().block_on(async {
        let schema = named("secret", 0);
        emptied(&connected().await, &schema).await;
        Schema::new(&url(), &schema).await.unwrap();
        let folder = std::env::temp_dir().join(named("password", 0));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("password");
        drop(std::fs::remove_file(&file));
        let to = Connect::new(url()).password(Password::File(file.clone()));
        let (rotated, held) = (["rotated", "word"].join("-"), ["held", "word"].join("-"));
        let valued = Connect::new(url()).password(Password::Value(held.clone()));

        let unread = answered(Schema::served(&to, &schema).await);
        std::fs::write(&file, format!("{rotated}\n")).unwrap();
        let place = Schema::served(&to, &schema).await.unwrap();
        let first = place.open().await.map(drop);
        std::fs::remove_file(&file).unwrap();
        let second = place.open().await.map(drop);
        std::fs::remove_dir_all(&folder).unwrap();

        let Err(Unopened::Password {
            file: unread_file, ..
        }) = &unread
        else {
            panic!("the place was opened, or refused otherwise: {unread:?}");
        };
        let words = (unread.clone().err()).map_or_else(String::new, |refused| refused.words());
        let said = format!("{words} {unread:?} {to:?} {valued:?}");
        assert_eq!(unread_file, &file.display().to_string());
        assert_eq!(first, Ok(()));
        assert_eq!(second, Err(store::Error::Unavailable));
        assert!(!said.contains(&rotated), "{said}");
        assert!(!said.contains(&held), "{said}");
    });
}

/// A pooled handle holds as many connections as its place pools, each opened at once.
///
/// Scenario: a store is made; a place that pools three connections, its address naming an
/// application of the test's own, opens a pooled handle and a plain one.
///
/// Expected behavior:
/// - the server holds four connections of that application: three of the pooled handle and one of
///   the plain one.
#[test]
fn a_pooled_handle_holds_as_many_connections_as_its_place_pools() {
    runtime().block_on(async {
        let schema = named("pool", 0);
        emptied(&connected().await, &schema).await;
        Schema::new(&url(), &schema).await.unwrap();
        let application = named("pooled", 0);
        let to = Connect::new(format!("{}?application_name={application}", url()))
            .connections(NonZeroUsize::new(3).unwrap());

        let place = Schema::served(&to, &schema).await.unwrap();
        let (pooled, plain) = (place.pooled().await.unwrap(), place.open().await.unwrap());
        let held: i64 = connected()
            .await
            .query_typed_one(
                "SELECT count(*) FROM pg_catalog.pg_stat_activity WHERE application_name = $1",
                &[(&application, Type::TEXT)],
            )
            .await
            .unwrap()
            .get(0);
        drop((pooled, plain));

        assert_eq!(held, 4);
    });
}
