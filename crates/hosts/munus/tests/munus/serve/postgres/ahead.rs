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
