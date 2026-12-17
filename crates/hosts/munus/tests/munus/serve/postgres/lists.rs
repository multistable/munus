// SPDX-License-Identifier: Apache-2.0
//! A server on Postgres with its A2A edge: a caller lists its tasks at an agent, page by page, each
//! as `GetTask` gives it, from the store's read of the caller's tasks by the start of their ids.

use super::super::running::Running;
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};
use crate::a2a::lists::{as_get_task_gives, listed_through, peopled};

/// A caller lists its own tasks at an agent on Postgres as on the embedded store.
///
/// Scenario: an empty schema, migrated; a server of development on it; the journey of the embedded
/// store's list (`a2a::lists::listed_through`).
///
/// Expected behavior:
/// - as there.
#[test]
fn a_caller_lists_its_tasks_on_postgres() {
    let database = Database::tests();
    let schema = named("a2a_lists");
    emptied(&database, &schema);
    let (folder, data) = folders("a2a-lists");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let server = Running::start_in(&folder, &["--config", "munus.toml"]);
    peopled(&server);

    let (pages, each, cys) = listed_through(&server);

    as_get_task_gives(&pages, &each, &cys);
}
