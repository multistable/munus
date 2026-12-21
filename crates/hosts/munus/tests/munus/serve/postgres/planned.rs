// SPDX-License-Identifier: Apache-2.0
//! A plan of a send through the built program on Postgres: the journey of `regions/planned.rs` to
//! a hundred and twenty keys, its endings and the restart of `restarted/planned.rs`, on the other
//! store, the journey and the restart with no door. Each hand is an entry, and on Postgres even the
//! restart's two take it past the 4 s a test may take (TEST-027); the endings' door is rung for
//! nothing. The restart's plan has [`RESTARTED`] keys: its claim is the kill's, which the count
//! does not change, and 120 keys take it close to that limit on a slow runner.

use std::path::PathBuf;

use super::super::regions::planned::{as_ended, as_planned, ended_otherwise, planned_and_applied};
use super::super::restarted::planned::{Handed, applied_across_a_kill, applied_once};
use super::super::running::Running;
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// How many keys the plan of the restart names: as many as a door test does at most.
const RESTARTED: usize = 20;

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

/// A plan of 120 keys is made, read and applied by its author alone on Postgres, opening each key
/// its task once.
///
/// Scenario: an empty schema, migrated; a server of development on it, where the runtime takes
/// the keys and opens no door; then the journey [`planned_and_applied`] (§4.7, §5, §6.7; §13, the
/// read `{gated}`).
///
/// Expected behavior:
/// - as on the embedded store, no door rung: the plan read and applied by ana alone, its 120 tasks
///   listed in the plan's order, and a second apply refused as passed.
#[test]
fn a_plan_of_120_keys_is_applied_by_its_author_alone_on_postgres() {
    let folder = migrated_in("planned");
    let start = || Running::start_in(&folder, &["--config", "munus.toml"]);

    let came = planned_and_applied(start);

    assert_eq!(came, as_planned());
}

/// A plan whose expiry passed, and one whose pass fails, each end on Postgres, and their author
/// reads how.
///
/// Scenario: an empty schema, migrated; a server of development on it, whose settings let a bell
/// reach `127.0.0.1`, where the runtime takes the keys and opens a door there that answers each
/// bell `taken`; then [`ended_otherwise`] (§5, §6.7, §8.4; §13, the read `{gated}`).
///
/// Expected behavior:
/// - as on the embedded store: an expired plan told and refused as expired, and a plan whose pass
///   failed read `ended` with `selection_cap`, its door rung for none of its keys.
#[test]
fn a_plan_ends_when_its_expiry_passes_or_its_pass_fails_on_postgres() {
    let folder = migrated_in("ended");

    let came = ended_otherwise(|| Running::start_in(&folder, &["--config", "munus.toml"]));

    assert_eq!(came, as_ended());
}

/// An apply whose answer was lost before a kill is answered at its retries after the start again,
/// the same bytes each time, and opens nothing twice, its store on Postgres.
///
/// Scenario: an empty schema, migrated; the built program in development keeping its store there,
/// where the runtime takes the keys and opens no door; then the restart [`applied_across_a_kill`]
/// of a plan of [`RESTARTED`] keys, the program killed as a crash would end it and started again
/// on the same settings (§5; §8.1, step 2).
///
/// Expected behavior:
/// - before the kill, the plan of 20 keys passed, and each of its 20 tasks waits;
/// - after it, the two retries under the apply's id are answered the same bytes;
/// - the wait on the message lists 20 tasks, each at its key in the plan's order, and `task-21` is
///   nothing; no door is rung.
#[test]
fn an_apply_whose_answer_was_lost_across_a_kill_opens_nothing_twice_on_postgres() {
    let folder = migrated_in("applied");
    let start = || Running::start_in(&folder, &["--config", "munus.toml"]);

    let came = applied_across_a_kill(start, Handed::Never, RESTARTED);

    assert_eq!(came, applied_once(Handed::Never, RESTARTED));
}
