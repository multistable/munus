// SPDX-License-Identifier: Apache-2.0
//! What a start does with the token kept for its address ([`Address`]), once its port is bound and
//! before its first line, when no other server can stand at the address: so a start refused for its
//! port neither keeps a token for an address another program holds, nor removes a live server's.

use std::net::SocketAddrV4;

use super::{Identity, Serve};
use crate::World;
use crate::command::state_directory;
use crate::serve::{Address, FILE, SystemFiles};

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
