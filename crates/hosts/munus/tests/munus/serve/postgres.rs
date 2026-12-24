// SPDX-License-Identifier: Apache-2.0
//! The built program on Postgres: `munus migrate`, planned, applied, applied again and raced; a
//! server in production on the store it made, over TLS to a server of the tests' own in front of
//! the tests' Postgres; and each refusal of a start on Postgres, printed as its one line: a schema
//! not migrated, a server it cannot trust, and a user that lacks its rights; a server that stops
//! answering, and a migration refused on another's lock (`stalled`); a runtime's path through
//! it, end to end (`journey`); two starts at once with one charter (`charter`); and a task's
//! changes streamed over A2A (`streams`); a store a later release wrote, refused (`ahead`); and
//! a send to fifty seats, admitted whole (`selected`); and a plan of a send to 120 keys, applied
//! by its author, and again across a kill (`planned`); and `munus restore` of a store on Postgres,
//! and each cut of its apply (`restored`). Each test makes a schema of its own,
//! which the store never makes. A start dials the address its settings name, as they name it, at
//! a listener of the test's own and no Postgres (`dialed`).

mod ahead;
mod asked;
mod burst;
mod charter;
mod dialed;
mod gate;
mod journey;
mod limits;
mod lists;
mod planned;
pub(super) mod relay;
mod restored;
mod selected;
pub(super) mod sql;
mod stalled;
mod streams;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use self::gate::Gate;
use self::relay::Relay;
use self::sql::Database;
use super::drain::{eventually, status};
use super::missing;
use super::running::{RULE, Running, act, dev};
use super::started::doctor::{check, doctored};

/// The version of the store the program reads.
pub(super) const READS: i64 = 7;

/// Returns a name of the test's own, for a schema or a role: `word` and the process.
pub(super) fn named(word: &str) -> String {
    format!("munus_program_{word}_{}", std::process::id())
}

/// Makes the schema `schema` empty in the tests' database, dropping one a run before left.
pub(super) fn emptied(database: &Database, schema: &str) {
    database.ask(&format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}"
    ));
}

/// Writes a settings file to `folder`, its data directory `data`, that keeps the store in the
/// schema `schema` at `url`, its CA bundle `ca` where there is one, with `more` before it:
/// development, unless `more` says otherwise; a stop by `SIGTERM` serves on for no time.
pub(super) fn settings(
    folder: &Path,
    data: &Path,
    (url, schema, ca): (&str, &str, Option<&Path>),
    more: &str,
) {
    std::fs::create_dir_all(folder).unwrap();
    let ca = ca.map_or_else(String::new, |ca| format!("ca = \"{}\"\n", ca.display()));
    let text = format!(
        "{more}[listen]\nport = 0\ndrain = 0\n[store]\nkind = \"postgres\"\ndata = \"{}\"\nurl = \"{url}\"\nschema = \"{schema}\"\n{ca}",
        data.display()
    );
    std::fs::write(folder.join("munus.toml"), text).unwrap();
}

/// The settings of production known by a platform's issuer, whose keys are at a port where nothing
/// listens, and owned by an operator its tokens name.
pub(super) const PRODUCTION: &str = "mode = \"production\"\nowner = \"pf:operator:7\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://platform.example\"\njwks = \"http://127.0.0.1:9/keys\"\naudience = \"munus-dev\"\nprefix = \"pf\"\n";

/// Returns how `munus migrate` with `words` ended in `folder`: its exit code and its one line read
/// as JSON.
pub(super) fn migrated(folder: &Path, words: &[&str]) -> (Option<i32>, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .arg("migrate")
        .args(["--config", "munus.toml"])
        .args(words)
        .current_dir(folder)
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    (output.status.code(), serde_json::from_str(&line).unwrap())
}

/// Returns how a start of `munus serve` on the settings in `folder` ended: its exit code, its one
/// line read as JSON, and its standard error; or panics where it serves.
fn refused(folder: &Path) -> (Option<i32>, Value, String) {
    let mut start = Running::start_in(folder, &["--config", "munus.toml"]);
    let status = start.ended();
    let printed = start.out_once(|_| false);
    assert_eq!(printed.lines().count(), 1, "{printed}");
    (
        status.and_then(|status| status.code()),
        serde_json::from_str(&printed).unwrap(),
        start.err(),
    )
}

/// Returns a folder of the test's own for its settings, and a missing data directory.
pub(super) fn folders(word: &str) -> (PathBuf, PathBuf) {
    let folder =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-settings", named(word)));
    (folder, missing(&named(word)))
}

/// `munus migrate` makes the store, then finds it current; a server in production then serves it
/// over TLS, keeping its anchor and its lock beside it and no token.
///
/// Scenario: an empty schema, and a TLS server of the tests' own in front of their Postgres;
/// settings of production known by a platform's issuer, the store on Postgres through that server,
/// its CA in `store.ca`. `munus migrate --plan`, `munus migrate` twice, then `munus serve`, which is
/// stopped by `SIGTERM`.
///
/// Expected behavior:
/// - the plan and the first migration say the schema held no store and is made at 7, the plan
///   changing nothing; the second says it held 7 and is current; each exits 0;
/// - the server's ready line says production on `postgres`, at its address with TLS, the schema
///   and no password; it stops at the signal, exiting 0;
/// - its data directory holds `anchor` and an empty `lock`, and no `token`.
#[test]
fn a_migration_makes_the_store_and_a_production_server_serves_it_over_tls() {
    let database = Database::tests();
    let schema = named("served");
    emptied(&database, &schema);
    let (folder, data) = folders("served");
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

    let said = [
        migrated(&folder, &["--plan"]),
        migrated(&folder, &[]),
        migrated(&folder, &[]),
    ];
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    let ready = running.ready();
    let stopped = running.signalled("TERM");

    let migration = |plan: bool, held: Option<i64>, moved: &str| {
        let said = json!({ "migrate": {
            "storage": "postgres", "plan": plan, "schema": schema,
            "held": held, "reaches": READS, "moved": moved
        }});
        (Some(0), said)
    };
    let migrations = [
        migration(true, None, "made"),
        migration(false, None, "made"),
        migration(false, Some(READS), "current"),
    ];
    for (said, expected) in said.iter().zip(&migrations) {
        assert_eq!((said.0, &said.1["result"]), (expected.0, &expected.1));
    }
    let ready = ready.unwrap();
    assert_eq!(
        (&ready["mode"], &ready["storage"]),
        (&json!("production"), &json!("postgres"))
    );
    let store = &ready["postgres"];
    assert_eq!(store["schema"], json!(schema));
    assert!(
        store["url"]
            .as_str()
            .unwrap()
            .contains("sslmode=verify-full"),
        "{ready}"
    );
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
    assert_eq!(std::fs::read_to_string(data.join("lock")).unwrap(), "");
    assert!(data.join("anchor").exists() && !data.join("token").exists());
}

/// Two `munus migrate` at once make the store once: the second waits on the first's lock, then
/// finds it made.
///
/// Scenario: an empty schema; two runs of `munus migrate` on the same settings, started together.
///
/// Expected behavior:
/// - each exits 0; one says it made the store at 7, and the other that it held 7 and is current.
#[test]
fn two_migrations_at_once_make_the_store_once() {
    let database = Database::tests();
    let schema = named("raced");
    emptied(&database, &schema);
    let (folder, data) = folders("raced");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");

    let racing = || {
        let folder = folder.clone();
        std::thread::spawn(move || migrated(&folder, &[]))
    };
    let (first, second) = (racing(), racing());
    let mut said = [first.join().unwrap(), second.join().unwrap()];
    said.sort_by_key(|(_, said)| said["result"]["migrate"]["moved"].to_string());

    let moved: Vec<(Option<i32>, &Value)> = (said.iter())
        .map(|(code, said)| (*code, &said["result"]["migrate"]["moved"]))
        .collect();
    assert_eq!(
        moved,
        [(Some(0), &json!("current")), (Some(0), &json!("made"))]
    );
}

/// A server on a schema not migrated, on a server it cannot trust, as a user that lacks its
/// rights, or on a schema that holds a table not the store's, prints its one refusal and serves
/// nothing; `munus migrate` refuses the last three alike.
///
/// Scenario: development settings of a store on Postgres: an empty schema served directly; a
/// schema served over the tests' TLS server with the bundle of a CA that signed nothing it
/// presents; a migrated schema served as a role of the test's own that may log in and holds no
/// right; and a schema that holds the table `elsewhere` alone, served directly; each started with
/// `munus serve`, and the last three migrated too.
///
/// Expected behavior:
/// - the first is refused `schema_unmigrated`, holding `none` and reading `7`, its note naming
///   `munus migrate`;
/// - the second is refused `store_untrusted` by the start and by the migration, its cause naming
///   the certificate;
/// - the third is refused `database_refused` by the start and by the migration, its cause naming
///   `USAGE`;
/// - the fourth is refused `database_refused` by the start and by the migration, its cause naming
///   the relation `elsewhere`;
/// - each start exits 1, and each migration 1.
#[test]
fn a_start_on_postgres_that_cannot_serve_prints_its_one_refusal() {
    let database = Database::tests();
    let (unmigrated, untrusted, unpermitted) = (
        named("unmigrated"),
        named("untrusted"),
        named("unpermitted"),
    );
    let (stranger, role) = (named("stranger"), named("role"));
    for schema in [&unmigrated, &untrusted, &unpermitted, &stranger] {
        emptied(&database, schema);
    }
    database.ask(&format!("CREATE TABLE {stranger}.elsewhere (kept integer)"));
    database.ask(&format!(
        "DROP ROLE IF EXISTS {role}; CREATE ROLE {role} LOGIN"
    ));
    let direct = database.address(&database.user, "");
    let (folder, data) = folders("unmigrated");
    settings(&folder, &data, (&direct, &unmigrated, None), "");
    let first = refused(&folder);
    settings(&folder, &data, (&direct, &unpermitted, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let relay = Relay::start(&database.at, &folder.join("tls"));
    let mut cases = Vec::new();
    let through = format!(
        "postgresql://{}@127.0.0.1:{}/{}",
        database.user, relay.port, database.name
    );
    let as_role = database.address(&role, "");
    for (word, url, schema, ca) in [
        (
            "untrusted",
            &through,
            &untrusted,
            Some(relay.other.as_path()),
        ),
        ("unpermitted", &as_role, &unpermitted, None),
        ("stranger", &direct, &stranger, None),
    ] {
        let (folder, data) = folders(word);
        settings(&folder, &data, (url, schema, ca), "");
        cases.push((refused(&folder), migrated(&folder, &[])));
    }
    database.ask(&format!("DROP ROLE {role}"));

    let (code, refusal, note) = first;
    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("schema_unmigrated")),
        "{refusal}"
    );
    assert_eq!(
        refusal["error"]["details"],
        json!({ "holds": "none", "reads": "7" })
    );
    assert!(note.contains("munus migrate"), "{note}");
    let expected = [
        ("store_untrusted", "certificate"),
        ("database_refused", "`USAGE`"),
        (
            "database_refused",
            "the relation `elsewhere`, which is not the store's",
        ),
    ];
    for (((code, refusal, _), (migrated, said)), (reason, cause)) in cases.iter().zip(expected) {
        assert_eq!(
            (code, &refusal["error"]["reason"]),
            (&Some(1), &json!(reason)),
            "{refusal}"
        );
        assert!(
            refusal["error"]["details"]["cause"]
                .as_str()
                .unwrap()
                .contains(cause),
            "{refusal}"
        );
        assert_eq!(
            (migrated, &said["error"]["reason"]),
            (&Some(1), &json!(reason)),
            "{said}"
        );
    }
}

/// A start whose data directory was lost, over a store on Postgres that has served, is refused
/// `anchor_unmatched`, naming the space and the directory, and makes no anchor there.
///
/// Scenario: an empty schema, migrated; a server in development on it, its owner's rule of
/// `agent` committed, then stopped by `SIGTERM`; its data directory removed, as a lost volume
/// loses it; then `munus serve` again on the same settings.
///
/// Expected behavior:
/// - the second start exits 1 with one line, refused `anchor_unmatched`, its details the space
///   `dev` and the data directory; its fix names `store.data`, and an empty schema to begin anew;
/// - the data directory holds no anchor: the start made none beside the store that served.
#[test]
fn a_start_over_a_store_that_served_with_its_data_directory_lost_names_the_anchor() {
    let database = Database::tests();
    let schema = named("lost");
    emptied(&database, &schema);
    let (folder, data) = folders("lost");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    assert_eq!(
        running.signalled("TERM").and_then(|status| status.code()),
        Some(0)
    );
    std::fs::remove_dir_all(&data).unwrap();

    let (code, refusal, _) = refused(&folder);

    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("anchor_unmatched")),
        "{refusal}"
    );
    assert_eq!(
        refusal["error"]["details"],
        json!({ "space": "dev", "data": data.display().to_string() })
    );
    let fix = refusal["fix"].as_str().unwrap();
    assert!(
        fix.contains("`store.data`") && fix.contains("empty schema"),
        "{fix}"
    );
    assert!(!data.join("anchor").exists());
}

/// A server on Postgres is ready while its database answers, not while it cannot be reached, and
/// ready again once it is back; `/livez` asks the database nothing.
///
/// Scenario: an empty schema, migrated; a server in development on it through a gate of the
/// test's own in front of the tests' Postgres. `/readyz` is asked; the gate cuts every connection
/// and each new one, and `/readyz` and `/livez` are asked; the gate opens again, and `/readyz` is
/// asked; then the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - `/readyz` is answered 200, comes to be answered 503 while the gate is cut, and 200 again once
///   it opens;
/// - `/livez` is answered 200 while the gate is cut;
/// - the server stops at the signal, its process ending with `0`.
#[test]
fn a_server_on_postgres_is_ready_while_its_database_answers() {
    let database = Database::tests();
    let schema = named("ready");
    emptied(&database, &schema);
    let (folder, data) = folders("ready");
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let gate = Gate::start(&database.at);
    let through = format!(
        "postgresql://{}@127.0.0.1:{}/{}",
        database.user, gate.port, database.name
    );
    settings(&folder, &data, (&through, &schema, None), "");
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    assert!(running.ready().is_some(), "{}", running.err());

    let before = status(&running, "/readyz");
    gate.cut();
    let unready = eventually(|| status(&running, "/readyz").contains(" 503 "));
    let lived = status(&running, "/livez");
    gate.open();
    let back = eventually(|| status(&running, "/readyz") == "HTTP/1.1 200 OK");
    let stopped = running.signalled("TERM");

    assert_eq!(before, "HTTP/1.1 200 OK");
    assert!(
        unready,
        "`/readyz` was never answered 503 with the database cut off"
    );
    assert_eq!(lived, "HTTP/1.1 200 OK");
    assert!(
        back,
        "`/readyz` was never answered 200 once the database was back"
    );
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
}

/// `munus doctor` says that a server's store does not answer while its database cannot be reached,
/// and finds the space healthy once it is back.
///
/// Scenario: a server in development on an empty schema, migrated, through a gate of the test's
/// own in front of the tests' Postgres; the gate cuts every connection until `/readyz` is answered
/// 503, and `munus doctor --data <data> --port <its port>` runs; the gate opens again until
/// `/readyz` is answered 200, and it runs again.
///
/// Expected behavior:
/// - while the gate is cut, `store` fails, saying the store or anchor does not answer, and every
///   check after it is unread, naming it; `ok` is true;
/// - once it is open, the space is healthy.
#[test]
fn doctor_says_the_store_does_not_answer_while_its_database_is_cut_off() {
    let database = Database::tests();
    let schema = named("doctor");
    emptied(&database, &schema);
    let (folder, data) = folders("doctor");
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let gate = Gate::start(&database.at);
    let through = format!(
        "postgresql://{}@127.0.0.1:{}/{}",
        database.user, gate.port, database.name
    );
    settings(&folder, &data, (&through, &schema, None), "");
    let running = Running::start_in(&folder, &["--config", "munus.toml"]);
    assert!(running.ready().is_some(), "{}", running.err());
    let port = running.address().port();

    gate.cut();
    assert!(eventually(|| status(&running, "/readyz").contains(" 503 ")));
    let cut = doctored(&folder, &data, port, &[]);
    gate.open();
    assert!(eventually(
        || status(&running, "/readyz") == "HTTP/1.1 200 OK"
    ));
    let back = doctored(&folder, &data, port, &[]);

    let store = check(&cut, "store");
    assert_eq!(
        (&store["state"], &store["message"]),
        (
            &json!("failed"),
            &json!("The server's store or anchor does not answer.")
        ),
        "{cut}"
    );
    assert_eq!(
        check(&cut, "log")["message"],
        "Not read: it waits on `store`."
    );
    assert_eq!(cut["ok"], true);
    assert_eq!(
        back.pointer("/result/doctor/healthy"),
        Some(&json!(true)),
        "{back}"
    );
}
