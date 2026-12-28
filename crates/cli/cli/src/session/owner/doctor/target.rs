// SPDX-License-Identifier: Apache-2.0
//! The server that `doctor` checks, as its line reaches it ([`Target`]), and what the checks say of
//! it where nothing answers there, or no token is found for it.

use std::path::PathBuf;

use serde_json::{Map, Value};
use wire::{NextAction, Reason, Text};

use super::super::super::Stopped;
use super::super::super::act::Credential;
use super::super::super::register::{Local, Reached, spaced};
use super::checks::{self, Failure, State};
use super::{TEMPLATE, given, is};
use crate::serve::FILE;
use crate::{Error, World, shell};

/// A server that the line reaches: its URL, the space, a development server's folder, and what
/// lets its calls in, none where that folder holds no token.
pub(super) struct Target {
    /// The server's URL.
    pub server: String,
    /// The space.
    pub space: String,
    /// The directory that keeps a development server's token, none for a served munus.
    pub data: Option<PathBuf>,
    /// Whether the line reaches a development server and names no data directory of it.
    pub bare: bool,
    /// The credential, none where the folder holds no token.
    pub credential: Option<Credential>,
}

/// Returns the server `args` name in `world`, as [`Reached::by`] finds it, but where the folder
/// `--data` names holds no token, or what is kept for the address of a server with none is no token
/// this user can use: then the development server it would be, with no credential.
///
/// # Errors
///
/// The refusals of [`Reached::by`] but `token_unreadable`.
pub(super) fn target(world: &World, args: &Map<String, Value>) -> Result<Target, Stopped> {
    let bare = !args.contains_key("data");
    match Reached::by(world, args, TEMPLATE) {
        Ok(reached) => Ok(Target {
            bare: bare && reached.data.is_some(),
            server: reached.server,
            space: reached.space,
            data: reached.data,
            credential: Some(reached.credential),
        }),
        Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TokenUnreadable) => {
            let local = Local::of(world, args)?.ok_or(Error::Session)?;
            Ok(Target {
                server: local.server,
                space: spaced(world, args)?,
                data: Some(local.directory),
                bare: local.bare,
                credential: None,
            })
        }
        Err(stopped) => Err(stopped),
    }
}

/// Returns `server` failed, no server answering at `target`; where it is a development server,
/// followed by its start with, where the line gives them, its folder, port, space and owner.
///
/// # Errors
///
/// [`Error`] where the start is no line a next action can be, a fault of the program.
pub(super) fn unanswered(target: &Target, args: &Map<String, Value>) -> Result<State, Error> {
    let next = match target.data {
        Some(_) => {
            let mut words = vec!["serve".to_owned()];
            words.extend(given(args, ["data", "port", "space", "owner"]));
            let start = if target.bare {
                "Start the development server at this address"
            } else {
                "Start the development server of this folder"
            };
            Some(NextAction::new(
                Text::new(&shell::line(words))?,
                Text::new(start)?,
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

/// Returns `credential` as the folder of `target` alone says it, with no server to ask: `ok` where
/// it holds the development token, and failed where it holds none.
pub(super) fn folder(target: &Target) -> State {
    if target.credential.is_some() {
        return State::Ok;
    }
    if let (true, Some(directory)) = (target.bare, &target.data) {
        let file = directory.join(FILE);
        return State::operator(
            "What is kept for this address is no token that this user can use.".to_owned(),
            &format!(
                "Remove the file `{}` and start the server again, which keeps a new one there; where that does not mend it, start it at another `--port`.",
                file.to_string_lossy()
            ),
        );
    }
    State::operator(
        "The folder holds no development token.".to_owned(),
        "Start the server once with this folder, which keeps its token there.",
    )
}
