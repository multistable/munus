// SPDX-License-Identifier: Apache-2.0
//! The server that `doctor` checks, as its line reaches it ([`Target`]), and what the checks say of
//! it where nothing answers there, or no token is found for it.

use std::path::Path as FilePath;

use serde_json::{Map, Value};
use wire::{NextAction, Reason, Text};

use super::super::super::Stopped;
use super::super::super::act::Credential;
use super::super::super::register::{Reached, option, spaced};
use super::checks::{self, Failure, State};
use super::{TEMPLATE, given, is};
use crate::serve::PORT;
use crate::{Error, World, shell};

/// A server that the line reaches: its URL, the space, a development server's folder, and what
/// lets its calls in, none where that folder holds no token.
pub(super) struct Target {
    /// The server's URL.
    pub server: String,
    /// The space.
    pub space: String,
    /// A development server's data directory, none for a served munus.
    pub data: Option<std::path::PathBuf>,
    /// The credential, none where the folder holds no token.
    pub credential: Option<Credential>,
}

/// Returns the server `args` name in `world`, as [`Reached::by`] finds it, but where the folder
/// `--data` names holds no token: then the development server it would be, with no credential.
///
/// # Errors
///
/// The refusals of [`Reached::by`] but `token_unreadable`.
pub(super) fn target(world: &World, args: &Map<String, Value>) -> Result<Target, Stopped> {
    match Reached::by(world, args, TEMPLATE) {
        Ok(reached) => Ok(Target {
            server: reached.server,
            space: reached.space,
            data: reached.data,
            credential: Some(reached.credential),
        }),
        Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TokenUnreadable) => {
            let data = option(args, "data", "");
            let port = args
                .get("port")
                .and_then(Value::as_u64)
                .unwrap_or(u64::from(PORT));
            Ok(Target {
                server: format!("http://127.0.0.1:{port}"),
                space: spaced(world, args)?,
                data: Some(world.resolved(FilePath::new(data))),
                credential: None,
            })
        }
        Err(stopped) => Err(stopped),
    }
}

/// Returns `server` failed, no server answering at `target`; with `--data`, followed by the
/// development server's start with the line's own folder and, where it gives them, port, space and
/// owner.
///
/// # Errors
///
/// [`Error`] where the start is no line a next action can be, a fault of the program.
pub(super) fn unanswered(target: &Target, args: &Map<String, Value>) -> Result<State, Error> {
    let next = match target.data {
        Some(_) => {
            let mut words = vec!["serve".to_owned()];
            words.extend(given(args, ["data", "port", "space", "owner"]));
            Some(NextAction::new(
                Text::new(&shell::line(words))?,
                Text::new("Start the development server of this folder")?,
            ))
        }
        None => None,
    };
    Ok(State::Failed(Failure {
        message: format!("No server answers at {}.", target.server),
        fix: "Start the server, or correct its URL.".to_owned(),
        acts: checks::Acts::Operator,
        next,
    }))
}

/// Returns `credential` as the folder alone says it, with no server to ask: `ok` where it holds the
/// development token, `kept`, and failed where it holds none.
pub(super) fn folder(kept: Option<&Credential>) -> State {
    if kept.is_some() {
        return State::Ok;
    }
    State::operator(
        "The folder holds no development token.".to_owned(),
        "Start the server once with this folder, which keeps its token there.",
    )
}
