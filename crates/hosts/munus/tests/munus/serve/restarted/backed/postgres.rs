// SPDX-License-Identifier: Apache-2.0
//! `munus backup` of a store on Postgres: a copy beside a server that serves it, which the store's
//! own restore takes whole into another schema; a schema with no store, one at an older version
//! and one a later release wrote, each refused as the backup's own `store_uncopied`; and a copy on
//! the settings of a server in production, over TLS.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use store::{Era, Error, Operator, Supply};
use store_postgres::Schema;

use crate::serve::missing;
use crate::serve::postgres::relay::Relay;
use crate::serve::postgres::sql::Database;
use crate::serve::postgres::{PRODUCTION, READS, emptied, folders, migrated, named, settings};
use crate::serve::running::{RULE, Running, act, dev, registration};

/// Returns what `munus backup --config munus.toml --to <to>` printed in `folder`, as JSON, and its
/// exit code.
fn backup(folder: &Path, to: &Path) -> (Value, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["backup", "--config", "munus.toml", "--to"])
        .arg(to)
        .current_dir(folder)
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let said = serde_json::from_str(line.trim_end()).unwrap_or_else(|_| json!({ "out": line }));
    (said, output.status.code())
}

/// A copy's bytes, given whole as a supply.
struct Given(Option<Vec<u8>>);

impl Supply for Given {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        std::future::ready(Ok(self.0.take()))
    }
}

/// Returns the heads that the store's own restore of the copy at `copy` puts back, as `munus
/// backup` says them, into a new store in the schema `schema`, which it empties first.
fn restored(database: &Database, copy: &Path, schema: &str) -> Value {
    emptied(database, schema);
    let url = database.address(&database.user, "");
    let bytes = std::fs::read(copy).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let heads = runtime.block_on(async {
        let store = Schema::new(&url, schema)
            .await
            .unwrap()
            .open()
            .await
            .unwrap();
        store
            .restore(&mut Given(Some(bytes)), Era(1))
            .await
            .unwrap()
    });
    Value::Array(
        (heads.into_iter())
            .map(|(space, head)| {
                json!({
                    "space": space.0.0,
                    "generation": head.generation.0,
                    "revision": head.revision.0
                })
            })
            .collect(),
    )
}

/// Ana's send to `agent/bo` under the id `p<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"p{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// A backup beside a server that serves a store on Postgres copies it whole, as the store's own
/// restore takes it, and the server serves on.
///
/// Scenario: a schema of the test's own, migrated; a server in development on it. The owner
/// declares `agent`, ana and bo register, and ana sends bo a message; with the server still
/// serving, `munus backup --config munus.toml --to <copy>`; then ana sends a second message; then
/// the copy is restored through the store's port into another schema.
///
/// Expected behavior:
/// - the backup exits 0, saying `postgres`, its path and as many bytes as the copy holds;
/// - the heads it says are those the restore puts back: `dev`, at generation 1, past the four
///   acts;
/// - the second send lands.
#[test]
fn a_backup_beside_a_server_on_postgres_copies_the_store_whole() {
    let database = Database::tests();
    let schema = named("backed");
    emptied(&database, &schema);
    let (folder, data) = folders("backed");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let copy = missing(&named("backed.copy"));
    let running = Running::start_in(&folder, &["--config", "munus.toml"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &send(1)).unwrap();

    let (said, status) = backup(&folder, &copy);
    let second = running.client("ana").act(&dev(), &send(2));
    let held = std::fs::read(&copy).unwrap_or_default();
    let back = restored(&database, &copy, &named("backed_restored"));

    assert_eq!(status, Some(0), "{said}");
    let said = &said["result"]["backup"];
    assert_eq!(said["storage"], json!("postgres"), "{said}");
    assert_eq!(said["to"], json!(copy.to_str().unwrap()));
    assert_eq!(said["bytes"], json!(held.len()));
    assert_eq!(said["heads"], back);
    assert_eq!(back[0]["space"], json!("dev"), "{back}");
    assert_eq!(back[0]["generation"], json!(1));
    assert!(back[0]["revision"].as_u64() > Some(3), "{back}");
    assert!(second.is_ok(), "{second:?}");
}

/// A schema that holds no store, one at an older version, and one a later release wrote are each
/// refused as the backup's own `store_uncopied`, by why, and each fix asks for no migration and
/// no start, which would make a store, or move it forward, before it is copied.
///
/// Scenario: an empty schema; and two schemas, each migrated and served once, the owner's rule
/// committed, whose version is then set to one before what this build reads, and one past it;
/// `munus backup --config munus.toml --to <copy>` on each.
///
/// Expected behavior:
/// - each exits 1 with one line, `store_uncopied`, with `why` `none`, `behind` and `ahead`;
/// - each fix names `--data` and asks for no `munus migrate` and no start;
/// - no copy is written.
#[test]
fn a_schema_with_no_store_or_at_another_version_is_refused_as_the_backup_s_own() {
    let database = Database::tests();
    let url = database.address(&database.user, "");
    let copy = missing(&named("uncopied.copy"));
    let mut folders_of = Vec::new();
    for (word, version) in [
        ("uncopied_none", None),
        ("uncopied_behind", Some(READS - 1)),
        ("uncopied_ahead", Some(READS + 1)),
    ] {
        let schema = named(word);
        emptied(&database, &schema);
        let (folder, data) = folders(word);
        settings(&folder, &data, (&url, &schema, None), "");
        if let Some(version) = version {
            assert_eq!(migrated(&folder, &[]).0, Some(0));
            let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
            running.client("owner").act(&dev(), &act(RULE)).unwrap();
            assert_eq!(
                running.signalled("TERM").and_then(|status| status.code()),
                Some(0)
            );
            database.ask(&format!("UPDATE {schema}.version SET version = {version}"));
        }
        folders_of.push(folder);
    }

    let said: Vec<(Value, Option<i32>)> = (folders_of.iter())
        .map(|folder| backup(folder, &copy))
        .collect();

    for ((said, status), why) in said.into_iter().zip(["none", "behind", "ahead"]) {
        assert_eq!(status, Some(1), "{said}");
        assert_eq!(said["error"]["reason"], json!("store_uncopied"), "{said}");
        assert_eq!(said["error"]["details"], json!({ "why": why }));
        let fix = said["fix"].as_str().unwrap().to_lowercase();
        assert!(fix.contains("`--data`"), "{fix}");
        for move_ in ["munus migrate", "start again", "then start"] {
            assert!(!fix.contains(move_), "{move_}: {fix}");
        }
    }
    assert!(!copy.exists());
}

/// A backup on the settings of a server in production copies its store on Postgres, over TLS.
///
/// Scenario: an empty schema, and a TLS server of the tests' own in front of the tests' Postgres;
/// settings of production known by a platform's issuer, the store through that server, its CA in
/// `store.ca`. `munus migrate`, then `munus serve`, stopped by `SIGTERM`, then `munus backup
/// --config munus.toml --to <copy>` on the same settings.
///
/// Expected behavior:
/// - the backup exits 0, saying `postgres`, as many bytes as the copy holds, and the heads that
///   the store's own restore of the copy puts back.
#[test]
fn a_backup_on_a_production_server_s_settings_copies_its_store() {
    let database = Database::tests();
    let schema = named("backed_production");
    emptied(&database, &schema);
    let (folder, data) = folders("backed_production");
    let relay = Relay::start(&database.at, &folder.join("tls"));
    let url = format!(
        "postgresql://{}@127.0.0.1:{}/{}",
        database.user, relay.port, database.name
    );
    settings(
        &folder,
        &data,
        (&url, &schema, Some(&relay.bundle)),
        PRODUCTION,
    );
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    assert!(running.ready().is_some(), "{}", running.err());
    assert_eq!(
        running.signalled("TERM").and_then(|status| status.code()),
        Some(0)
    );
    let copy = missing(&named("backed_production.copy"));

    let (said, status) = backup(&folder, &copy);
    let held = std::fs::read(&copy).unwrap_or_default();
    let back = restored(&database, &copy, &named("backed_production_restored"));

    assert_eq!(status, Some(0), "{said}");
    let said = &said["result"]["backup"];
    assert_eq!(said["storage"], json!("postgres"), "{said}");
    assert_eq!(said["bytes"], json!(held.len()));
    assert_ne!(held.len(), 0);
    assert_eq!(said["heads"], back);
}
