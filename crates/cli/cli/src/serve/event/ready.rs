// SPDX-License-Identifier: Apache-2.0
//! The first line of a server's log, `server.ready`: where the server listens and how, as its start
//! says it.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::HELP;
use crate::serve::settings::Mode;
use crate::serve::start::api;
use crate::serve::store::{shown, stored};
use crate::serve::{Identity, Serve};
use crate::shell::{line, option};

/// What `server.ready` warns of in development where it takes each caller's word: whoever holds its
/// token is taken for whom it says it is, so the server is for this machine alone.
const BELIEVING: &str =
    "DEVELOPMENT MODE: takes each caller's word for who it is; never expose this server";

/// What `server.ready` warns of in development where an issuer's token names each caller: no
/// caller's word is taken, and a development server is still for this machine alone.
const DEVELOPING: &str = "DEVELOPMENT MODE: never expose this server";

/// What `server.ready` warns of in production where A2A's clients call an address of plain HTTP.
const PLAIN: &str = "A2A's clients call `a2a.public_url` over plain HTTP: the token each call carries can be read on the way";

/// Who a server with development's identity takes a caller to be: the principal its call states,
/// believed in development alone.
const IDENTITY: &str = "stated by the caller: development";

/// Who a server with `oidc` takes a caller to be: the principal an issuer's token names.
const ISSUED: &str = "named by an issuer's token: oidc";

/// What the ready line's start of a session does, at a role the settings declare.
const STARTED: &str = "Start a session at this server";

/// The role that the ready line's start names where the settings declare none, for an agent to put
/// its own in the place of.
const ANY_ROLE: &str = "agent";

/// What the ready line's start of a session does where the settings declare no role: what an agent
/// changes in it, then when each names its own role, since a role may stand that the space's owner
/// declared by a `rule`.
const OWN: &str = "Start a session at this server; put your agent's own role in place of `agent`: where the space's owner has declared no role, each agent names its own";

/// What the ready line says of `munus register --help`, where the settings declare roles and none
/// whose seats are its keys.
const SHOWN: &str = "See how a session starts at this server";

/// What the ready line of a server that keeps its token nowhere says of `munus serve --help`: the
/// move first, with a command that runs, then why.
const UNKEPT: &str = "Start a server that keeps its token, in the background: `munus serve --data data --port 0`; its first line offers the `munus register` that reaches it. This server keeps its token nowhere, so no `munus register` reaches it";

/// What `server.ready` says: the mode and its warning, the address a client
/// calls, the one A2A's clients call where it serves A2A, the space and its owner, where what is served is kept, the clock,
/// who a caller is taken to be, and the token.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Ready, Serve, Token};
///
/// let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
/// let serve = Serve::read(&serde_json::Map::new(), |_| Ok(token.clone()))?;
/// let ready = Event::Ready(Ready::new(&serve, 7117, Some(7118)));
/// assert_eq!(ready.value()["api"], "http://127.0.0.1:7117");
/// assert_eq!(ready.value()["a2a"], "http://127.0.0.1:7118");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The start, at the ports it listens on.
    start: Box<Serve>,
    /// Whether its token is kept for its address, where a command finds it by its port alone.
    found: bool,
}

impl Ready {
    /// Returns what `server.ready` says of `serve`, listening at `port`, and serving A2A at `a2a`
    /// where it does: the start's own, or the one the system chose for `0`.
    #[must_use]
    pub fn new(serve: &Serve, port: u16, a2a: Option<u16>) -> Self {
        Self {
            start: Box::new(serve.at(port, a2a)),
            found: false,
        }
    }

    /// Returns the same line of a server whose token is kept for its address, as
    /// [`Address`](crate::serve::Address) keeps it, so that a command finds it by its port alone.
    #[must_use]
    pub const fn found_by_port(mut self) -> Self {
        self.found = true;
        self
    }

    /// Writes the event's fields into `value`, in their order: its warning in development, as its
    /// identity has it, and in production where A2A's clients call over plain HTTP; the address they call where it serves
    /// A2A; and its token or its issuers as its identity has.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        let start = &self.start;
        value.insert("mode".to_owned(), json!(start.mode().word()));
        let warning = match (start.mode(), start.identity(), start.a2a()) {
            (Mode::Development, Identity::Development(_), _) => Some(BELIEVING),
            (Mode::Development, Identity::Issuers(_), _) => Some(DEVELOPING),
            (Mode::Production, _, Some(a2a)) if a2a.plain() => Some(PLAIN),
            (Mode::Production, _, Some(_) | None) => None,
        };
        if let Some(warning) = warning {
            value.insert("warning".to_owned(), json!(warning));
        }
        value.insert("api".to_owned(), json!(api(start.address())));
        if let Some(a2a) = start.a2a() {
            value.insert("a2a".to_owned(), json!(a2a.base(a2a.port)));
        }
        value.insert("space".to_owned(), json!(start.space()));
        value.insert("owner".to_owned(), json!(start.owner()));
        stored(value, start.storage());
        value.insert("clock".to_owned(), json!(start.clock().name()));
        let identity = match start.identity() {
            Identity::Development(_) => IDENTITY,
            Identity::Issuers(_) => ISSUED,
        };
        value.insert("identity".to_owned(), json!(identity));
        start.identity().written(value);
        if !start.charter().is_empty() {
            value.insert("charter".to_owned(), json!(start.charter().digest()));
        }
        let next = self.next();
        if !next.is_empty() {
            value.insert("next_actions".to_owned(), json!(next));
        }
    }

    /// Returns what the ready line offers next, in development: where it keeps its token, in a data
    /// directory, named whole so that it runs from any folder, or for its address, which its port
    /// names, the start of a session at this server, every value that the start would otherwise
    /// take from its shell named, its role among them: the first of the roles the settings declare
    /// whose seats are its keys, in the order of their names; where they declare none, `agent`, for
    /// each agent to put its own in its place; and where they declare roles and none is keyed, the
    /// help of `register`, since a start takes a keyed seat.
    /// Where it keeps its token nowhere, the help of `serve`, which shows `--data`, with what an
    /// agent at the command line can and cannot do. Nothing in production, where a session's
    /// credential is its issuer's.
    fn next(&self) -> Vec<Value> {
        let start = &self.start;
        if start.mode() != Mode::Development {
            return Vec::new();
        }
        let data = (start.storage().directory()).map(|directory| shown(&whole(directory)));
        if data.is_none() && !self.found {
            return vec![offer(&line(["serve", HELP]), UNKEPT)];
        }
        let port = start.address().port().to_string();
        let roles = start.charter().roles();
        let keyed = roles.iter().find(|role| role.scope == "key");
        let (role, description) = match (keyed, roles.is_empty()) {
            (Some(role), _) => (role.name.as_str(), STARTED),
            (None, true) => (ANY_ROLE, OWN),
            (None, false) => return vec![offer(&line(["register", HELP]), SHOWN)],
        };
        let options: Vec<(&str, &str)> = [("role", role)]
            .into_iter()
            .chain(data.as_deref().map(|data| ("data", data)))
            .chain([("port", port.as_str()), ("space", start.space())])
            .collect();
        vec![offer(&command(&["register"], &options), description)]
    }
}

/// Returns the literal command `munus` with `words`, then each option of `options` with its
/// value.
fn command(words: &[&str], options: &[(&str, &str)]) -> String {
    let options = (options.iter()).flat_map(|(name, value)| option(name, value));
    line(words.iter().map(|word| (*word).to_owned()).chain(options))
}

/// Returns the next action that runs `command`, as `description` says.
fn offer(command: &str, description: &str) -> Value {
    json!({ "command": command, "description": description })
}

/// Returns `directory` whole, against the folder the server was started in, as it was given and
/// with no link followed: a path the line gave from that folder reaches the same directory from
/// any other; as it was given where it cannot be made whole.
fn whole(directory: &Path) -> PathBuf {
    std::path::absolute(directory).unwrap_or_else(|_| directory.to_owned())
}
