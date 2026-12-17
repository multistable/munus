// SPDX-License-Identifier: Apache-2.0
//! A store on Postgres that a later release wrote, put back under this build: a start and a
//! migration are each refused `store_ahead`, before the start says it is ready.

use serde_json::json;

use super::sql::Database;
use super::{READS, emptied, folders, migrated, named, refused, settings};
use crate::serve::running::{RULE, Running, act, dev};

/// Returns the settings' folder of a store on Postgres in a schema of the test's own named by
/// `word`, migrated, on which a server in development committed the owner's rule of `agent` and
/// stopped; with the schema.
fn served(database: &Database, word: &str) -> (std::path::PathBuf, String) {
    let schema = named(word);
    emptied(database, &schema);
    let (folder, data) = folders(word);
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    assert_eq!(
        running.signalled("TERM").and_then(|status| status.code()),
        Some(0)
    );
    (folder, schema)
}

/// A store on Postgres that a later release wrote is refused `store_ahead` by a start and by a
/// migration, at its schema's version or at its mark's spelling.
///
/// Scenario: two schemas of the test's own, each migrated and served once, the owner's rule
/// committed. The first's version is set one past what this build reads, as a later release's
/// migration leaves it; the second's mark is set to the spelling 7, as a later release's start
/// leaves it. `munus serve` and `munus migrate` on each.
///
/// Expected behavior:
/// - the start on the first exits 1 with one line, `store_ahead`, of `schema`, at 8 where 7 is
///   read; the migration is refused alike, and moves nothing back;
/// - the start and the migration on the second exit 1 with one line, `store_ahead`, of
///   `spelling`, at 7 where 6 is read.
#[test]
fn a_store_on_postgres_that_a_later_release_wrote_is_refused() {
    let database = Database::tests();
    let (schema_ahead, schema) = served(&database, "ahead_schema");
    database.ask(&format!(
        "UPDATE {schema}.version SET version = {}",
        READS + 1
    ));
    let (spelling_ahead, spelled) = served(&database, "ahead_spelling");
    database.ask(&format!(
        "UPDATE {spelled}.signal SET value = convert_to('7', 'UTF8') \
         WHERE about = convert_to('spelling mark', 'UTF8')"
    ));

    let (code, refusal, _) = refused(&schema_ahead);
    let (moved, said) = migrated(&schema_ahead, &[]);
    let (spelling_code, spelling, _) = refused(&spelling_ahead);
    let (spelling_moved, spelling_said) = migrated(&spelling_ahead, &[]);

    let ahead = |of: &str, holds: i64, reads: i64| json!({ "of": of, "holds": holds.to_string(), "reads": reads.to_string() });
    for (exit, line) in [(code, &refusal), (moved, &said)] {
        assert_eq!(
            (exit, &line["error"]["reason"]),
            (Some(1), &json!("store_ahead")),
            "{line}"
        );
        assert_eq!(line["error"]["details"], ahead("schema", READS + 1, READS));
    }
    for (exit, line) in [(spelling_code, &spelling), (spelling_moved, &spelling_said)] {
        assert_eq!(
            (exit, &line["error"]["reason"]),
            (Some(1), &json!("store_ahead")),
            "{line}"
        );
        assert_eq!(line["error"]["details"], ahead("spelling", 7, 6));
    }
}

/// A start on a store whose mark is ahead writes nothing at all before its refusal, not even the
/// space a start makes where the store holds none: the mark is read before the space is made.
///
/// Scenario: a schema of the test's own, migrated and never served, so it holds no space; its
/// mark set to the spelling 7; every table of the schema counting each row written into a table
/// of a schema beside it. `munus serve` on it.
///
/// Expected behavior:
/// - the start exits 1 with `store_ahead`;
/// - no row of the schema was written: the count is 0.
#[test]
fn a_start_on_a_store_marked_ahead_writes_nothing_before_its_refusal() {
    let database = Database::tests();
    let schema = named("ahead_unmade");
    emptied(&database, &schema);
    let counts = format!("{schema}_writes");
    database.ask(&format!("DROP SCHEMA IF EXISTS {counts} CASCADE"));
    let (folder, data) = folders("ahead_unmade");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    database.ask(&format!(
        "UPDATE {schema}.signal SET value = convert_to('7', 'UTF8') \
         WHERE about = convert_to('spelling mark', 'UTF8')"
    ));
    database.ask(&format!(
        "CREATE SCHEMA {counts}; CREATE TABLE {counts}.written (name text); \
         CREATE FUNCTION {counts}.count() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN INSERT INTO {counts}.written VALUES (TG_TABLE_NAME); RETURN NULL; END $$; \
         DO $$ DECLARE t text; BEGIN FOR t IN SELECT tablename FROM pg_tables \
         WHERE schemaname = '{schema}' LOOP EXECUTE format('CREATE TRIGGER counted AFTER \
         INSERT OR UPDATE OR DELETE ON {schema}.%I FOR EACH ROW EXECUTE FUNCTION \
         {counts}.count()', t); END LOOP; END $$"
    ));

    let (code, refusal, _) = refused(&folder);

    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("store_ahead")),
        "{refusal}"
    );
    database.ask(&format!(
        "DO $$ BEGIN IF (SELECT count(*) FROM {counts}.written) > 0 THEN \
         RAISE EXCEPTION 'a refused start wrote'; END IF; END $$; DROP SCHEMA {counts} CASCADE"
    ));
}
