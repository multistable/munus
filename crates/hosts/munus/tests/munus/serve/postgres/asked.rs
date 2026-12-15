// SPDX-License-Identifier: Apache-2.0
//! A question and its reply between two sessions of the built program on Postgres, killed and
//! started again between them: the journey of `restarted/asked.rs`, on the other store.

use super::super::restarted::asked::{one_task, one_task_from_start_to_end};
use super::super::running::Running;
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// A question, its reply and the answer are one task, and the question one message, though the
/// program was killed after the question and started again, its store on Postgres.
///
/// Scenario: an empty schema, migrated; the built program in development keeping its store there,
/// killed and started again, and the journey [`one_task_from_start_to_end`] tells, through the
/// client (§4.3, §5, §8.1, step 2).
///
/// Expected behavior:
/// - as on the embedded store: one question, however often it is sent, one reply, and one task, which
///   the answer ends.
#[test]
fn a_question_and_its_reply_are_one_task_across_a_kill_on_postgres() {
    let database = Database::tests();
    let schema = named("asked");
    emptied(&database, &schema);
    let (folder, data) = folders("asked");
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));

    let read =
        one_task_from_start_to_end(|| Running::start_in(&folder, &["--config", "munus.toml"]));

    assert_eq!(read, one_task());
}
