// SPDX-License-Identifier: Apache-2.0
//! A start on Postgres that records a restore says so once, before its charter's lines, as the
//! store's own table of entries holds the restore.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::{names, send, taken_again, told};
use crate::serve::missing;
use crate::serve::postgres::sql::Database;
use crate::serve::postgres::{emptied, folders, migrated, named, settings};
use crate::serve::running::{Running, dev, registration};

/// The charter of `agent` alone, as a settings file writes it.
const AGENT: &str = "[[charter.roles]]\nname = \"agent\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"key\"\neligible = \"any\"\n";

/// The charter of `agent` and of `runner`, matched by prefix with no scope, as a settings file
/// writes it.
const ROLES: &str = "[[charter.roles]]\nname = \"agent\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"key\"\neligible = \"any\"\n[[charter.roles]]\nname = \"runner\"\nmatch = \"prefix\"\nlease = \"none\"\nscope = \"none\"\neligible = \"any\"\n";

/// Returns what `munus <words>` printed in `folder`, its one line read as JSON, and its exit code.
fn munus_in(folder: &Path, words: &[&str]) -> (Value, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(folder)
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let said = serde_json::from_str(line.trim_end()).unwrap_or_else(|_| json!({ "out": line }));
    (said, output.status.code())
}

/// Returns the exit codes of `munus restore --config munus.toml --from <copy>` in `folder` with
/// `--plan`, then with `--apply` and the plan's digest.
fn put_back(folder: &Path, copy: &Path) -> (Option<i32>, Option<i32>) {
    let line = [
        "restore",
        "--config",
        "munus.toml",
        "--from",
        copy.to_str().unwrap(),
    ];
    let mut planning = line.to_vec();
    planning.push("--plan");
    let (plan, planned) = munus_in(folder, &planning);
    let digest = plan["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut applying = line.to_vec();
    applying.extend(["--apply", &digest]);
    (planned, munus_in(folder, &applying).1)
}

/// Starts `munus serve` on the settings in `folder`.
fn started(folder: &Path) -> Running {
    Running::start_in(folder, &["--config", "munus.toml"])
}

/// Ends `running` by `SIGTERM`.
fn stopped(mut running: Running) {
    assert!(running.signalled("TERM").is_some(), "{}", running.err());
}

/// A start on Postgres that records a restore says so once: after its ready line and before its
/// charter's lines, with the generation and the revision of the restore's own entry and the number
/// of holds it ended, as the store's table of entries holds them; the starts before it, and the
/// start after it, say none.
///
/// Scenario: a schema of the test's own, migrated; settings of development on it with the charter
/// of `agent`; a start where ana and bo take their seats and ana sends bo `1`, stopped by
/// `SIGTERM`; `munus backup`; a start where ana sends `2`; `munus restore` of the copy, `--plan`
/// then `--apply` with its digest. The settings then declare the charter of `agent` and `runner`:
/// a start where ana takes her seat again, and a start after it where ana sends `3`. The schema's
/// table of entries is then asked where its `restore` entry stands and how many `end` entries
/// share its generation.
///
/// Expected behavior:
/// - the backup, the plan and the apply exit 0;
/// - the two starts before the restore, and the start after the one that records it, tell
///   `server.ready` and no `restore.recorded`;
/// - the start after the restore tells `server.ready`, `restore.recorded` and `charter.applied`
///   of `runner`, in that order;
/// - its line's `space` is `dev` and its `ended` is not `0`; the table holds one `restore` entry,
///   at the line's generation and revision, and as many `end` entries in that generation as the
///   line's `ended`.
#[test]
fn a_start_on_postgres_that_records_a_restore_says_so_once_before_its_charter_s_lines() {
    let database = Database::tests();
    let schema = named("recorded");
    emptied(&database, &schema);
    let (folder, data) = folders("recorded");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), AGENT);
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let copy = missing(&named("recorded.copy"));

    let first = started(&folder);
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    first.client("ana").act(&dev(), &send(1)).unwrap();
    let mut before = vec![told(&first)];
    stopped(first);
    let words = ["backup", "--config", "munus.toml", "--to"];
    let (_, backed) = munus_in(&folder, &[&words[..], &[copy.to_str().unwrap()]].concat());
    let second = started(&folder);
    second.client("ana").act(&dev(), &send(2)).unwrap();
    before.push(told(&second));
    stopped(second);
    let restored = put_back(&folder, &copy);

    settings(&folder, &data, (&url, &schema, None), ROLES);
    let third = started(&folder);
    let taken = third.client("ana").act(&dev(), &taken_again(4));
    let recording = told(&third);
    stopped(third);
    let fourth = started(&folder);
    fourth.client("ana").act(&dev(), &send(3)).unwrap();
    let after = told(&fourth);
    stopped(fourth);

    assert_eq!((backed, restored), (Some(0), (Some(0), Some(0))));
    assert!(taken.is_ok(), "{taken:?}");
    for lines in before.iter().chain([&after]) {
        assert_eq!(names(lines).first(), Some(&"server.ready"), "{lines:?}");
        assert!(!names(lines).contains(&"restore.recorded"), "{lines:?}");
    }
    assert_eq!(
        names(&recording),
        ["server.ready", "restore.recorded", "charter.applied"],
        "{recording:?}"
    );
    assert_eq!(recording[2]["role"], json!("runner"), "{recording:?}");
    let line = &recording[1];
    assert_eq!((&line["space"], &line["level"]), (&json!("dev"), &json!("info")));
    let number = |field: &str| -> i64 { line[field].as_str().unwrap().parse().unwrap() };
    let (generation, revision, ended) = (number("generation"), number("revision"), number("ended"));
    assert_ne!(ended, 0, "{line}");
    database.ask(&format!(
        "DO $$ BEGIN \
         IF (SELECT count(*) FROM {schema}.entry WHERE convert_from(id, 'UTF8') LIKE 'restore:%' \
         AND generation = {generation} AND revision = {revision}) <> 1 \
         OR (SELECT count(*) FROM {schema}.entry WHERE convert_from(id, 'UTF8') LIKE 'restore:%') <> 1 \
         THEN RAISE EXCEPTION 'the restore''s entry is not where its line says'; END IF; \
         IF (SELECT count(*) FROM {schema}.entry WHERE convert_from(id, 'UTF8') LIKE 'end:%' \
         AND generation = {generation}) <> {ended} \
         THEN RAISE EXCEPTION 'the restore''s ends are not as many as its line says'; END IF; \
         END $$"
    ));
}
