// SPDX-License-Identifier: Apache-2.0
//! The leaf `serve`: a server's start, checked, with its token or its issuers;
//! what serves it, the program's [`Server`]; and the events that the server's
//! log is made of.
//!
//! In development, a server listens on `127.0.0.1` alone: no option names
//! another address, a line that tries to name one is refused by the reader as
//! an option the leaf does not take, and the settings' check refuses any other
//! that a file or a variable gives. In production it listens where
//! `listen.address` says, and knows each call's principal from a token that an
//! issuer of `identity.issuers` signed (`identity.kind = "oidc"`), which
//! development may use too. It serves one space, which `--space` names once; a second
//! `--space` is refused as a form the leaf does not take. The port is 7117
//! unless `--port` gives another, and `0` lets the system choose one. The
//! clock is the system's, or, with `--clock held`, one that only a call moves,
//! which development alone allows.
//!
//! The leaf's run reads the start from its settings and, with development's
//! identity, makes its development token ([`Token`]): with `--data`, a directory of
//! up to [`DIRECTORY`] characters, the token kept in that directory,
//! made and kept there whole with the mode `0600` when it has none, and
//! reused only from a directory and a file that the start's user owns and
//! whose modes let no other user change them, nor read the file
//! ([`Token::kept`]); without it, the token kept in the user's state
//! directory for the start's address, used again, or a new one that is kept
//! there once the server listens, unless the port is `0` ([`Address`]). Its
//! result is the start, [`Serve`], within the leaf's time limit. [`crate::run`], which serves
//! nothing, prints it as any leaf's result; the program, [`crate::main`],
//! hands it to its [`Server`] in its place, and prints the server's log: a
//! run of [`Event`]s, one line each, written by [`crate::Log`] in the line's
//! form, their names one list, [`Event::NAMES`]. The log begins with
//! `server.ready` once the server listens, and ends with `server.stopped`
//! after a signal, or once the server found its store put back under it,
//! ended itself as at `SIGTERM` and exits `1`; a start that does not come
//! to listen prints one refusal
//! instead, with a note that says what it met and the change: one of
//! [`UNSTARTED`], for its port, its data directory, the directory's volume,
//! its store or its charter, or `internal_error` for a fault of the program. A failure that repeats is said
//! once, then by its count; the server never waits on its log, which drops
//! and counts what it has no room for, and a server whose log nobody reads
//! still stops at a signal, its last lines unwritten, and exits `1`: about a
//! second after the signal while it serves, about two where the signal comes
//! while `server.ready` waits to be written, and about three at most, where a
//! task of its runtime does not end in the second it is given either. The
//! leaf's time limit holds its run, the check and the token; what it serves
//! after `server.ready` runs until it is stopped.

mod a2a;
pub(crate) mod config;
mod data;
mod doors;
mod event;
mod files;
mod identity;
mod look;
pub(crate) mod migrate;
mod server;
pub mod settings;
mod start;
pub(crate) mod store;
mod token;
mod warning;

use std::net::SocketAddrV4;
use std::num::NonZeroU32;

pub use a2a::A2a;

pub use crate::command::{
    Asked, Backed, Backing, Composition, Head, Lost, Migrated, Migrating, Moved, PASSWORD,
    Password, Planned, Postgres, PutBack, Raise, Raised, Restore, Restored, Restoring, Standing,
    Stored,
};
pub use data::{Address, FILE, LOCK, locked};
pub use doors::Doors;
pub use event::{
    ActLanded, ActRefused, Applied, BellUnanswered, Change, Event, Failed, Failure, FrontReady,
    FrontThrough, Level, Limit, LimitApplied, NoReply, Ready, Recorded, TaskEnded, Why,
};
pub use files::{Files, SystemFiles};
pub use identity::Identity;
use serde_json::{Map, Value, json};
pub use server::{Logs, Server, Serving};
pub use start::{Clock, LOOPBACK, PORT, Serve};
pub(crate) use start::{OWNER, SPACE, Settled, settled as settled_address};
pub use store::{OPERATED, Storage};
pub use token::Token;
pub use warning::Warning;
use wire::{Effect, Leaf, Outcome, Path, Reason, Refusal, Text};

use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::{Ran, options_alone, state_directory};
use crate::{Answered, Command, Error, Tree, World, answer};
use settings::{Layers, MODES, Mode, Reading, Settings};

/// The leaf's path.
pub(crate) const PATH: &str = "serve";

/// The reasons of a start that does not come to listen, for what its port, its data directory, the
/// directory's volume or its store holds, or a role or a line of its charter that could not stand,
/// each given
/// with a note of what the start met: the leaf lists them all.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::serve::UNSTARTED.contains(&wire::Reason::PortTaken));
/// ```
pub const UNSTARTED: [Reason; 11] = [
    Reason::PortTaken,
    Reason::DataUnusable,
    Reason::VolumeFull,
    Reason::StoreUnopened,
    Reason::StoreAhead,
    Reason::StoreUntrusted,
    Reason::SchemaUnmigrated,
    Reason::DatabaseRefused,
    Reason::AnchorUnmatched,
    Reason::CharterRefused,
    Reason::LimitRefused,
];

/// The reasons of [`UNSTARTED`] that the leaf names unprovoked and states no line for, since no
/// line the command tree runs can be made to give them: `port_taken`, `store_unopened`, the
/// refusals of a store on Postgres, `charter_refused` and `limit_refused` come of a start the
/// program serves, and
/// `cli::run` serves nothing; `volume_full` comes of a full volume or quota, which no line can
/// make. The program's tests give the first, the second, the store's and the charter's, and the
/// tests of the file system's seam `volume_full`; `data_unusable` has a line of its own.
const UNPROVOKED: [Reason; 10] = [
    Reason::PortTaken,
    Reason::VolumeFull,
    Reason::StoreUnopened,
    Reason::StoreAhead,
    Reason::StoreUntrusted,
    Reason::SchemaUnmigrated,
    Reason::DatabaseRefused,
    Reason::AnchorUnmatched,
    Reason::CharterRefused,
    Reason::LimitRefused,
];

/// The longest that a start's run takes, in seconds: it reads its line and keeps a token. What it
/// serves after has no limit: it runs until it is stopped.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(5) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `serve`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Serves one space until `SIGINT`, `SIGTERM` or a restore, on `127.0.0.1` in development, its settings from `--config`, `MUNUS_*` and the line; `--data` keeps the space.",
        )?,
        Text::new(&format!("munus serve {OPTIONS}"))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.declare(serde_json::from_value(parameters())?)?;
    leaf.result = serde_json::from_value(start::result())?;
    for example in [
        "munus serve --data data",
        "munus serve",
        "munus serve --port 0 --clock held --space kit --owner owner",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::UnknownOption, "munus serve --host 0.0.0.0"),
        (Reason::InvalidValue, "munus serve --port 65536"),
        (Reason::InvalidUsage, "munus serve --space dev --space eng"),
        (Reason::DataUnusable, "munus serve --data /dev/null"),
        (Reason::SettingsRefused, "munus serve --mode production"),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// The options that `serve`, `config check` and `config show` take, as their templates write them.
pub(crate) const OPTIONS: &str = "[--config <config>] [--mode <mode>] [--data <data>] [--port <port>] [--clock <clock>] [--space <space>] [--owner <owner>]";

/// Returns the schema of the options that `serve`, `config check` and `config show` take: each
/// optional, with its default. The three take them from here alone, so that each reads the same
/// layers.
pub(crate) fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "config": {
                "description": "A TOML file of settings, read strictly: each setting it gives is over its default and its mode's, and under `MUNUS_*` and the line.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "mode": {
                "description": "`development`, on this machine alone, or `production`, which listens where `listen.address` says and knows a call's principal by an issuer's token alone.",
                "type": "string",
                "enum": crate::describe::told::words(MODES),
                "default": Mode::Development.word()
            },
            "data": {
                "description": "A directory that keeps the token and what is served, made when it is missing; with none, what is served is kept nowhere, and the token in this user's state directory, unless the port is `0`.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "port": {
                "description": "The port listened on, on `127.0.0.1` in development; `0` lets the system choose one. Development serves A2A too, at the next port, or at one the system chooses where that is not free or this is `0`, unless the setting `a2a.port` names one.",
                "type": "integer",
                "minimum": 0,
                "maximum": u16::MAX,
                "default": PORT
            },
            "clock": {
                "description": "The system's clock, or `held`: one that only a call moves, which development alone allows.",
                "type": "string",
                "enum": Clock::NAMES,
                "default": Clock::System.name()
            },
            "space": {
                "description": "The one space served.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": start::SPACE
            },
            "owner": {
                "description": "The principal who owns the space.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": start::OWNER
            }
        },
        "additionalProperties": false
    })
}

/// Reads the start's settings from their layers and checks them, makes the start with its token
/// made, or kept where it is stored, and gives it as the result; refused `settings_refused` with
/// the leaf's help where the settings are.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let settings = match settled(tree.world(), &args, Reading::Serving) {
        Ok(settings) => settings,
        Err(refusal) => return answer::helped(PATH, Some(args), *refusal),
    };
    let serve = Serve::of(&settings, |storage| match storage {
        Storage::Memory => standing(tree.world(), &settings).map_or_else(Token::made, Ok),
        Storage::Directory(directory) => Token::kept(&tree.world().resolved(directory)),
        Storage::Postgres(postgres) => Token::kept(&tree.world().resolved(&postgres.data)),
    })?;
    let result = json!({ "serve": serve.value() });
    Ok((Outcome::Result { args, result }, Vec::new()))
}

/// Returns the token that an earlier server with no data directory kept in `world` for the address
/// that `settings` name, which this start uses again: none at port `0`, which names no address, and
/// none where [`Address::token`] gives none.
fn standing(world: &World, settings: &Settings) -> Option<Token> {
    let at = SocketAddrV4::new(settings.address(), settings.port());
    if at.port() == 0 {
        return None;
    }
    Address::of(&state_directory(world)?, at).token(&SystemFiles)
}

/// Returns the settings that the line's `args` give in `world`, over their defaults, the file and
/// the variables, once checked against their mode, and each file that `reading` reads found
/// readable: what `serve` and `config check` read, and `migrate`, which reads no workload token.
///
/// # Errors
///
/// `settings_refused`, as [`Settings::layered`], [`Settings::check`] and [`Settings::readable`]
/// give it.
pub(crate) fn settled(
    world: &World,
    args: &Map<String, Value>,
    reading: Reading,
) -> Result<Settings, Box<Refusal>> {
    let settings = layered(world, args)?;
    settings.check()?;
    settings.readable(world.directory(), reading)?;
    Ok(settings)
}

/// Returns the settings that the line's `args` give in `world`, over their defaults, the file and
/// the variables, unchecked: what `config show` reads.
///
/// # Errors
///
/// `settings_refused`, as [`Settings::layered`] gives it.
pub(crate) fn layered(world: &World, args: &Map<String, Value>) -> Result<Settings, Box<Refusal>> {
    let variables = |name: &str| world.variable(name);
    Settings::layered(&Layers {
        options: args,
        variables: &variables,
        directory: world.directory(),
    })
}

/// Returns the value under `key` of `answered`'s result where it is the leaf at `path`'s own;
/// none for any other answer: another leaf's, a refusal, or the leaf's help.
pub(crate) fn own<'a>(answered: &'a Answered, path: &str, key: &str) -> Option<&'a Value> {
    let output = answered.output();
    if output.command().as_str() != path {
        return None;
    }
    let Outcome::Result { result, .. } = output.outcome() else {
        return None;
    };
    result.get(key)
}

/// Returns the start that `answered` gives where it is the leaf's own result: its arguments, and
/// the token its run made or kept where its identity is development's, or its issuers, as the
/// result carries them. None for any other answer: another leaf's, a refusal, or the leaf's help.
///
/// # Errors
///
/// [`Error::Json`] where the result carries a token that is none, or a start of another shape
/// than the leaf's result, which the leaf's run never gives: a fault of the program. The start is
/// read back from the result, not from the line, since the settings file and the variables gave
/// it as much as the line did.
pub(crate) fn started(answered: &Answered) -> Result<Option<Serve>, Error> {
    let Some(start) = own(answered, PATH, "serve") else {
        return Ok(None);
    };
    let token = match start.get("token") {
        Some(token) => Some(token.as_str().and_then(Token::read).ok_or(Error::Json)?),
        None => None,
    };
    Serve::shown(start, token).map(Some)
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{command, options_alone};

    /// The leaf takes no word but its options.
    ///
    /// Scenario: the leaf `serve` reading two sets of words after its path, its options
    /// already taken out by the reader: none, and the one word `now`.
    ///
    /// Expected behavior:
    /// - no words give no arguments;
    /// - `now` is refused with details that hold the template alone, asserted whole.
    #[test]
    fn the_leaf_takes_no_word_but_its_options() {
        let leaf = command().unwrap().leaf().clone();
        assert_eq!(options_alone(&leaf, &[]), Ok(Map::new()));
        let mut template = Map::new();
        template.insert(
            "usage".to_owned(),
            json!(format!("munus serve {}", super::OPTIONS)),
        );
        assert_eq!(
            options_alone(&leaf, &["now"])
                .map_err(|refusal| Value::Object(refusal.details().clone())),
            Err(Value::Object(template))
        );
    }
}
