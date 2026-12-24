// SPDX-License-Identifier: Apache-2.0
//! Where an address names its database: its first host and that host's port, and the database,
//! from its head or its keys, decoded; never its user, and nothing it leaves to the driver.

use super::Place;
use crate::read;

/// Returns the place that `address` names, which reads.
fn placed(address: &str) -> Place {
    read(address).map_or_else(|_| Place::default(), |address| address.place())
}

/// Returns a place of `host`, `port` and `database`, each named.
fn named(host: &str, port: Option<&str>, database: &str) -> Place {
    Place {
        host: Some(host.to_owned()),
        port: port.map(str::to_owned),
        database: Some(database.to_owned()),
    }
}

/// A URI's head names the place: its first host, after the user's part, that host's port, and its
/// path, decoded.
///
/// Scenario: a URI of two hosts, the first with a port; one of one host and no port; one of a
/// bracketed IPv6 host with a port; and one whose database's name is encoded.
///
/// Expected behavior:
/// - the first host and its own port are the place's, and the second host's are not;
/// - a host with no port gives no port, the user's name nowhere;
/// - an IPv6 host is named without its brackets, its port after them;
/// - the database is decoded from `%XX`.
#[test]
fn a_uri_names_its_first_host_that_hosts_port_and_its_database() {
    assert_eq!(
        placed("postgresql://munus@one.example:5433,two.example:5434/kept"),
        named("one.example", Some("5433"), "kept")
    );
    assert_eq!(
        placed("postgres://munus@db.example/kept"),
        named("db.example", None, "kept")
    );
    assert_eq!(
        placed("postgresql://munus@[::1]:5433/kept"),
        named("::1", Some("5433"), "kept")
    );
    assert_eq!(
        placed("postgresql://db.example/kept%20store"),
        named("db.example", None, "kept store")
    );
}

/// What a URI's head leaves out, its keys may name: the host, the port and the database, the first
/// of each list.
///
/// Scenario: a URI whose head names no host and whose query names a socket's directory, encoded,
/// and two ports; and an address of `key=value` pairs naming two hosts, a port and a database.
///
/// Expected behavior:
/// - the query's host, decoded, and its first port are the place's, and the head's database;
/// - the pairs' first host, their port and their `dbname` are the place's.
#[test]
fn the_keys_name_what_the_head_leaves_out() {
    assert_eq!(
        placed("postgresql:///kept?host=%2Fvar%2Frun%2Fpostgresql&port=5433,5434"),
        named("/var/run/postgresql", Some("5433"), "kept")
    );
    assert_eq!(
        placed("host=one.example,two.example port=5433 dbname=kept user=munus"),
        named("one.example", Some("5433"), "kept")
    );
}

/// A host named only by its address is named by it, and what an address leaves to the driver is
/// none: never the user's name, which the driver takes for the database.
///
/// Scenario: pairs naming `hostaddr` and a database, no `host`; a URI naming a user and a host and
/// no database; and a URI naming nothing after its scheme.
///
/// Expected behavior:
/// - `hostaddr` is the host where no `host` is named;
/// - a URI with no path names no database and no port, and its user is in no part;
/// - a bare URI names no part.
#[test]
fn what_an_address_leaves_to_the_driver_is_none() {
    assert_eq!(
        placed("hostaddr=192.0.2.7 dbname=kept"),
        named("192.0.2.7", None, "kept")
    );
    assert_eq!(
        placed("postgresql://munus@db.example"),
        Place {
            host: Some("db.example".to_owned()),
            port: None,
            database: None,
        }
    );
    assert_eq!(placed("postgresql://"), Place::default());
}
