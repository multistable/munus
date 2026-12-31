// SPDX-License-Identifier: Apache-2.0
//! A store on Postgres that a later release wrote, put back under this build: a start and a
//! migration are each refused `store_ahead`, before the start says it is ready. And one that keeps
//! a time ahead of the system's clock, refused `data_unusable`.

use serde_json::json;

use super::sql::Database;
use super::{READS, emptied, folders, migrated, named, refused, settings};
use crate::serve::refused::{AHEAD, KEEPS};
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
/// migration leaves it; the second's mark is set to the spelling 10, as a later release's start
/// leaves it. `munus serve` and `munus migrate` on each.
///
/// Expected behavior:
/// - the start on the first exits 1 with one line, `store_ahead`, of `schema`, at 8 where 7 is
///   read; the migration is refused alike, and moves nothing back;
/// - the start and the migration on the second exit 1 with one line, `store_ahead`, of
///   `spelling`, at 10 where 9 is read.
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
        "UPDATE {spelled}.signal SET value = convert_to('10', 'UTF8') \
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
        assert_eq!(line["error"]["details"], ahead("spelling", 10, 9));
    }
}

/// The charter: `agent`, matched exactly, so that a start that is not refused writes its role.
const ROLES: &str = "[[charter.roles]]\nname = \"agent\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"key\"\neligible = \"any\"\n";

/// Returns the settings' folder of a store on Postgres in a schema of the test's own named by
/// `word`, migrated and never served, so that it holds no space, with the charter [`ROLES`]; and
/// the schema.
fn unserved(database: &Database, word: &str) -> (std::path::PathBuf, String) {
    let schema = named(word);
    emptied(database, &schema);
    let (folder, data) = folders(word);
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), ROLES);
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    (folder, schema)
}

/// Sets the mark of the store in `schema` to `spelling`, as the release of that spelling leaves it.
fn marked_as(database: &Database, schema: &str, spelling: &str) {
    database.ask(&format!(
        "UPDATE {schema}.signal SET value = convert_to('{spelling}', 'UTF8') \
         WHERE about = convert_to('spelling mark', 'UTF8')"
    ));
}

/// A start on a store whose mark is ahead writes nothing at all to the store before its refusal:
/// not the store's clock, which a read of its time moves forward, nor the roles its charter
/// commits. The mark is read before any of them.
///
/// Scenario: a schema of the test's own, migrated and never served, so it holds no space, with a
/// charter of one role; its mark set to the spelling 10; its clock set back an hour, so that a read
/// of the store's time writes it; every table of the schema counting each row written into a table
/// of a schema beside it. `munus serve` on it.
///
/// Expected behavior:
/// - the start exits 1 with `store_ahead`;
/// - no row of the schema was written: the count is empty, else it is named by table.
#[test]
fn a_start_on_a_store_marked_ahead_writes_nothing_before_its_refusal() {
    let database = Database::tests();
    let (folder, schema) = unserved(&database, "ahead_unmade");
    let counts = format!("{schema}_writes");
    marked_as(&database, &schema, "10");
    database.ask(&format!(
        "UPDATE {schema}.clock SET latest = latest - 3600; \
         DROP SCHEMA IF EXISTS {counts} CASCADE; \
         CREATE SCHEMA {counts}; CREATE TABLE {counts}.written (name text); \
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
        "DO $$ DECLARE counted text; BEGIN SELECT string_agg(name || ': ' || n, ', ' ORDER BY name) \
         INTO counted FROM (SELECT name, count(*) AS n FROM {counts}.written GROUP BY name) AS t; \
         IF counted IS NOT NULL THEN RAISE EXCEPTION 'a refused start wrote %', counted; END IF; \
         END $$; DROP SCHEMA {counts} CASCADE"
    ));
}

/// A start refused because the store keeps a time ahead of the system's clock leaves the mark as
/// it was: a later release refused so never raises the mark of a store it did not serve, which
/// would have the release that served it refused.
///
/// Scenario: a schema of the test's own, migrated and never served, its mark set to the spelling
/// 5, as an earlier release leaves it, and its clock a year ahead. `munus serve` on it.
///
/// Expected behavior:
/// - the start exits 1, refused `data_unusable` for the store's time;
/// - the mark is still 5.
#[test]
fn a_start_refused_for_the_store_s_time_leaves_the_mark_as_it_was() {
    let database = Database::tests();
    let (folder, schema) = unserved(&database, "ahead_clock");
    marked_as(&database, &schema, "5");
    database.ask(&format!(
        "UPDATE {schema}.clock SET latest = latest + 31536000"
    ));

    let (code, refusal, _) = refused(&folder);

    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("data_unusable")),
        "{refusal}"
    );
    database.ask(&format!(
        "DO $$ DECLARE mark text; BEGIN SELECT convert_from(value, 'UTF8') INTO mark \
         FROM {schema}.signal WHERE about = convert_to('spelling mark', 'UTF8'); \
         IF mark IS DISTINCT FROM '5' THEN RAISE EXCEPTION 'the mark is %', mark; END IF; END $$"
    ));
}

/// A start refused because the store on Postgres keeps a time ahead of the system's clock says that
/// the data directory is kept, and its note the change, which serves the store again; another
/// `--data`, which no store on Postgres takes, the fix offers a store in a directory alone.
///
/// Scenario: a schema of the test's own, migrated and served once, the owner's rule committed, its
/// clock then a year ahead. `munus serve` on it; again with `--data` naming a path where nothing
/// is; again with `--clock held`; and again once the store's time is a year back, as it is once
/// the system's clock has caught up with it.
///
/// Expected behavior:
/// - the first exits 1, refused `data_unusable`, its details, asserted whole, the store's time as
///   their `cause`, its fix, asserted whole, that the directory is
///   kept, and its standard error, asserted whole, that the store keeps a time ahead of the
///   system's clock, with the change;
/// - the second and the third exit 1, refused `settings_refused`, as the fix and the note offer
///   both for a store in a directory alone;
/// - the fourth serves.
#[test]
fn a_store_on_postgres_ahead_of_the_system_s_clock_is_refused_and_served_again_as_its_note_says() {
    let database = Database::tests();
    let (folder, schema) = served(&database, "ahead_time");
    database.ask(&format!(
        "UPDATE {schema}.clock SET latest = latest + 31536000"
    ));

    let (code, refusal, err) = refused(&folder);
    let elsewhere = [["--data", "another"], ["--clock", "held"]].map(|named| {
        let words = [["--config", "munus.toml"], named].concat();
        let mut start = Running::start_in(&folder, &words);
        let code = start.ended().and_then(|status| status.code());
        let printed: serde_json::Value = serde_json::from_str(&start.out_once(|_| false)).unwrap();
        (code, printed["error"]["reason"].clone())
    });
    database.ask(&format!(
        "UPDATE {schema}.clock SET latest = latest - 31536000"
    ));
    let again = Running::start_in(&folder, &["--config", "munus.toml"]);

    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("data_unusable")),
        "{refusal}"
    );
    assert_eq!(refusal["error"]["details"], json!({ "cause": AHEAD }));
    assert_eq!(refusal["fix"], KEEPS);
    assert_eq!(
        err,
        "note: `munus serve` did not start: the store keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: start again once the clock has caught up or is set right, or, in development with a store in a directory, serve it with `--clock held`.\n"
    );
    let unset = (Some(1), json!("settings_refused"));
    assert_eq!(elsewhere, [unset.clone(), unset]);
    assert!(again.ready().is_some(), "{}", again.err());
}

/// A plan on a store a later release marked is refused `store_ahead` as the migration is, never
/// answered current: an operator reading "current" would take this release for the store's.
///
/// Scenario: two schemas of the test's own, migrated and never served, so at this build's schema;
/// the first's mark set to the spelling 10, the second's to `x7`, a form this build does not read.
/// `munus migrate --plan` on each.
///
/// Expected behavior:
/// - each exits 1 with one line, `store_ahead`, of `spelling`, at 10 and at `unknown` where 9 is
///   read;
/// - each mark is as it was.
#[test]
fn a_plan_on_a_store_marked_ahead_is_refused() {
    let database = Database::tests();
    let (later, later_schema) = unserved(&database, "ahead_plan");
    marked_as(&database, &later_schema, "10");
    let (unread, unread_schema) = unserved(&database, "ahead_plan_unread");
    marked_as(&database, &unread_schema, "x7");

    let planned = [
        migrated(&later, &["--plan"]),
        migrated(&unread, &["--plan"]),
    ];

    for ((code, line), holds) in planned.iter().zip(["10", "unknown"]) {
        assert_eq!(
            (code, &line["error"]["reason"]),
            (&Some(1), &json!("store_ahead")),
            "{line}"
        );
        assert_eq!(
            line["error"]["details"],
            json!({ "of": "spelling", "holds": holds, "reads": "9" })
        );
    }
    for (schema, mark) in [(&later_schema, "10"), (&unread_schema, "x7")] {
        database.ask(&format!(
            "DO $$ DECLARE mark text; BEGIN SELECT convert_from(value, 'UTF8') INTO mark \
             FROM {schema}.signal WHERE about = convert_to('spelling mark', 'UTF8'); \
             IF mark IS DISTINCT FROM '{mark}' THEN RAISE EXCEPTION 'the mark is %', mark; END IF; \
             END $$"
        ));
    }
}
