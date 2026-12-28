// SPDX-License-Identifier: Apache-2.0
//! Where a development server with no data directory keeps its token: a directory of the user's
//! state directory named by the address it listens at, `servers/127.0.0.1-7117`, with the file, the
//! modes and the checks of a data directory's token. A command that names no server, or a port
//! alone, finds the token there, and the next such server at the address uses it again.
//!
//! A start touches it once its port is bound ([`settled`]), when no other server can stand at the
//! address: a start refused for its port neither keeps a token for an address another program
//! holds, nor removes a live server's. Before, it reads the token to use again ([`Address::token`]).

use std::fs;
use std::io;
use std::net::SocketAddrV4;
use std::path::{Path, PathBuf};

use super::{Draft, FILE, placed, reused};
use crate::serve::look::{self, Look};
use crate::serve::{Files, Identity, Serve, SystemFiles, Token};
use crate::session::state_directory;
use crate::{Error, Unkept, World};

/// The directory of a state directory that holds one for each address.
const SERVERS: &str = "servers";

/// Where the token of a server with no data directory is kept, for the address it listens at.
///
/// # Examples
///
/// ```
/// use std::net::{Ipv4Addr, SocketAddrV4};
/// use std::path::Path;
///
/// let at = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7117);
/// let address = munus_cli::serve::Address::of(Path::new("/state"), at);
/// assert_eq!(address.directory(), Path::new("/state/servers/127.0.0.1-7117"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(PathBuf);

impl Address {
    /// Returns where the state directory `state` keeps the token of the server at `at`.
    #[must_use]
    pub fn of(state: &Path, at: SocketAddrV4) -> Self {
        Self(
            state
                .join(SERVERS)
                .join(format!("{}-{}", at.ip(), at.port())),
        )
    }

    /// Returns the directory that keeps the token, as `--data` would name it.
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.0
    }

    /// Returns the token kept there that a start uses again: none where nothing is kept, or where
    /// the directory or the file does not pass the checks [`Token::kept`] makes of its own. It
    /// makes no directory and keeps nothing.
    #[must_use]
    pub fn token(&self, files: &dyn Files) -> Option<Token> {
        let seen = fs::metadata(&self.0).ok()?;
        let found = Look::of(&seen, files.owner(&self.0, &seen));
        look::closed(&found).ok()?;
        let user = Draft::made(files, &self.0).ok()?.owner().ok()?;
        look::owned(&found, user).ok()?;
        reused(files, &self.0.join(FILE), user).ok()?
    }

    /// Keeps `token` there, as [`Token::kept_through`] keeps one it makes, for the server that
    /// holds the address: a token that another start kept there since this one read it is removed
    /// first, as that server is gone. Where a step fails once the token stands there whole, as the
    /// flush of its directory does, it is kept.
    ///
    /// # Errors
    ///
    /// As [`Token::kept_through`] fails.
    pub fn keep(&self, files: &dyn Files, token: &Token) -> Result<(), Error> {
        let mine = || Ok(token.clone());
        let kept = match placed(files, &self.0, mine) {
            Ok(other) if other != *token => {
                self.remove().map_err(|_| Error::Kept(Unkept::Failed))?;
                placed(files, &self.0, mine)
            }
            kept => kept,
        };
        match kept {
            Ok(kept) if kept == *token => Ok(()),
            Ok(_) => Err(Error::Kept(Unkept::Taken)),
            Err(failed) if self.token(files).as_ref() != Some(token) => Err(failed),
            Err(_) => Ok(()),
        }
    }

    /// Removes the token kept there, and its directory where that leaves it empty; does nothing
    /// where none is kept.
    ///
    /// # Errors
    ///
    /// The system's, where the token's file is there and is not removed.
    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(self.0.join(FILE)) {
            Err(failed)
                if !matches!(
                    failed.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Err(failed)
            }
            Ok(()) | Err(_) => {
                // A directory that holds more than the token is not this start's to empty.
                let _ = fs::remove_dir(&self.0);
                Ok(())
            }
        }
    }
}

/// What a start did with the token kept for its address once it listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Settled {
    /// Its own token is kept there, where a command finds it.
    Kept,
    /// It keeps none there, and had none to keep.
    Unkept,
    /// It could not do what it owed: what the start says of it.
    Failed(String),
}

/// Settles what is kept in `world`'s state directory for the address that `start` listens at, at
/// `port`: a server with a data directory removes it; a development server with none, whose callers
/// state who they are, keeps its token there, unless its port was given as `0`; any other leaves
/// it. The server holds the address, and has answered no call.
pub(crate) fn settled(world: &World, start: &Serve, port: u16) -> Settled {
    let at = SocketAddrV4::new(*start.address().ip(), port);
    let address = state_directory(world).map(|state| Address::of(&state, at));
    if start.storage().directory().is_some() {
        return match address {
            Some(address) if address.remove().is_err() => Settled::Failed(format!(
                "what is at {}, where the token of a server with no data directory is kept, could not be removed",
                named(&address)
            )),
            Some(_) | None => Settled::Unkept,
        };
    }
    match (start.identity(), address) {
        (Identity::Issuers(_), _) => Settled::Unkept,
        (Identity::Development(_), _) if start.address().port() == 0 => Settled::Unkept,
        (Identity::Development(_), None) => Settled::Failed(
            "this server's token is kept nowhere, since neither `XDG_STATE_HOME` nor `HOME` names a state directory, so no `munus register` reaches it".to_owned(),
        ),
        (Identity::Development(token), Some(address)) => {
            if address.keep(&SystemFiles, token).is_ok() {
                Settled::Kept
            } else {
                Settled::Failed(format!(
                    "this server's token could not be kept at {}, so no `munus register` reaches it",
                    named(&address)
                ))
            }
        }
    }
}

/// Returns the path of the token's file at `address`, whole, as a note names it.
fn named(address: &Address) -> String {
    (address.directory().join(FILE))
        .to_string_lossy()
        .into_owned()
}
