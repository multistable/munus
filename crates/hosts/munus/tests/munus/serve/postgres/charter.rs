// SPDX-License-Identifier: Apache-2.0
//! Two servers started at once on one store on Postgres, with one charter: each comes to listen,
//! and each role of the charter is declared once, by one of them, whichever starts first.

use serde_json::Value;

use super::super::drain::eventually_within;
use super::super::running::{Running, START};
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// The charter: `agent`, matched exactly, its seats its keys, and `runner`, matched by prefix with
/// no scope, each open to any principal.
const ROLES: &str = "[[charter.roles]]\nname = \"agent\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"key\"\neligible = \"any\"\n[[charter.roles]]\nname = \"runner\"\nmatch = \"prefix\"\nlease = \"none\"\nscope = \"none\"\neligible = \"any\"\n";

/// Returns the roles of each `charter.applied` line `running` has written after its ready line.
fn applied(running: &Running) -> Vec<String> {
    let text = running.out_once(|_| true);
    (text.lines().skip(1))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["event"] == "charter.applied")
        .map(|line| line["role"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// Two servers started at once on one store with one charter each come to listen, and each role
/// is declared once: the second start waits on the first's lock on the data directory, then reads
/// the roles standing.
///
/// Scenario: an empty schema, migrated; settings of development on it with the charter of `agent`
/// and `runner`; two starts of `munus serve` on those settings, made together.
///
/// Expected behavior:
/// - each writes its ready line, naming the same charter;
/// - the store's ledger then holds two entries whose ids begin `charter:`, and no more;
/// - one start's `charter.applied` lines come to be `agent` then `runner`, and the other's are
///   none.
#[test]
fn two_starts_at_once_with_one_charter_declare_each_role_once() {
    let database = Database::tests();
    let schema = named("chartered");
    emptied(&database, &schema);
    let (folder, data) = folders("chartered");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), ROLES);
    assert_eq!(migrated(&folder, &[]).0, Some(0));

    let starts = [(); 2].map(|()| Running::start_in(&folder, &["--config", "munus.toml"]));
    let ready = starts.each_ref().map(Running::ready);
    let told = || starts.each_ref().map(applied);
    let written = eventually_within(START, || told().iter().map(Vec::len).sum::<usize>() >= 2);
    let mut said = told();
    said.sort();

    let [first, second] = ready.map(|ready| ready.unwrap_or_default()["charter"].clone());
    assert!(first.is_string() && first == second, "{first} {second}");
    database.ask(&format!(
        "DO $$ BEGIN IF (SELECT count(*) FROM {schema}.entry \
         WHERE convert_from(id, 'UTF8') LIKE 'charter:%') <> 2 \
         THEN RAISE EXCEPTION 'the charter''s entries are not two'; END IF; END $$"
    ));
    assert!(written, "{said:?}");
    assert_eq!(
        said,
        [vec![], vec!["agent".to_owned(), "runner".to_owned()]]
    );
}
