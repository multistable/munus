// SPDX-License-Identifier: Apache-2.0
//! Two servers on one store on Postgres, each with its A2A edge: a new caller's first sends in
//! flight together, split between the two, each land, whichever server took its seat.

use super::super::running::{RULE, Running, act, dev};
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};
use crate::a2a::GUESTS;
use crate::a2a::sends::{at, burst, landed, landing};

/// A new caller's first sends in flight together, two to each of two servers on one store, each
/// land: none is refused for the seat that a send to the other server took meanwhile.
///
/// Scenario: an empty schema, migrated; two servers of development on it, started together; the
/// owner declares `agent` and `a2a`; two new callers, `p0` and `p1`, one after another, each send
/// four messages at once, answered at once, to an address of its own, `agent/r<n>`: to the first
/// server over JSON-RPC and over HTTP+JSON, and to the second the same.
///
/// Expected behavior:
/// - each of the 8 sends is answered 200, a task, submitted;
/// - each caller's four tasks are four.
#[test]
fn a_new_caller_s_sends_to_two_servers_on_one_store_each_land() {
    let database = Database::tests();
    let schema = named("a2a_burst");
    emptied(&database, &schema);
    let (folder, data) = folders("a2a-burst");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let servers = [(); 2].map(|()| Running::start_in(&folder, &["--config", "munus.toml"]));
    for rule in [RULE, GUESTS] {
        servers[0].client("owner").act(&dev(), &act(rule)).unwrap();
    }
    let edges = servers.each_ref().map(at);

    let answered: Vec<_> = (0..2).map(|n| burst(&[&edges[0], &edges[1]], n)).collect();

    assert_eq!(landed(&answered), landing(2));
}
