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

/// What `server.ready` warns of, in every start in development: a development server is for this
/// machine alone.
const WARNING: &str = "DEVELOPMENT MODE: never expose this server";

/// What `server.ready` warns of in production where A2A's clients call an address of plain HTTP.
const PLAIN: &str = "A2A's clients call `a2a.public_url` over plain HTTP: the token each call carries can be read on the way";

/// Who a server with development's identity takes a caller to be: the principal its call states,
/// believed in development alone.
const IDENTITY: &str = "stated by the caller: development";

/// Who a server with `oidc` takes a caller to be: the principal an issuer's token names.
const ISSUED: &str = "named by an issuer's token: oidc";

/// What the ready line's start of a session does.
const STARTED: &str = "Start a session at this server";

/// What the ready line of a server that keeps its token nowhere says of `munus serve --help`: the
/// move first, then why.
const UNKEPT: &str = "Start the server again with `--data <dir>` to act from the command line: a session's start reads the token kept there, and this server keeps its token nowhere, so no `munus register` reaches it";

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
}

impl Ready {
    /// Returns what `server.ready` says of `serve`, listening at `port`, and serving A2A at `a2a`
    /// where it does: the start's own, or the one the system chose for `0`.
    #[must_use]
    pub fn new(serve: &Serve, port: u16, a2a: Option<u16>) -> Self {
        Self {
            start: Box::new(serve.at(port, a2a)),
        }
    }

    /// Writes the event's fields into `value`, in their order: its warning in development, and in
    /// production where A2A's clients call over plain HTTP; the address they call where it serves
    /// A2A; and its token or its issuers as its identity has.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        let start = &self.start;
        value.insert("mode".to_owned(), json!(start.mode().word()));
        let warning = match (start.mode(), start.a2a()) {
            (Mode::Development, _) => Some(WARNING),
            (Mode::Production, Some(a2a)) if a2a.plain() => Some(PLAIN),
            (Mode::Production, Some(_) | None) => None,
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
        if let Some(next) = self.next() {
            value.insert("next_actions".to_owned(), json!([next]));
        }
    }

    /// Returns what the ready line offers next, in development: the start of a session at this
    /// server, every value that the start would otherwise take from its shell named, where it keeps
    /// its token in a data directory, named whole, so that the start runs from any folder; where it
    /// keeps it nowhere, the help of `serve`, which shows `--data`, with what an agent at the
    /// command line can and cannot do. None in production, where a session's credential is its
    /// issuer's.
    fn next(&self) -> Option<Value> {
        let start = &self.start;
        if start.mode() != Mode::Development {
            return None;
        }
        let (command, description) = match start.storage().directory() {
            Some(directory) => {
                let port = start.address().port().to_string();
                let data = shown(&whole(directory));
                let words = [
                    ("data", data.as_str()),
                    ("port", &port),
                    ("space", start.space()),
                ];
                let options = words
                    .into_iter()
                    .flat_map(|(name, value)| option(name, value));
                let words: Vec<String> =
                    ["register".to_owned()].into_iter().chain(options).collect();
                (line(words), STARTED)
            }
            None => (line(["serve", HELP]), UNKEPT),
        };
        Some(json!({ "command": command, "description": description }))
    }
}

/// Returns `directory` whole, against the folder the server was started in, as it was given and
/// with no link followed: a path the line gave from that folder reaches the same directory from
/// any other; as it was given where it cannot be made whole.
fn whole(directory: &Path) -> PathBuf {
    std::path::absolute(directory).unwrap_or_else(|_| directory.to_owned())
}
