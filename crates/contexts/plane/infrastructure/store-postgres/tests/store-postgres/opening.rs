// SPDX-License-Identifier: Apache-2.0
//! How a store on Postgres is made and opened, and what each opening refuses: a schema it is not
//! given, one that holds something, two makings at once, a store at another version, a schema's
//! name that would end its identifier, a commit answered before its flush, and no runtime.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use munus_store_postgres::{Schema, Unopened};
use store::{By, Commit, Error, Ledger};

use crate::factory::{connected, emptied, named, quoted, runtime, url, waiting};
use crate::fixture::{head, home, step};

/// Returns what an opening answered, without the place it opened.
fn answered(opened: Result<Schema, Unopened>) -> Result<(), Unopened> {
    opened.map(drop)
}

/// A new store is made only in a schema the database holds and that holds nothing.
///
/// Scenario: a schema the database does not hold; one that holds a table of another's; and an
/// empty one, in which a store is made and then asked to be made again.
///
/// Expected behavior:
/// - the store is made in the empty schema;
/// - the missing schema is refused as `Missing`, and not made;
/// - the schema that holds a table is refused as `Holds`, naming the table;
/// - the schema that holds the store is refused as `Holds`, naming the first of its tables.
#[test]
fn a_new_store_is_made_only_in_a_schema_the_database_holds_and_that_holds_nothing() {
    runtime().block_on(async {
        let admin = connected().await;
        let (missing, other, made) = (named("missing", 0), named("other", 0), named("made", 0));
        let dropped = format!("DROP SCHEMA IF EXISTS {} CASCADE", quoted(&missing));
        admin.query_typed(&dropped, &[]).await.unwrap();
        emptied(&admin, &other).await;
        let table = format!("CREATE TABLE {}.t (one int)", quoted(&other));
        admin.query_typed(&table, &[]).await.unwrap();
        emptied(&admin, &made).await;

        let first = answered(Schema::new(&url(), &made).await);
        let refused = [
            answered(Schema::new(&url(), &missing).await),
            answered(Schema::new(&url(), &other).await),
            answered(Schema::new(&url(), &made).await),
        ];
        let still: i64 = admin
            .query_typed_one(
                "SELECT count(*) FROM pg_catalog.pg_namespace WHERE nspname = $1",
                &[(&missing, tokio_postgres::types::Type::TEXT)],
            )
            .await
            .unwrap()
            .get(0);

        assert_eq!(first, Ok(()));
        assert_eq!(still, 0);
        assert_eq!(
            refused,
            [
                Err(Unopened::Missing { schema: missing }),
                Err(Unopened::Holds {
                    schema: other,
                    found: "the relation `t`".to_owned()
                }),
                Err(Unopened::Holds {
                    schema: made,
                    found: "the relation `appended`".to_owned()
                }),
            ]
        );
    });
}

/// Of two makings at once of one schema, one makes the store and the other finds it made.
///
/// Scenario: a connection of the tests holds the table `version` of an empty schema made and not
/// yet committed, so that two makings of a store there begun at once both wait to make that table;
/// once both wait, the table is committed, empty.
///
/// Expected behavior:
/// - both makings come to wait on the table;
/// - one makes the store, and the other is refused as `Holds`, naming the store at version 7:
///   each made its table once more on the unique violation, and the second waited on the first's
///   lock;
/// - the schema then opens as a store at version 7.
#[test]
fn of_two_makings_at_once_of_one_schema_one_makes_the_store_and_the_other_finds_it_made() {
    runtime().block_on(async {
        let admin = connected().await;
        let name = named("twice", 0);
        emptied(&admin, &name).await;
        admin.batch_execute("BEGIN").await.unwrap();
        let table = format!(
            "CREATE TABLE {}.version (one int PRIMARY KEY CHECK (one = 1), version bigint NOT NULL \
             CHECK (version > 0))",
            quoted(&name)
        );
        admin.query_typed(&table, &[]).await.unwrap();
        let making = || {
            let (url, name) = (url(), name.clone());
            tokio::spawn(async move { answered(Schema::new(&url, &name).await) })
        };
        let (one, two) = (making(), making());

        let both = waiting(&name, 2).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let mut made = [one.await.unwrap(), two.await.unwrap()];
        made.sort_by_key(Result::is_err);
        let opened = answered(Schema::at(&url(), &name).await);

        assert!(both);
        assert_eq!(
            made,
            [
                Ok(()),
                Err(Unopened::Holds {
                    schema: name,
                    found: "a store at version 7".to_owned()
                })
            ]
        );
        assert_eq!(opened, Ok(()));
    });
}

/// A store is opened only at the version the store reads, and only where one was made.
///
/// Scenario: a store made in a schema and opened again; then its version is set back to 1 in SQL,
/// as a store of an older release would hold it; and an empty schema, and one the database does
/// not hold, are each opened as a store made before.
///
/// Expected behavior:
/// - the store opens at version 7;
/// - at version 1 it is refused as `Version`, holding 1 and reading 7, and a handle on the place
///   opened before answers `unreadable`;
/// - the empty schema is refused as `Unmade`, and the missing one as `Missing`.
#[test]
fn a_store_is_opened_only_at_the_version_the_store_reads_and_only_where_one_was_made() {
    runtime().block_on(async {
        let admin = connected().await;
        let (made, empty, missing) = (named("versions", 0), named("unmade", 0), named("absent", 0));
        emptied(&admin, &made).await;
        emptied(&admin, &empty).await;
        let dropped = format!("DROP SCHEMA IF EXISTS {} CASCADE", quoted(&missing));
        admin.query_typed(&dropped, &[]).await.unwrap();
        drop(Schema::new(&url(), &made).await.unwrap());

        let place = Schema::at(&url(), &made).await;
        let older = format!("UPDATE {}.version SET version = 1", quoted(&made));
        admin.query_typed(&older, &[]).await.unwrap();
        let handle = match &place {
            Ok(place) => place.open().await.map(drop),
            Err(_) => Ok(()),
        };
        let refused = [
            answered(Schema::at(&url(), &made).await),
            answered(Schema::at(&url(), &empty).await),
            answered(Schema::at(&url(), &missing).await),
        ];

        assert_eq!(answered(place), Ok(()));
        assert_eq!(handle, Err(Error::Unreadable));
        assert_eq!(
            refused,
            [
                Err(Unopened::Version { holds: 1, reads: 7 }),
                Err(Unopened::Unmade { schema: empty }),
                Err(Unopened::Missing { schema: missing }),
            ]
        );
    });
}

/// A schema's name names one schema, whatever it holds.
///
/// Scenario: a schema named with double quotes, a semicolon, a statement and a comment in it,
/// beside a schema of the tests holding a table that the name's statement would drop; a store is
/// made in the first, and a step committed and read there.
///
/// Expected behavior:
/// - the step lands, and reads back by its id;
/// - the store's tables are in the schema of that name, and the table beside it still stands.
#[test]
fn a_schema_s_name_names_one_schema_whatever_it_holds() {
    runtime().block_on(async {
        let admin = connected().await;
        // A name holds 63 bytes at most, so these are short.
        let beside = format!("b{}", std::process::id());
        emptied(&admin, &beside).await;
        let kept = format!("CREATE TABLE {}.kept (one int)", quoted(&beside));
        admin.query_typed(&kept, &[]).await.unwrap();
        let hostile = format!(
            "h{}\"; DROP TABLE {}.kept; --",
            std::process::id(),
            quoted(&beside)
        );
        emptied(&admin, &hostile).await;
        let store = Schema::new(&url(), &hostile)
            .await
            .unwrap()
            .open()
            .await
            .unwrap();

        let landed = store.commit(step(0, &["named"])).await;
        let read = store
            .read(
                &home(),
                By::Entries(vec![kernel::shape::ledger::Id("named".to_owned())]),
            )
            .await
            .unwrap();
        let tables = |schema: String| {
            let admin = &admin;
            async move {
                admin
                    .query_typed_one(
                        "SELECT count(*) FROM pg_catalog.pg_tables WHERE schemaname = $1",
                        &[(&schema, tokio_postgres::types::Type::TEXT)],
                    )
                    .await
                    .unwrap()
                    .get::<_, i64>(0)
            }
        };
        let (held, standing) = (tables(hostile.clone()).await, tables(beside.clone()).await);

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(read.rows.len(), 1);
        assert_eq!((held, standing), (24, 1));
    });
}

/// A connection that answers a commit before it is flushed is refused at every opening.
///
/// Scenario: a store made in a schema; then an address to the same database whose connections
/// take `synchronous_commit` off, and one whose connections take it at `local`, which flushes on
/// the server before it answers.
///
/// Expected behavior:
/// - by the first, making a store and opening one are each refused as `SynchronousCommit`, naming
///   `off`;
/// - by the second, the store opens.
#[test]
fn a_connection_that_answers_a_commit_before_it_is_flushed_is_refused_at_every_opening() {
    runtime().block_on(async {
        let admin = connected().await;
        let (made, other) = (named("flushed", 0), named("unflushed", 0));
        emptied(&admin, &made).await;
        emptied(&admin, &other).await;
        drop(Schema::new(&url(), &made).await.unwrap());
        let with = |level: &str| {
            let join = if url().contains('?') { '&' } else { '?' };
            format!("{}{join}options=-c%20synchronous_commit%3D{level}", url())
        };

        let refused = [
            answered(Schema::new(&with("off"), &other).await),
            answered(Schema::at(&with("off"), &made).await),
        ];
        let local = answered(Schema::at(&with("local"), &made).await);

        let off = || Unopened::SynchronousCommit {
            found: "off".to_owned(),
        };
        assert_eq!(refused, [Err(off()), Err(off())]);
        assert_eq!(local, Ok(()));
    });
}

/// A store is opened only inside a Tokio runtime.
///
/// Scenario: a store asked to be made, and one asked to be opened, by futures polled once by a
/// thread that runs no Tokio runtime.
///
/// Expected behavior:
/// - each is ready at its first poll, refused as `Runtime`.
#[test]
fn a_store_is_opened_only_inside_a_tokio_runtime() {
    let mut context = Context::from_waker(Waker::noop());
    let mut new = pin!(Schema::new("postgresql://nobody@127.0.0.1:1/none", "none"));
    let mut at = pin!(Schema::at("postgresql://nobody@127.0.0.1:1/none", "none"));

    let answers = [
        new.as_mut().poll(&mut context).map(answered),
        at.as_mut().poll(&mut context).map(answered),
    ];

    assert_eq!(
        answers,
        [
            Poll::Ready(Err(Unopened::Runtime)),
            Poll::Ready(Err(Unopened::Runtime))
        ]
    );
}
