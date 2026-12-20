// SPDX-License-Identifier: Apache-2.0
//! A plan of a send to a hundred and twenty keys behind one door, through the built program on
//! Postgres: the journey of `regions/planned.rs`, and the restart of `restarted/planned.rs`, with
//! its door, on the other store.

use std::path::PathBuf;

use super::super::regions::planned::{as_planned, planned_and_applied};
use super::super::restarted::planned::{Handed, applied_across_a_kill, applied_once};
use super::super::running::Running;
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// Returns the folder of settings that keep a store in a schema of the test's own, `word`'s,
/// emptied and migrated in the tests' database.
fn migrated_in(word: &str) -> PathBuf {
    let database = Database::tests();
    let schema = named(word);
    emptied(&database, &schema);
    let (folder, data) = folders(word);
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    folder
}

/// A plan of 120 keys behind one door is made, read and applied by its author alone on Postgres,
/// handing each key its task once; a plan whose expiry passed, or whose pass fails, ends, as its
/// author reads.
///
/// Scenario: an empty schema, migrated; a server of development on it, whose settings let a bell
/// reach `127.0.0.1`, and a door there that answers each bell `taken`; then the journey
/// [`planned_and_applied`] (§4.7, §5, §6.7, §8.4; §13, the read `{gated}`).
///
/// Expected behavior:
/// - as on the embedded store: the plan read and applied by ana alone, each key handed once and
///   listed in the plan's order, a second apply refused as passed, an expired plan told and
///   refused as expired, and a plan whose pass failed read `ended` with `selection_cap`.
#[test]
fn a_plan_of_120_keys_is_applied_by_its_author_alone_on_postgres() {
    let folder = migrated_in("planned");

    let came = planned_and_applied(|| Running::start_in(&folder, &["--config", "munus.toml"]));

    assert_eq!(came, as_planned());
}

/// An apply whose answer was lost before a kill is answered at its retries after the start again,
/// the same bytes each time, and opens and hands nothing twice, its store on Postgres.
///
/// Scenario: an empty schema, migrated; the built program in development keeping its store there,
/// with a door on `127.0.0.1` that answers each bell `taken`; then the restart
/// [`applied_across_a_kill`], the program killed as a crash would end it and started again on the
/// same settings (§5; §8.1, step 2; §8.4).
///
/// Expected behavior:
/// - before the kill, the plan passed, the door was rung 120 times, and each task was taken;
/// - after it, the two retries under the apply's id are answered the same bytes;
/// - the wait on the message lists 120 tasks, each at its key in the plan's order; `task-121` is
///   nothing; and the door is rung no more.
#[test]
fn an_apply_whose_answer_was_lost_across_a_kill_opens_and_hands_nothing_twice_on_postgres() {
    let folder = migrated_in("applied");

    let came = applied_across_a_kill(
        || Running::start_in(&folder, &["--config", "munus.toml"]),
        Handed::ByDoor,
    );

    assert_eq!(came, applied_once(Handed::ByDoor));
}
