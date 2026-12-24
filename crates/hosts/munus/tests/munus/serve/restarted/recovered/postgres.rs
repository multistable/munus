// SPDX-License-Identifier: Apache-2.0
//! `munus restore` of a store on Postgres, end to end on the built program: `anchor_unmatched`'s
//! way back, a store whose `store.data` was lost backed up and put back, then served; a run under a
//! user and a password file, neither of which any line of the restore says; a role that is not the
//! tables' owner, refused `database_refused` with the store as it stood; and a schema not migrated,
//! then migrated and empty. Each cut of an apply, as the state it leaves, is `killed`'s.

mod killed;

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::super::restored::landed;
use crate::serve::missing;
use crate::serve::postgres::sql::Database;
use crate::serve::postgres::{emptied, folders, migrated, named, refused, settings};
use crate::serve::running::{RULE, Running, act, dev, registration};

/// Returns what `munus <words>` printed in `folder`, its one line read as JSON, its exit code and
/// its standard error.
fn munus_in(folder: &Path, words: &[&str]) -> (Value, Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(folder)
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let said = serde_json::from_str(line.trim_end()).unwrap_or_else(|_| json!({ "out": line }));
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    (said, output.status.code(), err)
}

/// Adds `line` to the settings file in `folder`, at its end: in its last table, `[store]`.
fn added(folder: &Path, line: &str) {
    let mut text = std::fs::read_to_string(folder.join("munus.toml")).unwrap();
    text.push_str(line);
    text.push('\n');
    std::fs::write(folder.join("munus.toml"), text).unwrap();
}

/// Ana's send to `agent/bo` under the id `r<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"r{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// Serves the store the settings in `folder` name, which `munus migrate` made: the owner declares
/// `agent`, ana and bo register, and ana sends bo `1`; then it is stopped by `SIGTERM`. Returns
/// the revisions its acts landed at.
fn served(folder: &Path) -> Vec<u64> {
    let mut running = Running::start_in(folder, &["--config", "munus.toml"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &send(1)).unwrap();
    let landed = landed(&running, 3);
    assert!(running.signalled("TERM").is_some(), "{}", running.err());
    landed
}

/// Returns the revisions a start on the settings in `folder` landed ana's take, under an id of its
/// own, and her send `n` at, once it says it is ready; none where it is not. Then stops it.
fn served_again(folder: &Path, n: u32) -> Option<Vec<u64>> {
    let mut after = Running::start_in(folder, &["--config", "munus.toml"]);
    after.ready()?;
    let again = act(&format!(
        r#"{{"id":"r-ana-{n}","act":"take","as":{{"seat":"agent/ana"}},"declared":["agent/ana"]}}"#
    ));
    after.client("ana").act(&dev(), &again).ok()?;
    after.client("ana").act(&dev(), &send(n)).ok()?;
    let landed = landed(&after, 2);
    assert!(after.signalled("TERM").is_some(), "{}", after.err());
    Some(landed)
}

/// What `munus restore` of a copy said, by line: the plan, and each apply after it.
struct Said {
    /// The plan's line, its exit code and its standard error.
    plan: (Value, Option<i32>, String),
    /// Each apply's, in the order asked: with each digest of `digests`, then with the plan's.
    applies: Vec<(Value, Option<i32>, String)>,
}

/// Returns the words of `munus restore --config munus.toml --from <copy>`.
fn restoring(copy: &Path) -> [&str; 5] {
    [
        "restore",
        "--config",
        "munus.toml",
        "--from",
        copy.to_str().unwrap(),
    ]
}

/// Returns what `munus restore --config munus.toml --from <copy> --plan` said in `folder`.
fn planned(folder: &Path, copy: &Path) -> (Value, Option<i32>, String) {
    let mut planning = restoring(copy).to_vec();
    planning.push("--plan");
    munus_in(folder, &planning)
}

/// Returns what `munus restore --config munus.toml --from <copy>` said in `folder` with `--plan`,
/// then with `--apply` and each of `digests`, then with `--apply` and the plan's digest.
fn put_back(folder: &Path, copy: &Path, digests: &[&str]) -> Said {
    let line = restoring(copy);
    let plan = planned(folder, copy);
    let digest = plan.0["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let applies = (digests.iter().copied().chain([digest.as_str()]))
        .map(|named| {
            let mut applying = line.to_vec();
            applying.extend(["--apply", named]);
            munus_in(folder, &applying)
        })
        .collect();
    Said { plan, applies }
}

/// Returns what `munus backup --config munus.toml --to <copy>` said in `folder`: its exit code.
fn backed(folder: &Path, copy: &Path) -> Option<i32> {
    let words = ["backup", "--config", "munus.toml", "--to"];
    let mut words = words.to_vec();
    words.push(copy.to_str().unwrap());
    munus_in(folder, &words).1
}

/// `anchor_unmatched`'s way back: where `store.data` is lost, a start is refused; `munus backup`
/// copies the store, `munus restore` puts the copy back, making the anchor, and the next start
/// serves past every revision issued.
///
/// Scenario: a schema of the test's own, migrated and served: the owner declares `agent`, ana and
/// bo register, and ana sends bo `1`; the server stopped by `SIGTERM`; its `store.data` removed;
/// a start; then `munus backup`, `munus restore --plan` and `--apply` with the plan's digest, each
/// with `--config munus.toml`; then a start, where ana takes her seat again and sends `2`.
///
/// Expected behavior:
/// - the start after the loss is refused `anchor_unmatched`;
/// - the backup exits 0;
/// - the plan exits 0: a restore on `postgres` in the test's schema, no anchor standing, the store
///   standing at the era 0, and a backup offered first;
/// - the apply exits 0, making the anchor;
/// - the start after it serves: ana's take and send land past every revision landed before.
#[test]
fn anchor_unmatched_s_way_back_puts_the_store_back_and_the_next_start_serves_past_it() {
    let database = Database::tests();
    let schema = named("unmatched");
    emptied(&database, &schema);
    let (folder, data) = folders("unmatched");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let before = served(&folder);
    std::fs::remove_dir_all(&data).unwrap();
    let copy = missing(&named("unmatched.copy"));

    let (_, unmatched, _) = refused(&folder);
    let backup = backed(&folder, &copy);
    let said = put_back(&folder, &copy, &[]);
    let after = served_again(&folder, 2);

    assert_eq!(
        unmatched["error"]["reason"],
        json!("anchor_unmatched"),
        "{unmatched}"
    );
    assert_eq!(backup, Some(0));
    let (plan, code, _) = &said.plan;
    assert_eq!(*code, Some(0), "{plan}");
    let restore = &plan["result"]["restore"];
    assert_eq!(
        (
            &restore["storage"],
            &restore["schema"],
            &restore["anchor"]["stands"],
            &restore["store"]["stands"],
            &restore["store"]["era"]
        ),
        (
            &json!("postgres"),
            &json!(schema),
            &json!(false),
            &json!(true),
            &json!("0")
        ),
        "{plan}"
    );
    assert_eq!(
        plan["next_actions"][0]["command"],
        json!("munus backup --help")
    );
    let (apply, code, _) = &said.applies[0];
    assert_eq!(
        (*code, &apply["result"]["restore"]["anchor"]["made"]),
        (Some(0), &json!(true)),
        "{apply}"
    );
    let after = after.unwrap();
    let highest = before.iter().max().copied().unwrap_or_default();
    assert!(
        after.iter().all(|revision| *revision > highest),
        "{before:?} {after:?}"
    );
}

/// A restore under a user and a password file says neither: not in a plan, its digest among it,
/// not in a refusal's details, not in an apply's result, and not on standard error.
///
/// Scenario: a role of the test's own that may log in with a password, owning a schema of its
/// own; settings naming the role in `store.url` and its password's file in `store.password_file`;
/// the schema migrated and served, and backed up; then `munus restore --plan`, `--apply` with a
/// digest of 64 zeros, and `--apply` with the plan's.
///
/// Expected behavior:
/// - the plan and the apply exit 0, and the apply with zeros is refused `restore_moved`;
/// - neither the role's name nor its password is in any of their lines or their standard error.
#[test]
fn a_restore_under_a_user_and_a_password_says_neither() {
    let database = Database::tests();
    let (schema, role) = (named("credited"), named("keeper"));
    let password = ["kept", "word", &std::process::id().to_string()].join("-");
    database.ask(&format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE; DROP ROLE IF EXISTS {role}; \
         CREATE ROLE {role} LOGIN PASSWORD '{password}'; CREATE SCHEMA {schema} AUTHORIZATION {role}"
    ));
    let (folder, data) = folders("credited");
    let url = database.address(&role, "");
    settings(&folder, &data, (&url, &schema, None), "");
    let file = folder.join("password");
    std::fs::write(&file, &password).unwrap();
    added(&folder, &format!("password_file = \"{}\"", file.display()));
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    served(&folder);
    let copy = missing(&named("credited.copy"));
    assert_eq!(backed(&folder, &copy), Some(0));
    let zeros = format!("sha256:{}", "0".repeat(64));

    let said = put_back(&folder, &copy, &[&zeros]);
    database.ask(&format!("DROP SCHEMA {schema} CASCADE; DROP ROLE {role}"));

    let (plan, moved, apply) = (&said.plan, &said.applies[0], &said.applies[1]);
    assert_eq!(
        (plan.1, &moved.0["error"]["reason"], apply.1),
        (Some(0), &json!("restore_moved"), Some(0)),
        "{} {} {}",
        plan.0,
        moved.0,
        apply.0
    );
    for (line, _, err) in [plan, moved, apply] {
        let line = line.to_string();
        for secret in [&role, &password] {
            assert!(!line.contains(secret.as_str()), "{line}");
            assert!(!err.contains(secret.as_str()), "{err}");
        }
    }
}

/// A role that holds every right serving needs but is not the tables' owner plans a restore, and
/// its apply is refused `database_refused`, the store as it stood.
///
/// Scenario: a schema of the test's own, migrated and served by the tests' user, and backed up; a
/// role of the test's own that may log in, granted the schema's use and the rights to read, add,
/// change and remove rows of each of its tables; settings naming that role in
/// `store.migrate_url`; `munus restore --plan`, `--apply` with its digest, then `--plan` again.
///
/// Expected behavior:
/// - the plan exits 0;
/// - the apply exits 1, refused `database_refused`, its cause saying the store was not restored;
/// - the plan after it has the first plan's digest: the store's era and heads did not move.
#[test]
fn a_role_that_is_not_the_tables_owner_is_refused_and_the_store_stands_as_it_stood() {
    let database = Database::tests();
    let (schema, role) = (named("unowned"), named("lodger"));
    emptied(&database, &schema);
    let (folder, data) = folders("unowned");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    served(&folder);
    let copy = missing(&named("unowned.copy"));
    assert_eq!(backed(&folder, &copy), Some(0));
    database.ask(&format!(
        "DROP ROLE IF EXISTS {role}; CREATE ROLE {role} LOGIN; \
         GRANT USAGE ON SCHEMA {schema} TO {role}; \
         GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA {schema} TO {role}; \
         GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA {schema} TO {role}"
    ));
    added(
        &folder,
        &format!("migrate_url = \"{}\"", database.address(&role, "")),
    );

    let said = put_back(&folder, &copy, &[]);
    let again = planned(&folder, &copy);
    database.ask(&format!("DROP OWNED BY {role}; DROP ROLE {role}"));

    let ((plan, planned, _), (apply, applied, _)) = (&said.plan, &said.applies[0]);
    assert_eq!(*planned, Some(0), "{plan}");
    assert_eq!(
        (*applied, &apply["error"]["reason"]),
        (Some(1), &json!("database_refused")),
        "{apply}"
    );
    let cause = apply["error"]["details"]["cause"]
        .as_str()
        .unwrap_or_default();
    assert!(
        cause.starts_with("the store could not be restored"),
        "{cause}"
    );
    assert_eq!(
        again.0["result"]["restore"]["digest"], plan["result"]["restore"]["digest"],
        "{}",
        again.0
    );
}

/// A schema `munus migrate` has not made is refused `schema_unmigrated`; once migrated, empty, its
/// plan says the store stands at the era 0 with no head and offers no backup, and the apply puts
/// the copy back, which the next start serves.
///
/// Scenario: a schema migrated and served, and backed up; another schema, empty; `munus restore
/// --plan` on it; then `munus migrate` there, `--plan`, `--apply` with its digest, and a start,
/// where ana takes her seat again and sends `2`.
///
/// Expected behavior:
/// - the plan on the empty schema exits 1, refused `schema_unmigrated`;
/// - once migrated, the plan exits 0, the store standing at the era `0` with no head and losing
///   nothing, offering its apply line first and no backup;
/// - the apply exits 0, and the start after it serves ana's take and send.
#[test]
fn a_schema_unmigrated_is_refused_and_once_migrated_and_empty_takes_the_copy() {
    let database = Database::tests();
    let (source, schema) = (named("source"), named("emptied"));
    emptied(&database, &source);
    emptied(&database, &schema);
    let url = database.address(&database.user, "");
    let (from, kept) = folders("source");
    settings(&from, &kept, (&url, &source, None), "");
    assert_eq!(migrated(&from, &[]).0, Some(0));
    served(&from);
    let copy = missing(&named("source.copy"));
    assert_eq!(backed(&from, &copy), Some(0));
    let (folder, data) = folders("emptied");
    settings(&folder, &data, (&url, &schema, None), "");

    let unmigrated = planned(&folder, &copy);
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let said = put_back(&folder, &copy, &[]);
    let after = served_again(&folder, 2);

    assert_eq!(
        (unmigrated.1, &unmigrated.0["error"]["reason"]),
        (Some(1), &json!("schema_unmigrated")),
        "{}",
        unmigrated.0
    );
    let (plan, code, _) = &said.plan;
    let restore = &plan["result"]["restore"];
    assert_eq!(
        (*code, &restore["store"], &restore["lost"]),
        (
            Some(0),
            &json!({ "stands": true, "era": "0", "heads": [] }),
            &json!([])
        ),
        "{plan}"
    );
    let first = plan["next_actions"][0]["command"]
        .as_str()
        .unwrap_or_default();
    assert!(
        first.starts_with("munus restore --config munus.toml"),
        "{plan}"
    );
    assert!(!plan.to_string().contains("munus backup --help"), "{plan}");
    assert_eq!(said.applies[0].1, Some(0), "{}", said.applies[0].0);
    assert!(after.is_some());
}
