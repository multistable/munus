// SPDX-License-Identifier: Apache-2.0
//! The running server that a leaf reaches as a session's start does ([`Reached`]): the one place
//! that finds it, for every leaf that takes one, with its space and what lets its calls in.

use std::path::{Path as FilePath, PathBuf};

use serde_json::{Map, Value};
use wire::{Refusal, Text};

use super::super::Stopped;
use super::super::act::{self, Credential};
use super::super::file::{Reach, Session, Sessions, state_directory};
use super::super::key::SESSION;
use crate::profile::{self, Profile};
use crate::serve::{FILE, PORT, SPACE, Token};
use crate::{Error, World};

/// Returns the space that a start reaches: the line's `--space`, else `MUNUS_SPACE`, else the
/// profile's `space`, else the space a server serves where it is told none.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_setting` where the profile is not understood.
pub(in crate::session) fn spaced(
    world: &World,
    args: &Map<String, Value>,
) -> Result<String, Stopped> {
    if let Some(space) = args.get("space").and_then(Value::as_str) {
        return Ok(space.to_owned());
    }
    let profile = Profile::read(&|name| world.variable(name)).map_err(act::unread)?;
    Ok(profile
        .space()
        .map_or_else(|| SPACE.to_owned(), |(space, _)| space.clone()))
}

/// A running server that a leaf reaches as a start does: a development server by its line's
/// `--data` and `--port`, or a served munus by its URL; its space, the sessions of the world's
/// state directory, and what lets its calls in.
pub(in crate::session) struct Reached {
    /// The server's URL: `http://127.0.0.1:<port>` for a development server.
    pub server: String,
    /// The space it serves.
    pub space: String,
    /// A development server's data directory; none for a served munus.
    pub data: Option<PathBuf>,
    /// The sessions of the world's state directory.
    pub sessions: Sessions,
    /// What lets its calls in: a development server's token, read at this call, or the profile's
    /// credential.
    pub credential: Credential,
}

impl Reached {
    /// Returns the server `args` name in `world`: a development server by `--data`, its token read
    /// from its data directory; else a served munus by `--server`, `MUNUS_SERVER` or the profile's
    /// `server`, with the profile's credential. `usage` is the leaf's template.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `invalid_usage` where `--server` is given with `--data` or
    /// `--port`; `token_unreadable`, its path, where a development server's token is missing or
    /// unreadable to this user; `invalid_setting` where `--server` or the profile is not
    /// understood; `no_server` where none is named; and the refusals of [`act::got`].
    /// [`Error::Session`] where the state directory is none or cannot be made.
    pub(in crate::session) fn by(
        world: &World,
        args: &Map<String, Value>,
        usage: &str,
    ) -> Result<Self, Stopped> {
        let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
        let space = spaced(world, args)?;
        let named = args.get("server").and_then(Value::as_str);
        let Some(data) = args.get("data").and_then(Value::as_str) else {
            if args.contains_key("port") && named.is_some() {
                return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(
                    &Text::new(usage)?,
                ))));
            }
            return Self::served(world, named, sessions, space);
        };
        if named.is_some() {
            return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(
                &Text::new(usage)?,
            ))));
        }
        let port = args
            .get("port")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(PORT));
        let data = world.resolved(FilePath::new(data));
        let Some(token) = Token::read_kept(&data, sessions.owner()?) else {
            let path = Text::new(&crate::bound::cut(&data.join(FILE).to_string_lossy()))?;
            return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
        };
        Ok(Self {
            server: format!("http://127.0.0.1:{port}"),
            space,
            data: Some(data),
            sessions,
            credential: Credential::Kept(token),
        })
    }

    /// Returns the served munus that `named`, the line's `--server`, else `MUNUS_SERVER`, else
    /// the profile's `server` names, with the profile's credential.
    fn served(
        world: &World,
        named: Option<&str>,
        sessions: Sessions,
        space: String,
    ) -> Result<Self, Stopped> {
        let server = if let Some(url) = named {
            profile::served("--server", url).map_err(act::unread)?
        } else {
            let profile = Profile::read(&|name| world.variable(name)).map_err(act::unread)?;
            let (server, _) = (profile.server())
                .ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_server())))?;
            server.clone()
        };
        let credential = Credential::Got(act::got(world)?);
        Ok(Self {
            server: server.to_string(),
            space,
            data: None,
            sessions,
            credential,
        })
    }

    /// Returns a file at `key` for this server, calling as `principal` at `seat` where it is a
    /// development server, and as its credential's principal where it is served, holding no hold,
    /// no turn and no act and inheriting nothing, its turns named by `nonce`, in `worktree`, under the `MUNUS_SESSION`
    /// that `world` sets, where it sets one.
    pub(in crate::session) fn file(
        &self,
        world: &World,
        (key, principal, seat): (&str, &str, &str),
        worktree: Option<PathBuf>,
        nonce: String,
    ) -> Session {
        let reach = match &self.data {
            Some(data) => Reach::Local {
                data: data.clone(),
                principal: principal.to_owned(),
            },
            None => Reach::Served,
        };
        Session {
            key: key.to_owned(),
            server: self.server.clone(),
            space: self.space.clone(),
            reach,
            seat: seat.to_owned(),
            hold: None,
            incarnation: None,
            worktree,
            session: (world.variable(SESSION))
                .filter(|set| !set.is_empty())
                .map(|set| set.to_string_lossy().into_owned()),
            nonce,
            count: 0,
            open: None,
            named: Vec::new(),
            shown: Vec::new(),
            taken: Vec::new(),
            inherits: false,
            unsure: Vec::new(),
            stranded: Vec::new(),
            pulled: Vec::new(),
            owed: Vec::new(),
        }
    }
}
