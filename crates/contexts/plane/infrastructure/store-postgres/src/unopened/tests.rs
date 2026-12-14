// SPDX-License-Identifier: Apache-2.0
//! The settings a connection is held to, read back, and the words of each refusal.

use std::time::Duration;

use store::Error;

use super::{Settings, Unopened, settled};

/// Returns the settings of a server the store opens on: PostgreSQL 16.0, every commit flushed.
fn sound() -> Settings {
    Settings {
        server: 160_000,
        fsync: "on".to_owned(),
        synchronous_commit: "on".to_owned(),
        full_page_writes: "on".to_owned(),
    }
}

/// A connection is opened only where every setting a commit's durability rests on is read back
/// as the store needs it.
///
/// Scenario: the settings a connection answers, as the store reads them back at every opening:
/// those of PostgreSQL 16.0 with every commit flushed, then each changed alone: the server at
/// 15.4 and at 17.0; `fsync` off; `synchronous_commit` at each of its five levels; and
/// `full_page_writes` off.
///
/// Expected behavior:
/// - the sound settings, a later server, and `synchronous_commit` at `on`, `remote_apply`,
///   `remote_write` and `local` are each taken;
/// - the server at 15.4 is refused as `Server`, with the number it answered;
/// - `fsync` off is refused as `Fsync`, `synchronous_commit` off as `SynchronousCommit` and
///   `full_page_writes` off as `FullPageWrites`, each with the value it answered.
#[test]
fn a_connection_is_opened_only_where_every_setting_is_read_back_as_the_store_needs_it() {
    let with = |change: fn(&mut Settings)| {
        let mut settings = sound();
        change(&mut settings);
        settled(settings)
    };
    let taken = [
        settled(sound()),
        with(|settings| settings.server = 170_000),
        with(|settings| settings.synchronous_commit = "remote_apply".to_owned()),
        with(|settings| settings.synchronous_commit = "remote_write".to_owned()),
        with(|settings| settings.synchronous_commit = "local".to_owned()),
    ];

    let refused = [
        with(|settings| settings.server = 150_004),
        with(|settings| settings.fsync = "off".to_owned()),
        with(|settings| settings.synchronous_commit = "off".to_owned()),
        with(|settings| settings.full_page_writes = "off".to_owned()),
    ];

    assert_eq!(taken, [Ok(()), Ok(()), Ok(()), Ok(()), Ok(())]);
    assert_eq!(
        refused,
        [
            Err(Unopened::Server { found: 150_004 }),
            Err(Unopened::Fsync {
                found: "off".to_owned()
            }),
            Err(Unopened::SynchronousCommit {
                found: "off".to_owned()
            }),
            Err(Unopened::FullPageWrites {
                found: "off".to_owned()
            }),
        ]
    );
}

/// The settings are held in their order, the server's version first.
///
/// Scenario: a connection that answers every setting wrong at once: PostgreSQL 15.4, `fsync`,
/// `synchronous_commit` and `full_page_writes` each off; then the same with the version right.
///
/// Expected behavior:
/// - the first is refused for the server's version alone;
/// - the second for `fsync`, the next in the order.
#[test]
fn the_settings_are_held_in_their_order_the_server_s_version_first() {
    let wrong = |server| Settings {
        server,
        fsync: "off".to_owned(),
        synchronous_commit: "off".to_owned(),
        full_page_writes: "off".to_owned(),
    };

    let answered = [settled(wrong(150_004)), settled(wrong(160_000))];

    assert_eq!(
        answered,
        [
            Err(Unopened::Server { found: 150_004 }),
            Err(Unopened::Fsync {
                found: "off".to_owned()
            })
        ]
    );
}

/// Each refusal says what the opening found and what the store needs, and maps to the port's
/// code.
///
/// Scenario: each member of `Unopened` but the store's own answer, written as its words and
/// turned into the port's error.
///
/// Expected behavior:
/// - each member's words name what was found and what the store needs;
/// - a schema that holds no store, and one at another version, are `unreadable`;
/// - every other member is `unavailable`, a migration that waited past its bound on another's lock
///   among them, and the store's own answer is itself.
#[test]
fn each_refusal_says_what_the_opening_found_and_what_the_store_needs() {
    let members = [
        Unopened::Runtime,
        Unopened::Server { found: 150_004 },
        Unopened::Fsync {
            found: "off".to_owned(),
        },
        Unopened::SynchronousCommit {
            found: "off".to_owned(),
        },
        Unopened::FullPageWrites {
            found: "off".to_owned(),
        },
        Unopened::Missing {
            schema: "s".to_owned(),
        },
        Unopened::Holds {
            schema: "s".to_owned(),
            found: "the relation `t`".to_owned(),
        },
        Unopened::Unmade {
            schema: "s".to_owned(),
        },
        Unopened::Version { holds: 1, reads: 2 },
        Unopened::Locked {
            schema: "s".to_owned(),
            waited: Duration::from_millis(1_500),
        },
        Unopened::Store(Error::Unavailable),
    ];

    let said: Vec<String> = members.iter().map(ToString::to_string).collect();
    let codes: Vec<Error> = members.into_iter().map(Error::from).collect();

    assert_eq!(
        said,
        [
            "the store was opened outside a Tokio runtime, and it runs each connection on the \
             runtime it is opened in",
            "the server answers `server_version_num` as `150004`, and the store needs PostgreSQL \
             16 or later, `160000` or more",
            "the server answers `fsync` as `off`, and the store needs `on`, so that what a commit \
             wrote is flushed",
            "the server answers `synchronous_commit` as `off`, and the store needs a commit \
             flushed before it is answered: `on`, `remote_apply`, `remote_write` or `local`",
            "the server answers `full_page_writes` as `off`, and the store needs `on`, so that a \
             page a power cut tears is written again whole",
            "the database holds no schema `s`, and the store is kept in a schema it is given, \
             which it never makes",
            "the schema `s` holds the relation `t`, which is not the store's, and the store is \
             made only in a schema that holds nothing",
            "the schema `s` holds no store yet, which a migration makes there",
            "the schema holds the store's tables at version 1, and the store reads version 2",
            "another migration of the schema `s` holds its lock; this one waited 1.5 seconds for \
             it and changed nothing: run it again once that one ends, and a killed migration's \
             lock is let go when the statement it had in flight ends",
            "the store or the anchor could not be reached, did not answer, or was busy",
        ]
    );
    assert_eq!(
        codes,
        [
            Error::Unavailable,
            Error::Unavailable,
            Error::Unavailable,
            Error::Unavailable,
            Error::Unavailable,
            Error::Unavailable,
            Error::Unavailable,
            Error::Unreadable,
            Error::Unreadable,
            Error::Unavailable,
            Error::Unavailable,
        ]
    );
}
