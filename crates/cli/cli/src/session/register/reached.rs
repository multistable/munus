// SPDX-License-Identifier: Apache-2.0
//! The running server that a leaf reaches as a session's start does ([`Reached`]): the one place
//! that finds it, for every leaf that takes one, with its space and what lets its calls in.

use std::net::SocketAddrV4;
use std::path::{Path as FilePath, PathBuf};

use serde_json::{Map, Value};
use wire::{Refusal, Text};

use super::super::Stopped;
use super::super::act::{self, Credential};
use super::super::file::{Reach, Session, Sessions, state_directory};
use super::super::key::SESSION;
use crate::profile::{self, Profile};
use crate::serve::{Address, FILE, LOOPBACK, PORT, SPACE, Token};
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

/// A running server that a leaf reaches as a start does: a development server by its port, and by
/// its data directory where it has one, or a served munus by its URL; its space, the sessions of
/// the world's state directory, and what lets its calls in.
pub(in crate::session) struct Reached {
    /// The server's URL: `http://127.0.0.1:<port>` for a development server.
    pub server: String,
    /// The space it serves.
    pub space: String,
    /// The directory that keeps a development server's token; none for a served munus.
    pub data: Option<PathBuf>,
    /// The sessions of the world's state directory.
    pub sessions: Sessions,
    /// What lets its calls in: a development server's token, read at this call, or the profile's
    /// credential.
    pub credential: Credential,
}

/// A development server on this machine that a line names, or that a line that names no server is
/// taken to: where it listens, and the directory that keeps its token.
pub(in crate::session) struct Local {
    /// Its URL, `http://127.0.0.1:<port>`.
    pub server: String,
    /// The directory that keeps its token: its data directory, or, where the line names none, the
    /// one the user's state directory keeps for its address ([`Address`]).
    pub directory: PathBuf,
    /// Whether the line names no data directory.
    pub bare: bool,
}

impl Local {
    /// Returns the development server that `args` name in `world`: by `--data`, with its port; by
    /// `--port` alone; or, where the line, `MUNUS_SERVER` and the profile name no server, at the
    /// port a server listens on where it is told none. None where they name a served munus.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `invalid_setting` where the profile is read and not understood;
    /// [`Error::Session`] where the state directory is none.
    pub(in crate::session) fn of(
        world: &World,
        args: &Map<String, Value>,
    ) -> Result<Option<Self>, Stopped> {
        let given = args.get("port").and_then(Value::as_u64);
        let port = (given.map_or(Ok(PORT), u16::try_from)).map_err(|_| Error::Json)?;
        let at = SocketAddrV4::new(LOOPBACK, port);
        let server = format!("http://{at}");
        if let Some(data) = args.get("data").and_then(Value::as_str) {
            return Ok(Some(Self {
                server,
                directory: world.resolved(FilePath::new(data)),
                bare: false,
            }));
        }
        if args.contains_key("server") || (given.is_none() && profiled(world)?.is_some()) {
            return Ok(None);
        }
        let state = state_directory(world).ok_or(Error::Session)?;
        Ok(Some(Self {
            server,
            directory: Address::of(&state, at).directory().to_owned(),
            bare: true,
        }))
    }
}

/// Returns the served munus that `MUNUS_SERVER`, else the profile's `server`, names, none where
/// neither does.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_setting` where the profile is not understood.
fn profiled(world: &World) -> Result<Option<String>, Stopped> {
    let profile = Profile::read(&|name| world.variable(name)).map_err(act::unread)?;
    Ok(profile.server().map(|(server, _)| server.to_string()))
}

impl Reached {
    /// Returns the server `args` name in `world`: a development server, as [`Local::of`] finds it,
    /// with the token its directory keeps; else a served munus by `--server`, `MUNUS_SERVER` or the
    /// profile's `server`, with the profile's credential. `usage` is the leaf's template.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `invalid_usage` where `--server` is given with `--data` or
    /// `--port`; `token_unreadable`, its path, where a development server's token is unreadable to
    /// this user, or missing from its data directory; `no_server` where the line names no data
    /// directory and no token is kept for the address; `invalid_setting` where `--server` or the
    /// profile is not understood; and the refusals of [`act::got`]. [`Error::Session`] where the
    /// state directory is none or cannot be made.
    pub(in crate::session) fn by(
        world: &World,
        args: &Map<String, Value>,
        usage: &str,
    ) -> Result<Self, Stopped> {
        let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
        let space = spaced(world, args)?;
        let named = args.get("server").and_then(Value::as_str);
        if named.is_some() && (args.contains_key("data") || args.contains_key("port")) {
            return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(
                &Text::new(usage)?,
            ))));
        }
        let Some(local) = Local::of(world, args)? else {
            return Self::served(world, named, sessions, space);
        };
        let token = match Token::found(&local.directory, sessions.owner()?) {
            Ok(Some(token)) => token,
            Ok(None) if local.bare => {
                return Err(Stopped::Refused(Box::new(Refusal::no_server())));
            }
            Ok(None) | Err(_) => {
                let file = local.directory.join(FILE);
                let path = Text::new(&crate::bound::cut(&file.to_string_lossy()))?;
                return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
            }
        };
        Ok(Self {
            server: local.server,
            space,
            data: Some(local.directory),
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
        let server = match named {
            Some(url) => profile::served("--server", url)
                .map_err(act::unread)?
                .to_string(),
            None => {
                profiled(world)?.ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_server())))?
            }
        };
        let credential = Credential::Got(act::got(world)?);
        Ok(Self {
            server,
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
