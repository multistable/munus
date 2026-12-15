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

use wire::{Refusal, Text};

mod charter;
mod database;

pub use charter::Uncharted;
pub use database::Database;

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
    /// A development server did not come to listen, for what its start met: refused with the
    /// reason of its port, its data directory or its store, or a fault of the program where no
    /// change of the line clears it; the message says what it met.
    Unstarted(Unstarted),
    /// A migration of a store on Postgres was asked in a world that holds no composition of the
    /// program's to migrate it: a test's, or the tree's own.
    Unmigrated,
    /// A store on Postgres refused a start or a migration, for what the store found in its
    /// database, which the message says in the store's words.
    Database(Database),
    /// A role of the start's `charter.roles` could not be made to stand, as the message says.
    Charter(Uncharted),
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
}

/// Why a data directory keeps no development token, each with the change that clears it.
///
/// Each is refused `data_unusable`, whose fix, another directory, clears every one, but a full
/// volume, refused `volume_full`, which another directory on the same volume would not clear;
/// its note says the change that clears it in this one.
///
/// # Examples
///
/// ```
/// let kept = munus_cli::Error::Kept(munus_cli::Unkept::Exposed);
/// assert!(kept.to_string().ends_with("make it 0600, or remove it"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// `--data` names something that is not a directory.
    NotADirectory,
    /// A step of keeping a token there failed, whichever it was and whatever the system said:
    /// making the directory, making, writing, flushing or linking the token, or opening or
    /// flushing the directory. Volumes fail at different steps for one reason, so no cause is
    /// guessed.
    Failed,
    /// The system said, at one of those steps, that the directory's volume or this user's quota
    /// on it has no room left.
    Full,
    /// Group or others may write to the directory, so another user could put a token there.
    Shared,
    /// Another user owns the directory, and may write it whatever its mode.
    Foreign,
    /// The token's file is a link, which would read a token from elsewhere.
    Link,
    /// The token's name holds no regular file: a directory, a pipe or a device.
    Unusual,
    /// Another user owns the token's file, and may have written it.
    Planted,
    /// The token's file grants group or others access.
    Exposed,
    /// The token's file is there, and this user cannot read it.
    Unreadable,
    /// The token's file holds no development token.
    Spoilt,
    /// A file or a link is already at the path a token was to be written to.
    Taken,
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotADirectory => {
                "`--data` names a path that is not a directory: name a directory, or a path where nothing is, which the start makes"
            }
            Self::Failed => {
                "this start could not keep a token in the data directory: name another with `--data`"
            }
            Self::Full => {
                "the data directory's volume is full, or this user's quota on it is: free space there, or name with `--data` a directory on another volume"
            }
            Self::Shared => {
                "the data directory lets group or others write to it, so another user could put a token there: make it 0700, or name another with `--data`"
            }
            Self::Foreign => {
                "another user owns the data directory, and could put a token there: name with `--data` a directory this user owns"
            }
            Self::Link => {
                "the data directory's `token` is a link, or was replaced as it was read: remove it, so that the start makes the token there"
            }
            Self::Unusual => {
                "the data directory's `token` is not a regular file: remove it, so that the start makes the token there"
            }
            Self::Planted => {
                "another user owns the data directory's file `token`, and may have written it: remove it, so that the start makes the token there"
            }
            Self::Exposed => {
                "the data directory's file `token` grants group or others access: make it 0600, or remove it"
            }
            Self::Unreadable => {
                "this user cannot read the data directory's file `token`: make it 0600, or remove it"
            }
            Self::Spoilt => {
                "the data directory's file `token` holds no development token: remove it, so that the start makes one"
            }
            Self::Taken => {
                "a file or a link is already where the token was to be written: remove it, so that the start makes the token there"
            }
        })
    }
}

/// Why a server's start did not come to listen, each with the change that clears it.
///
/// Each is refused with the reason of what it met, [`Error::refusal`] says which, and its note
/// says the change; but [`Unstarted::Unbound`] and [`Unstarted::Unrun`], which no change of the
/// line clears, are faults of the program.
///
/// # Examples
///
/// ```
/// let taken = munus_cli::Error::Unstarted(munus_cli::Unstarted::Taken);
/// assert!(taken.to_string().starts_with("another program listens at the port"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstarted {
    /// Another program listens at the port that the start names, on the address it listens on:
    /// `127.0.0.1` in development, `listen.address` in production.
    Taken,
    /// Another program listens at the port that A2A is served on, at the same address.
    TakenA2a,
    /// The system refused to let the start listen at its address and port, and did not say that
    /// the port is in use.
    Unbound,
    /// The data directory holds a store or an anchor that the start cannot open, or one of the
    /// two without the other, which the start never makes again beside it.
    Unopened,
    /// The store or the anchor refused to make the space, or to read whether it is made.
    Unmade,
    /// The data directory's volume, or this user's quota on it, has no room for the store or the
    /// anchor that the start keeps there, as the step that writes them said.
    Full,
    /// The data directory holds a store or an anchor at another version or format than this
    /// program reads, as the crate that opens it said.
    Version,
    /// The data directory keeps a time ahead of the system's clock, by more than the lead
    /// allowed for the clock's skew: served on that clock, its time would stand still until the
    /// clock caught up.
    Ahead,
    /// The server's runtime, its threads or its store in memory could not be started.
    Unrun,
}

impl fmt::Display for Unstarted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Taken => {
                "another program listens at the port that the start names, on the address it listens on: stop it, or name another port with `--port`, `0` for one the system chooses"
            }
            Self::TakenA2a => {
                "another program listens at the port that this start serves A2A on, the one after the API's where the settings name none: stop it, or name another port with `a2a.port`, as in `MUNUS_A2A_PORT`, `0` for one the system chooses"
            }
            Self::Unbound => {
                "the system refused to let this start listen at the address and the port that it names, and did not say that the port is in use"
            }
            Self::Unopened => {
                "the data directory holds a store or an anchor that this start cannot open, or one without the other: name another directory with `--data`"
            }
            Self::Unmade => {
                "the store or the anchor would not make the space served, or read whether it is made: start again, or name another directory with `--data`"
            }
            Self::Full => {
                "the data directory's volume, or this user's quota on it, has no room for the store or the anchor that the start keeps there: free space there, or name with `--data` a directory on another volume"
            }
            Self::Version => {
                "the data directory holds a store or an anchor at a version that this `munus` does not read: serve it with the version that wrote it, or name another directory with `--data`"
            }
            Self::Ahead => {
                "the data directory keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: serve it with `--clock held`, or name another directory with `--data`"
            }
            Self::Unrun => {
                "the server's runtime, its threads or its store in memory could not be started: start again"
            }
        })
    }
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
            Self::Kept(why) => write!(formatter, "{why}"),
            Self::Unstarted(why) => write!(formatter, "{why}"),
            Self::Database(why) => write!(formatter, "{why}"),
            Self::Charter(why) => write!(formatter, "{why}"),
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
        }
    }
}

/// Returns the refusal of a start whose port, the one that `setting` names, another program
/// listens at.
fn taken(setting: &str) -> Refusal {
    // A text is refused only empty, and no setting's path is.
    Text::new(setting).map_or_else(
        |_| Refusal::port_taken(),
        |setting| Refusal::port_taken_at(&setting),
    )
}

impl Error {
    /// Returns the refusal of a start of `serve` that met this: `port_taken` where another program
    /// listens at its port or at A2A's, naming the port's setting; `data_unusable` where its data directory keeps no token, or keeps a
    /// time ahead of the system's clock that it is started on; `volume_full` where the directory's
    /// volume has no room for its token, its store or its anchor; `store_unopened` where the store or the anchor there could not be
    /// opened, or the space made. None for a fault of the program, which is answered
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
            Self::Kept(Unkept::Full) | Self::Unstarted(Unstarted::Full) => {
                Some(Refusal::volume_full())
            }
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
            | Self::Unstarted(Unstarted::Ahead) => Some(Refusal::data_unusable()),
            Self::Unstarted(Unstarted::Unopened | Unstarted::Unmade | Unstarted::Version) => {
                Some(Refusal::store_unopened())
            }
            Self::Database(why) => why.refusal(),
            Self::Charter(why) => why.refusal(),
            Self::Unstarted(Unstarted::Unbound | Unstarted::Unrun)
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
    /// directory keeps no token, `Unkept`'s, each as the error it is; then a fault of the program,
    /// a stream not written.
    ///
    /// Expected behavior:
    /// - a port another program holds is `port_taken`; a bind the system refuses otherwise, and a
    ///   runtime not started, are faults, which `internal_error` answers;
    /// - a store or an anchor not opened, one at another version, and a space not made, are
    ///   `store_unopened`, and a volume with no room for them is `volume_full`;
    /// - a kept time ahead of the clock is `data_unusable`;
    /// - a full volume is `volume_full`, and every other state of the directory or its token is
    ///   `data_unusable`;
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
        ]
        .map(|why| refused(Error::Unstarted(why)))
        .into();
        let kept: Vec<Option<&str>> = [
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
        ]
        .map(|why| refused(Error::Kept(why)))
        .into();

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
