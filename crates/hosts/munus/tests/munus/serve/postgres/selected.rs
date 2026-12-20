// SPDX-License-Identifier: Apache-2.0
//! A send to a selection of fifty seats through the built program on Postgres: one act, admitted
//! whole, its message and a task for each seat committed in one step.

use wire::{FactKind, Open};

use super::super::running::{RULE, Running, act, dev, registration};
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// How many seats the selection holds.
const SEATS: usize = 50;

/// The owner's limit that lets one send reach fifty seats: `burst` and `rate` count each seat of a
/// selection once (§6.7).
const LIMIT: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":[["limit",[["burst","50/1m"],["rate","100/1h"]]]]}"#;

/// The send of `status?` by ana to the fifty seats `agent/k00` to `agent/k49`, in that order, as
/// the wire writes it.
fn to_fifty() -> String {
    let seats: Vec<String> = (0..SEATS).map(|n| format!(r#""agent/k{n:02}""#)).collect();
    format!(
        r#"{{"id":"a1","act":"send","as":{{"seat":"agent/ana"}},"declared":[[{}],["turn","none"]],"content":"status?"}}"#,
        seats.join(",")
    )
}

/// A send to a selection of fifty seats is admitted whole on Postgres.
///
/// Scenario: an empty schema, migrated; a server of development on it; the owner declares `agent`,
/// whose seats are keys, and raises `burst` to fifty a minute; ana registers at `agent/ana`, then
/// sends `status?` to the fifty seats `agent/k00` to `agent/k49`, none of them held, in one act of
/// the list form (§4.7).
///
/// Expected behavior:
/// - the send lands: its receipt carries no outcome and opens a task for each of the fifty seats,
///   `task-1` to `task-50`, in the send's order.
#[test]
fn a_send_to_fifty_seats_is_admitted_whole_on_postgres() {
    let database = Database::tests();
    let schema = named("selected");
    emptied(&database, &schema);
    let (folder, data) = folders("selected");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let server = Running::start_in(&folder, &["--config", "munus.toml"]);
    let owner = server.client("owner");
    owner.act(&dev(), &act(RULE)).unwrap();
    owner.act(&dev(), &act(LIMIT)).unwrap();
    let ana = server.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();

    let receipt = ana.act(&dev(), &act(&to_fifty())).unwrap();

    let opened: Vec<_> = (receipt.opened.iter())
        .map(|opened| (&opened.kind, opened.fact.as_str()))
        .collect();
    let tasks: Vec<String> = (1..=SEATS).map(|n| format!("task-{n}")).collect();
    let named: Vec<_> = (tasks.iter())
        .map(|task| (&Open::Known(FactKind::Task), task.as_str()))
        .collect();
    assert_eq!(receipt.outcome, None);
    assert_eq!(opened, named);
}
