// SPDX-License-Identifier: Apache-2.0
//! The leaf `restore` of a store on Postgres, over the composition of the test's own: the plan's
//! digest and its result name the store by the first host, its port and the database of the
//! address the restore opens, `store.migrate_url` where the settings name one, else `store.url`,
//! never by its user; the composition is given the store with its anchor's directory resolved; a
//! store that holds nothing is offered no backup first; and an address that does not name where
//! its database is is refused before anything is read, naming its setting.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use munus_cli::serve::Postgres;
use serde_json::{Value, json};
use wire::{RestoreHead, RestorePlace, RestorePlan, Text};

use super::{Restores, answered, offered};
use crate::planted::Failed;
use crate::sessions::Place;

/// The copy the tests put back.
const COPY: &[u8] = b"a copy\n";

/// Writes `munus.toml` in `place`, naming a store on Postgres at `url` whose anchor is kept in
/// `kept`, and the copy at `kept.copy`.
fn settled(place: &Place, url: &str) -> Result<(), Failed> {
    migrating(place, url, None)
}

/// Writes `munus.toml` in `place` as [`settled`] does, and `store.migrate_url` at `migrate` where
/// it is given.
fn migrating(place: &Place, url: &str, migrate: Option<&str>) -> Result<(), Failed> {
    let migrate = migrate.map_or_else(String::new, |migrate| {
        format!("migrate_url = \"{migrate}\"\n")
    });
    std::fs::write(
        place.root().join("munus.toml"),
        format!("[store]\nkind = \"postgres\"\ndata = \"kept\"\nurl = \"{url}\"\n{migrate}"),
    )?;
    std::fs::write(place.root().join("kept.copy"), COPY)?;
    Ok(())
}

/// Returns the plan of `munus restore --config munus.toml --from kept.copy --plan` in `place`.
fn planned(place: &Place, restores: &'static Restores) -> Result<Value, Failed> {
    let line = [
        "restore",
        "--config",
        "munus.toml",
        "--from",
        "kept.copy",
        "--plan",
    ];
    answered(place, restores, &line)
}

/// What the composition was given of a store on Postgres: its address, its address for
/// migrations, its schema and its anchor's directory; none for a data directory's.
type Given = Option<(String, String, String, PathBuf)>;

/// Returns what `restores` was given of each store on Postgres, in the order it was asked.
fn named(restores: &Restores) -> Result<Vec<Given>, Failed> {
    let given = restores.given.lock().map_err(|_| "poisoned")?;
    Ok((given.iter())
        .map(|postgres: &Option<Postgres>| {
            postgres.as_ref().map(|postgres| {
                (
                    postgres.url.clone(),
                    postgres.migrate_url.clone(),
                    postgres.schema.clone(),
                    postgres.data.clone(),
                )
            })
        })
        .collect())
}

/// Returns the digest of the plan of putting the copy back on Postgres at `host`, `port` and
/// `database`, in the schema `munus`, its anchor in `place`'s `kept`, over the composition's store.
fn digest_of(place: &Place, host: &str, port: u64, database: &str) -> Result<String, Failed> {
    let data = place.root().join("kept").canonicalize()?;
    let at = RestorePlace::Postgres {
        host: Text::new(host)?,
        port: port.into(),
        database: Text::new(database)?,
        schema: Text::new("munus")?,
        data: Text::new(&data.to_string_lossy())?,
    };
    let head = RestoreHead::new(Text::new("dev")?, 3.into(), 9.into());
    let plan = RestorePlan::new(at, hmac_sha256::Hash::hash(COPY)).standing(2.into(), vec![head]);
    Ok(plan.digest()?.as_str().to_owned())
}

/// A plan of a store on Postgres names it by the first host that `store.url` names, that host's
/// port, else 5432, and the database, and never by its user: two addresses that differ in their
/// user and their second host plan one digest. Its result names the schema in place of a data
/// directory, its apply line keeps `--config`, and the composition is given the store as the
/// settings name it, its anchor's directory resolved.
///
/// Scenario: a place whose `munus.toml` names a store on Postgres in `kept` at
/// `postgresql://munus@db.example:5433,other.example/ledger`, and a copy at `kept.copy`; its plan,
/// then the apply line it offers; then the plans of the same with the user `other` and no second
/// host, and with no port.
///
/// Expected behavior:
/// - the plan is of `postgres` at `db.example`, 5433 and `ledger`, in the schema `munus`, with no
///   `data`, its args naming the config;
/// - its digest is the plan's of `db.example`, 5433 and `ledger`, the anchor's directory made whole;
/// - it offers `munus backup --help`, its line with `--apply` and the digest, `--config` kept in
///   it, then `munus restore --help`;
/// - the apply restores, the store at the era 3, saying it is of `postgres` in `munus`;
/// - the composition was given the store at the address as written, for migrations too, in the
///   schema `munus`, its anchor in the place's `kept`, for each of the two;
/// - the plan under the user `other` has the first digest; the one with no port, the digest of
///   port 5432.
#[test]
fn a_plan_on_postgres_names_the_first_host_its_port_and_the_database_and_never_the_user()
-> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-postgres")?;
    let url = "postgresql://munus@db.example:5433,other.example/ledger";
    settled(&place, url)?;

    let plan = planned(&place, &RESTORES)?;
    let digest = plan["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let apply = format!("munus restore --config munus.toml --from kept.copy --apply {digest}");
    let line = ["restore", "--config", "munus.toml", "--from", "kept.copy"];
    let mut applying = line.to_vec();
    applying.extend(["--apply", &digest]);
    let applied = answered(&place, &RESTORES, &applying)?;
    let given = named(&RESTORES)?;
    settled(&place, "postgresql://other@db.example:5433/ledger")?;
    let other = planned(&place, &RESTORES)?;
    settled(&place, "postgresql://munus@db.example/ledger")?;
    let portless = planned(&place, &RESTORES)?;

    let restore = &plan["result"]["restore"];
    let said = [
        &restore["storage"],
        &restore["host"],
        &restore["port"],
        &restore["database"],
    ];
    assert_eq!(
        json!(said),
        json!(["postgres", "db.example", 5433, "ledger"]),
        "{plan}"
    );
    assert_eq!(
        (
            &restore["schema"],
            &restore["data"],
            &plan["args"]["config"]
        ),
        (&json!("munus"), &Value::Null, &json!("munus.toml")),
        "{plan}"
    );
    assert_eq!(digest, digest_of(&place, "db.example", 5433, "ledger")?);
    assert_eq!(
        offered(&plan),
        [
            "munus backup --help",
            apply.as_str(),
            "munus restore --help"
        ]
    );
    let after = &applied["result"]["restore"];
    let said = [
        &after["plan"],
        &after["store"]["era"],
        &after["storage"],
        &after["schema"],
    ];
    assert_eq!(
        json!(said),
        json!([false, "3", "postgres", "munus"]),
        "{applied}"
    );
    assert_eq!(RESTORES.applied.load(Ordering::SeqCst), 1);
    let wanted = Some((
        url.to_owned(),
        url.to_owned(),
        "munus".to_owned(),
        place.root().join("kept"),
    ));
    assert_eq!(given, vec![wanted.clone(), wanted]);
    assert_eq!(
        other["result"]["restore"]["digest"],
        json!(digest),
        "{other}"
    );
    assert_eq!(
        portless["result"]["restore"]["digest"],
        json!(digest_of(&place, "db.example", 5432, "ledger")?),
        "{portless}"
    );
    Ok(())
}

/// A store on Postgres that holds nothing is offered no backup first: the restore would lose
/// nothing of it.
///
/// Scenario: a place whose `munus.toml` names a store on Postgres at
/// `postgresql://munus@db.example:5432/ledger`, over a composition whose store stands at the era 0
/// with no head; its plan.
///
/// Expected behavior:
/// - the store stands at the era `0` with no head, and loses nothing;
/// - the plan offers its apply line and its help, and no backup.
#[test]
fn a_store_on_postgres_that_holds_nothing_is_offered_no_backup_first() -> Result<(), Failed> {
    static RESTORES: Restores = Restores::empty();
    let place = Place::new("restore-postgres-empty")?;
    settled(&place, "postgresql://munus@db.example:5432/ledger")?;

    let plan = planned(&place, &RESTORES)?;

    let restore = &plan["result"]["restore"];
    assert_eq!(
        (&restore["store"], &restore["lost"]),
        (
            &json!({ "stands": true, "era": "0", "heads": [] }),
            &json!([])
        ),
        "{plan}"
    );
    let digest = restore["digest"].as_str().unwrap_or_default();
    let apply = format!("munus restore --config munus.toml --from kept.copy --apply {digest}");
    assert_eq!(offered(&plan), [apply.as_str(), "munus restore --help"]);
    Ok(())
}

/// An address that does not name where its database is, its host or its database, or that names a
/// port that is no number, is refused `invalid_setting` before anything is read: neither the copy,
/// which is missing, nor the store, nor the anchor's directory, which is not made.
///
/// Scenario: a place whose `munus.toml` names a store on Postgres in `kept`, in turn at
/// `postgresql://munus@db.example`, at `postgresql:///ledger` and at
/// `postgresql://munus@db.example:five/ledger`; then at `postgresql://munus@db.example/ledger`
/// with `store.migrate_url` at `postgresql://owner@db.example`; `munus restore --config munus.toml
/// --from missing.copy --plan`, no file at `missing.copy`.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, naming `store.url`, or `store.migrate_url` where the
///   settings name one, the address by its scheme, host and port, the rest hidden, or by its
///   scheme alone where it names no host and port a URL may, and the address a restore takes, and
///   why;
/// - the composition was asked nothing, and `kept` was not made.
#[test]
fn an_address_that_names_no_host_or_no_database_is_refused_before_anything_is_read()
-> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-postgres-unnamed")?;
    let expected = "an address that names its host and its database, `postgresql://<user>@<host>:<port>/<database>`, its port a number where it names one: a restore names the database it replaces, and never takes it from the driver's defaults";

    let mut refused = Vec::new();
    for (url, migrate) in [
        ("postgresql://munus@db.example", None),
        ("postgresql:///ledger", None),
        ("postgresql://munus@db.example:five/ledger", None),
        (
            "postgresql://munus@db.example/ledger",
            Some("postgresql://owner@db.example"),
        ),
    ] {
        migrating(&place, url, migrate)?;
        let line = [
            "restore",
            "--config",
            "munus.toml",
            "--from",
            "missing.copy",
            "--plan",
        ];
        let said = answered(&place, &RESTORES, &line)?;
        refused.push((
            said["error"]["reason"].clone(),
            said["error"]["details"].clone(),
        ));
    }

    let wanted = |setting: &str, value: &str| {
        (
            json!("invalid_setting"),
            json!({ "setting": setting, "value": value, "expected": expected }),
        )
    };
    assert_eq!(
        refused,
        vec![
            wanted("store.url", "postgresql://(hidden)@db.example"),
            wanted("store.url", "postgresql://(hidden)"),
            wanted("store.url", "postgresql://(hidden)"),
            wanted("store.migrate_url", "postgresql://(hidden)@db.example"),
        ]
    );
    assert_eq!(RESTORES.asked.load(Ordering::SeqCst), 0);
    assert!(!place.root().join("kept").exists());
    Ok(())
}

/// A plan and an apply name the store by the address the restore opens: `store.migrate_url` where
/// the settings name one, which a pooler's `store.url` differs from in its host, its port and its
/// database's name.
///
/// Scenario: a place whose `munus.toml` names a store on Postgres in `kept` at
/// `postgresql://munus@pool.example:6432/pooled`, its `store.migrate_url` at
/// `postgresql://owner@db.example:5433/ledger`; its plan, then the apply line it offers.
///
/// Expected behavior:
/// - the plan's digest is the plan's of `db.example`, 5433 and `ledger`, and never of the pooler's
///   address;
/// - the plan's result and the apply's each name `db.example`, 5433 and `ledger`, in the schema
///   `munus`;
/// - the composition was given the store at both addresses, as written.
#[test]
fn a_plan_names_the_database_the_restore_opens_the_migration_s_where_the_settings_name_one()
-> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-postgres-migrated")?;
    let (url, migrate) = (
        "postgresql://munus@pool.example:6432/pooled",
        "postgresql://owner@db.example:5433/ledger",
    );
    migrating(&place, url, Some(migrate))?;

    let plan = planned(&place, &RESTORES)?;
    let digest = plan["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let line = [
        "restore",
        "--config",
        "munus.toml",
        "--from",
        "kept.copy",
        "--apply",
    ];
    let mut applying = line.to_vec();
    applying.push(&digest);
    let applied = answered(&place, &RESTORES, &applying)?;
    let given = named(&RESTORES)?;

    assert_eq!(digest, digest_of(&place, "db.example", 5433, "ledger")?);
    assert_ne!(digest, digest_of(&place, "pool.example", 6432, "pooled")?);
    let place_of = |said: &Value| {
        let restore = &said["result"]["restore"];
        json!([
            restore["host"],
            restore["port"],
            restore["database"],
            restore["schema"]
        ])
    };
    let wanted = json!(["db.example", 5433, "ledger", "munus"]);
    assert_eq!(
        (place_of(&plan), place_of(&applied)),
        (wanted.clone(), wanted),
        "{applied}"
    );
    let at = Some((
        url.to_owned(),
        migrate.to_owned(),
        "munus".to_owned(),
        place.root().join("kept"),
    ));
    assert_eq!(given, vec![at.clone(), at]);
    Ok(())
}
