// SPDX-License-Identifier: Apache-2.0
//! The crate's one error: what stopped the program before it had an output to print.
//!
//! A refusal is data: an [`Output`](wire::Output) that carries it is printed
//! like any other. An error means the program could not make that output: a
//! fault of the program, which no reason of the registry names, answered
//! `internal_error`; or a state that a start of `serve` met in its port, its
//! data directory or its store, answered with that reason ([`Error::refusal`]).
//! Either way its own text is noted on standard error, and the program exits
//! with the class `1`.

use std::fmt;

use wire::Refusal;

mod ahead;
mod behind;
mod charter;
mod database;
mod uncopied;
mod unkept;
mod unrestored;
mod unstarted;

pub use ahead::{Ahead, AheadOf};
pub use behind::Behind;
pub use charter::{Uncharted, Unlimited};
pub use database::Database;
pub use uncopied::Uncopied;
pub use unkept::Unkept;
pub(crate) use unkept::{LOCK, TOKEN};
pub use unrestored::Unrestored;
pub use unstarted::Unstarted;
use unstarted::taken;

/// What stopped the program before it had an output to print.
///
/// Each member is a condition, and its message names no value.
///
/// # Examples
///
/// ```
/// assert_eq!(
///     munus_cli::Error::Ended.to_string(),
///     "a leaf's thread ended without giving what it ran to",
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A text or a line that the program made is one that the wire refuses.
    Wire(wire::Error),
    /// A value did not become JSON, or the JSON did not become a value.
    Json,
    /// No thread could be started to run a leaf.
    Thread,
    /// A leaf's thread ended without giving what it ran to.
    Ended,
    /// A stream could not be written.
    Write,
    /// The system gave no random bytes: for a development token, a draft's name, a turn's nonce
    /// or an act's id.
    Random,
    /// A development token could not be kept in its data directory, or reused from it, for
    /// what the directory holds: a state that stays until it is changed, refused as
    /// `data_unusable`, or `volume_full` where it has no room, and the message says the change.
    Kept(Unkept),
    /// The empty file that a start locks where calls are known by issuers' tokens could not be
    /// kept in the data directory, or locked there: refused as [`Error::Kept`] is, its message
    /// naming that file.
    Locked(Unkept),
    /// A development server did not come to listen, for what its start met: refused with the
    /// reason of its port, its data directory or its store, or a fault of the program where no
    /// change of the line clears it; the message says what it met.
    Unstarted(Unstarted),
    /// A migration of a store on Postgres was asked in a world that holds no composition of the
    /// program's to migrate it: a test's, or the tree's own.
    Unmigrated,
    /// `munus backup` wrote no copy, for what the copy's path or the store held, as the message
    /// says; or it was asked in a world that holds no composition of the program's to copy the
    /// store, none: a test's, or the tree's own.
    Uncopied(Option<Uncopied>),
    /// `munus restore` put back no copy, for what the copy, the store or its anchor held, as the
    /// message says; or it was asked in a world that holds no composition of the program's to put
    /// a copy back, none: a test's, or the tree's own.
    Unrestored(Option<Unrestored>),
    /// A store on Postgres refused a start or a migration, for what the store found in its
    /// database, which the message says in the store's words.
    Database(Database),
    /// A store that a later release wrote, refused `store_ahead` wherever it is opened.
    Ahead(Ahead),
    /// A store and its anchor out of step at a start, refused `anchor_behind` or `era_behind`.
    Behind(Behind),
    /// A role of the start's `charter.roles` could not be made to stand, as the message says.
    Charter(Uncharted),
    /// A line of the start's `charter.limits` could not be made to stand, as the message says.
    Limit(Unlimited),
    /// The identity seam's adapter that the start names could not be made: the adapter's words,
    /// which name the issuer and why. The settings' check refuses every issuer that the adapter
    /// would, so what is left is a fault, as a client that could not be made.
    Unidentified(String),
    /// A development server's log was not read: once the server stopped, what the log still
    /// held, `server.stopped` among it, was not written within its bound.
    Unread,
    /// A session's state could not be found, read or written: the state directory, its file or
    /// its lock, or a working directory whose name is a key.
    Session,
    /// The plane answered an act in a form the leaf does not read: a receipt with no fact, or a
    /// call the client could not make.
    Plane,
    /// A front that is refused, at its start or while it ran, as this refusal says: `agent_unfit`,
    /// `invalid_value` of a state file it cannot keep, or a refusal of its session's.
    Unfronted(Box<wire::Refusal>),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(error) => write!(
                formatter,
                "a text or a line that the program made is one that the wire refuses: {error}"
            ),
            Self::Json => formatter
                .write_str("a value did not become JSON, or the JSON did not become a value"),
            Self::Thread => formatter.write_str("no thread could be started to run a leaf"),
            Self::Ended => {
                formatter.write_str("a leaf's thread ended without giving what it ran to")
            }
            Self::Write => formatter.write_str("a stream could not be written"),
            Self::Random => formatter.write_str("the system gave no random bytes"),
            Self::Kept(why) => formatter.write_str(&why.of(TOKEN)),
            Self::Locked(why) => formatter.write_str(&why.of(LOCK)),
            Self::Unstarted(why) => write!(formatter, "{why}"),
            Self::Database(why) => write!(formatter, "{why}"),
            Self::Ahead(ahead) => write!(formatter, "{ahead}"),
            Self::Behind(behind) => write!(formatter, "{behind}"),
            Self::Charter(why) => write!(formatter, "{why}"),
            Self::Limit(why) => write!(formatter, "{why}"),
            Self::Uncopied(Some(why)) => write!(formatter, "{why}"),
            Self::Uncopied(None) => formatter.write_str(
                "a store was to be copied in a world that holds no composition of the program's to copy it",
            ),
            Self::Unrestored(Some(why)) => write!(formatter, "{why}"),
            Self::Unrestored(None) => formatter.write_str(
                "a copy was to be put back in a world that holds no composition of the program's to put it back",
            ),
            Self::Unmigrated => formatter.write_str(
                "a store on Postgres was to be migrated in a world that holds no composition of the program's to migrate it",
            ),
            Self::Unidentified(why) => write!(
                formatter,
                "the adapter of the issuers that `identity.issuers` names could not be made: {why}"
            ),
            Self::Unread => formatter.write_str(
                "the server's log was not read, so what it held when the server stopped was not written",
            ),
            Self::Session => formatter.write_str(
                "the session's state directory, its file or its lock could not be found, read or written",
            ),
            Self::Plane => {
                formatter.write_str("the plane answered an act in a form that the leaf does not read")
            }
            Self::Unfronted(refusal) => {
                let message = refusal.message().to_string();
                formatter.write_str(message.trim_end_matches('.'))
            }
        }
    }
}

impl Error {
    /// Returns the refusal of a start of `serve` that met this: `port_taken` where another program
    /// listens at its port or at A2A's, naming the port's setting; `data_unusable` where its data directory keeps no token or no lock, or its
    /// store keeps a time ahead of the system's clock that it is started on; `volume_full` where the directory's
    /// volume has no room for its token, its store or its anchor; `store_unopened` where the store or the anchor there could not be
    /// opened, or the space made; of a backup that wrote no copy, as [`Uncopied`] says; and of a
    /// restore that put back none, as [`Unrestored`] says. None
    /// for a fault of the program, which is answered
    /// `internal_error`: a bind that the system refuses whatever the port among them.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_cli::{Error, Unkept, Unstarted};
    ///
    /// let taken = Error::Unstarted(Unstarted::Taken).refusal().ok_or("a refusal")?;
    /// assert_eq!(taken.reason(), &wire::Open::Known(wire::Reason::PortTaken));
    /// assert!(Error::Kept(Unkept::Shared).refusal().is_some());
    /// assert_eq!(Error::Write.refusal(), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusal(self) -> Option<Refusal> {
        match self {
            Self::Unstarted(Unstarted::Taken) => Some(taken("listen.port")),
            Self::Unstarted(Unstarted::TakenA2a) => Some(taken("a2a.port")),
            Self::Kept(Unkept::Full)
            | Self::Locked(Unkept::Full)
            | Self::Unstarted(Unstarted::Full) => Some(Refusal::volume_full()),
            Self::Kept(
                Unkept::NotADirectory
                | Unkept::Failed
                | Unkept::Shared
                | Unkept::Foreign
                | Unkept::Link
                | Unkept::Unusual
                | Unkept::Planted
                | Unkept::Exposed
                | Unkept::Unreadable
                | Unkept::Spoilt
                | Unkept::Taken,
            )
            | Self::Locked(
                Unkept::NotADirectory
                | Unkept::Failed
                | Unkept::Shared
                | Unkept::Foreign
                | Unkept::Link
                | Unkept::Unusual
                | Unkept::Planted
                | Unkept::Exposed
                | Unkept::Unreadable
                | Unkept::Spoilt
                | Unkept::Taken,
            )
            | Self::Unstarted(Unstarted::Ahead) => Some(Refusal::data_unusable()),
            Self::Unstarted(Unstarted::Unopened | Unstarted::Unmade | Unstarted::Version) => {
                Some(Refusal::store_unopened())
            }
            Self::Database(why) => why.refusal(),
            Self::Uncopied(why) => why.and_then(Uncopied::refusal),
            Self::Unrestored(why) => why.and_then(Unrestored::refusal),
            Self::Unfronted(refusal) => Some(*refusal),
            Self::Ahead(ahead) => ahead.refusal().ok(),
            Self::Behind(behind) => behind.refusal().ok(),
            Self::Charter(why) => why.refusal(),
            Self::Limit(why) => why.refusal(),
            Self::Unstarted(Unstarted::Unbound | Unstarted::Unrun | Unstarted::Untrusting)
            | Self::Unidentified(_)
            | Self::Unmigrated
            | Self::Wire(_)
            | Self::Json
            | Self::Thread
            | Self::Ended
            | Self::Write
            | Self::Random
            | Self::Unread
            | Self::Session
            | Self::Plane => None,
        }
    }
}

impl std::error::Error for Error {}

impl From<wire::Error> for Error {
    fn from(error: wire::Error) -> Self {
        Self::Wire(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Json
    }
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Write
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Unkept, Unstarted};

    /// Returns the name of the reason that `error` is refused with, none for a fault.
    fn refused(error: Error) -> Option<&'static str> {
        error.refusal().and_then(|refusal| match refusal.reason() {
            wire::Open::Known(reason) => Some(reason.name()),
            wire::Open::Unknown(_) => None,
        })
    }

    /// Each failure of a start is refused with the reason of the one move that clears it, and
    /// one that no change of the line clears is a fault of the program.
    ///
    /// Scenario: every way a start does not come to listen, `Unstarted`'s, and every way a data
    /// directory keeps no token or no lock, `Unkept`'s, each as the error it is; then a fault of the program,
    /// a stream not written.
    ///
    /// Expected behavior:
    /// - a port another program holds is `port_taken`; a bind the system refuses otherwise, a
    ///   runtime not started, and certificate roots not read, are faults, which `internal_error`
    ///   answers;
    /// - a store or an anchor not opened, one at another version, and a space not made, are
    ///   `store_unopened`, and a volume with no room for them is `volume_full`;
    /// - a kept time ahead of the clock is `data_unusable`;
    /// - a full volume is `volume_full`, and every other state of the directory, its token or its
    ///   lock is `data_unusable`;
    /// - a stream not written is a fault.
    #[test]
    fn each_failure_of_a_start_is_refused_with_the_reason_of_the_move_that_clears_it() {
        let started: Vec<Option<&str>> = [
            Unstarted::Taken,
            Unstarted::TakenA2a,
            Unstarted::Unbound,
            Unstarted::Unopened,
            Unstarted::Unmade,
            Unstarted::Full,
            Unstarted::Version,
            Unstarted::Ahead,
            Unstarted::Unrun,
            Unstarted::Untrusting,
        ]
        .map(|why| refused(Error::Unstarted(why)))
        .into();
        let ways = [
            Unkept::NotADirectory,
            Unkept::Failed,
            Unkept::Full,
            Unkept::Shared,
            Unkept::Foreign,
            Unkept::Link,
            Unkept::Unusual,
            Unkept::Planted,
            Unkept::Exposed,
            Unkept::Unreadable,
            Unkept::Spoilt,
            Unkept::Taken,
        ];
        let kept: Vec<Option<&str>> = ways.map(|why| refused(Error::Kept(why))).into();
        let locked: Vec<Option<&str>> = ways.map(|why| refused(Error::Locked(why))).into();

        assert_eq!(
            started,
            [
                Some("port_taken"),
                Some("port_taken"),
                None,
                Some("store_unopened"),
                Some("store_unopened"),
                Some("volume_full"),
                Some("store_unopened"),
                Some("data_unusable"),
                None,
                None
            ]
        );
        let unusable = Some("data_unusable");
        assert_eq!(
            kept,
            [
                unusable,
                unusable,
                Some("volume_full"),
                unusable,
                unusable,
                unusable,
                unusable,
                unusable,
                unusable,
                unusable,
                unusable,
                unusable
            ]
        );
        assert_eq!(locked, kept);
        assert_eq!(refused(Error::Write), None);
    }

    /// Each refusal of a store on Postgres is refused with its own reason, which names what the
    /// store found, and a migration asked in a world with no composition is a fault.
    ///
    /// Scenario: a server the store cannot trust; a schema with no store, and one at version 5,
    /// where the program reads 6; a database that refuses; an anchor that holds nothing of a space
    /// its store has served; a migration that waited a second and a half for another's lock; and a
    /// migration with no composition.
    ///
    /// Expected behavior:
    /// - the first is `store_untrusted`, its `cause` the store's words;
    /// - the next two are `schema_unmigrated`, holding `none` and `5`, reading `6`, their notes
    ///   naming `munus migrate`;
    /// - the database's refusal is `database_refused`, its `cause` the store's words;
    /// - the anchor's is `anchor_unmatched`, naming the space and the data directory;
    /// - the locked migration's is `schema_locked`, naming the schema and `1.5` seconds, its words
    ///   that it changed nothing and is run again once the other ends;
    /// - the migration with no composition is a fault.
    #[test]
    fn each_refusal_of_a_store_on_postgres_has_its_own_reason_and_says_what_was_found() {
        use super::Database;
        let details = |error: Error| {
            let refusal = error.refusal().unwrap();
            (
                refusal.reason().clone(),
                serde_json::to_value(refusal.details()).unwrap(),
            )
        };
        let unmigrated = |holds| Error::Database(Database::Unmigrated { holds, reads: 6 });
        let locked = Error::Database(Database::Locked {
            schema: "munus".to_owned(),
            waited: std::time::Duration::from_millis(1_500),
        });

        let found = [
            details(Error::Database(Database::Untrusted("no TLS".to_owned()))),
            details(unmigrated(None)),
            details(unmigrated(Some(5))),
            details(Error::Database(Database::Refused("no `USAGE`".to_owned()))),
            details(Error::Database(Database::Unanchored {
                space: "dev".to_owned(),
                data: "/var/lib/munus".to_owned(),
            })),
            details(locked.clone()),
        ];

        let known = |reason| wire::Open::Known(reason);
        assert_eq!(
            found,
            [
                (
                    known(wire::Reason::StoreUntrusted),
                    serde_json::json!({ "cause": "no TLS" })
                ),
                (
                    known(wire::Reason::SchemaUnmigrated),
                    serde_json::json!({ "holds": "none", "reads": "6" })
                ),
                (
                    known(wire::Reason::SchemaUnmigrated),
                    serde_json::json!({ "holds": "5", "reads": "6" })
                ),
                (
                    known(wire::Reason::DatabaseRefused),
                    serde_json::json!({ "cause": "no `USAGE`" })
                ),
                (
                    known(wire::Reason::AnchorUnmatched),
                    serde_json::json!({ "space": "dev", "data": "/var/lib/munus" })
                ),
                (
                    known(wire::Reason::SchemaLocked),
                    serde_json::json!({ "schema": "munus", "waited": "1.5" })
                ),
            ]
        );
        let said = locked.to_string();
        assert!(
            said.contains("changed nothing") && said.contains("run it again once that one ends"),
            "{said}"
        );
        assert!(unmigrated(None).to_string().contains("munus migrate"));
        assert_eq!(refused(Error::Unmigrated), None);
    }
}
