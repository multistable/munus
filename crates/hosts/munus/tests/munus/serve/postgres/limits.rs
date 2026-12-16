// SPDX-License-Identifier: Apache-2.0
//! The largest values every store keeps, on Postgres: a start with a length and a window of
//! `999999999d` stands, and its space computes with them at a send.

use client::Class;
use wire::{Open, Reason};

use super::super::running::Running;
use super::super::started::limits::two_sends;
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// At the largest length and window every store keeps, a start on Postgres stands and its space
/// computes with them.
///
/// Scenario: an empty schema, migrated; settings of development on it whose repeats guard's
/// window and limit for a pair's are `999999999d`, the limit for a pair 1; a start; the owner
/// declares `agent`, ana and bo register, and ana sends bo two messages.
///
/// Expected behavior:
/// - the first message lands;
/// - the second is refused 409 `pair`: the window is kept and read at the send.
#[test]
fn the_largest_length_is_kept_and_computed_on_postgres() {
    let database = Database::tests();
    let schema = named("largest");
    emptied(&database, &schema);
    let (folder, data) = folders("largest");
    let url = database.address(&database.user, "");
    let limits =
        "[charter.limits]\nrepeats = \"999999999d\"\n\"limit for a pair\" = \"1/999999999d\"\n";
    settings(&folder, &data, (&url, &schema, None), limits);
    assert_eq!(migrated(&folder, &[]).0, Some(0));

    let running = Running::start_in(&folder, &["--config", "munus.toml"]);
    running.ready().unwrap();
    let sent = two_sends(&running);

    assert!(sent[0].is_ok(), "{:?}", sent[0]);
    match sent[1].clone().map_err(|failure| failure.class().clone()) {
        Err(Class::Refused(problem)) => assert_eq!(
            (problem.status(), problem.refusal().reason().clone()),
            (409, Open::Known(Reason::Pair))
        ),
        other => panic!("{other:?}"),
    }
}
