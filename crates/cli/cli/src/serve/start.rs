// SPDX-License-Identifier: Apache-2.0
//! The start: what a server serves, made from its settings once they are read
//! and checked (`super::settings`), or read back from the start that the
//! leaf's result gives.
//!
//! In development the address is [`LOOPBACK`], and nothing else, since the
//! settings' check refuses any other there; production listens where its
//! settings say. A call's principal is known by development's identity, the
//! development token and the principal the call states, or by the issuers of
//! tokens that `oidc` names ([`Identity`]); production takes the second alone.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::a2a::A2a;
use super::identity::Identity;
use super::settings::{Charter, Kind, Layers, Mode, Settings};
use super::store::{self, Storage, shown, stored};
use super::{Token, locked};
use crate::Error;
use crate::command::Postgres;

/// The one address a development server listens on: this machine's own, which no other machine reaches.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::serve::LOOPBACK.is_loopback());
/// ```
pub const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// The port a development server listens on when the line gives none.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::PORT, 7117);
/// ```
pub const PORT: u16 = 7117;

/// The space served when the line names none.
pub(crate) const SPACE: &str = "dev";

/// The space's owner when the line names none.
pub(crate) const OWNER: &str = "owner";

/// What a development server takes its time from.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Clock::Held.name(), "held");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The system's own clock.
    System,
    /// A clock held still, which only a call moves: development alone allows it.
    Held,
}

impl Clock {
    /// Every clock's name, in the order of the sum, as `--clock` takes it.
    pub const NAMES: [&'static str; 2] = [Self::System.name(), Self::Held.name()];

    /// Returns the clock's name, as `--clock` takes it and a start says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Held => "held",
        }
    }

    /// Returns the clock that `name` names.
    fn named(name: &str) -> Option<Self> {
        [Self::System, Self::Held]
            .into_iter()
            .find(|clock| clock.name() == name)
    }
}

/// A server's start: its mode, the address it listens on, the one space it serves, its owner,
/// its clock, where it keeps what it serves, how it knows a call's principal, the roles its
/// settings declare, and how it serves A2A, where it does.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Clock, Serve, Storage, Token};
///
/// let args = serde_json::from_value(serde_json::json!({ "port": 0, "clock": "held" }))?;
/// let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
/// let serve = Serve::read(&args, |_| Ok(token.clone()))?;
/// assert_eq!((serve.address().port(), serve.clock()), (0, Clock::Held));
/// assert_eq!((serve.space(), serve.owner(), serve.storage()), ("dev", "owner", &Storage::Memory));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Serve {
    mode: Mode,
    address: Ipv4Addr,
    port: u16,
    drain: u64,
    clock: Clock,
    space: String,
    owner: String,
    storage: Storage,
    identity: Identity,
    doors: Doors,
    charter: Charter,
    a2a: Option<A2a>,
}

/// How a server rings a registration's door: the addresses that are not public which a bell may
/// reach, and the file of the token each bell carries, where there is one.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::Doors;
///
/// let doors = Doors { allow: vec!["127.0.0.1".to_owned()], token: None };
/// assert_eq!(doors.allow, ["127.0.0.1"]);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doors {
    /// The ranges, each an address or a range in CIDR, as `doors.allow` names them.
    pub allow: Vec<String>,
    /// The file of the workload's token, as `doors.token` names it.
    pub token: Option<PathBuf>,
}

impl Doors {
    /// Returns the doors as the start's value writes them: `allow`, and `token` where there is
    /// one.
    fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("allow".to_owned(), json!(self.allow));
        if let Some(token) = &self.token {
            value.insert("token".to_owned(), json!(shown(token)));
        }
        Value::Object(value)
    }

    /// Returns the doors that `value`, as the start's value writes them, gives.
    fn read(value: &Value) -> Option<Self> {
        let allow = (value.get("allow")?.as_array()?.iter())
            .map(|range| range.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        let token = match value.get("token") {
            Some(token) => Some(PathBuf::from(token.as_str()?)),
            None => None,
        };
        Some(Self { allow, token })
    }
}

impl Serve {
    /// Returns the start that `args` give alone, the arguments of a line of `serve`, read as
    /// its settings over their defaults with no variable, and checked, with the token that
    /// `token` makes or keeps for where it stores.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] when the arguments give settings that are refused, as the leaf would
    /// refuse them; and what `token` gives.
    pub fn read(
        args: &Map<String, Value>,
        token: impl FnOnce(&Storage) -> Result<Token, Error>,
    ) -> Result<Self, Error> {
        let layers = Layers {
            options: args,
            variables: &|_| None,
            directory: None,
        };
        let settings = Settings::layered(&layers).map_err(|_| Error::Json)?;
        settings.check().map_err(|_| Error::Json)?;
        Self::of(&settings, token)
    }

    /// Returns the start that `settings` give, which their check has passed, with the token that
    /// `token` makes or keeps for where it stores where its identity is development's, and the
    /// issuers its settings name where it is `oidc`; a directory keeps its token either way.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] when a setting the start reads has no value of its kind, which the
    /// settings' table gives every one of them, so a fault of the program; and what `token`
    /// gives.
    pub fn of(
        settings: &Settings,
        token: impl FnOnce(&Storage) -> Result<Token, Error>,
    ) -> Result<Self, Error> {
        let text = |path: &str| settings.text(path).map(str::to_owned).ok_or(Error::Json);
        let clock = Clock::named(&text("clock")?).ok_or(Error::Json)?;
        let storage = match settings.text("store.kind") {
            Some("directory") => Storage::Directory(PathBuf::from(text("store.data")?)),
            Some("postgres") => Storage::Postgres(Box::new(Postgres::of(settings)?)),
            Some(_) | None => Storage::Memory,
        };
        let identity = match settings.text("identity.kind") {
            // A directory orders the starts on it by the lock of a file; with an issuer's
            // identity it keeps no token for it, which would let no call in, but an empty file
            // named for what it is.
            Some("oidc") => {
                if let Some(directory) = storage.directory() {
                    locked(directory)?;
                }
                Identity::Issuers(settings.issuers())
            }
            Some(_) | None => Identity::Development(token(&storage)?),
        };
        Ok(Self {
            mode: settings.mode(),
            address: settings.address(),
            port: settings.port(),
            drain: settings.drain(),
            clock,
            space: text("space")?,
            owner: text("owner")?,
            storage,
            identity,
            doors: Doors {
                allow: settings.allowed(),
                token: settings.text("doors.token").map(PathBuf::from),
            },
            charter: settings.charter(),
            a2a: A2a::of(settings),
        })
    }

    /// Returns the start that `start`, the leaf's result under `serve`, gives, with `token`, the
    /// token its run made or kept where its identity is development's.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] where `start` is not of the result's shape, which the leaf's run never
    /// gives: a fault of the program.
    pub(super) fn shown(start: &Value, token: Option<Token>) -> Result<Self, Error> {
        let text = |key: &str| {
            (start.get(key).and_then(Value::as_str))
                .map(str::to_owned)
                .ok_or(Error::Json)
        };
        let api = text("api")?;
        let (address, port) = (api.strip_prefix("http://"))
            .and_then(|at| at.parse::<SocketAddrV4>().ok())
            .map(|at| (*at.ip(), at.port()))
            .ok_or(Error::Json)?;
        let mode = match text("mode")?.as_str() {
            "production" => Mode::Production,
            _ => Mode::Development,
        };
        let identity = Identity::shown(start, token)?;
        let storage = store::read(start)?;
        let drain = (start.get("drain").and_then(Value::as_u64)).ok_or(Error::Json)?;
        Ok(Self {
            mode,
            address,
            port,
            drain,
            clock: Clock::named(&text("clock")?).ok_or(Error::Json)?,
            space: text("space")?,
            owner: text("owner")?,
            storage,
            identity,
            doors: (start.get("doors").and_then(Doors::read)).ok_or(Error::Json)?,
            charter: Charter::shown(start.get("charter"))?,
            a2a: match start.get("a2a") {
                Some(a2a) => Some(A2a::read(a2a).ok_or(Error::Json)?),
                None => None,
            },
        })
    }

    /// Returns how long it serves on, its readiness failing, once `SIGTERM` stops it.
    #[must_use]
    pub const fn drain(&self) -> Duration {
        Duration::from_secs(self.drain)
    }

    /// Returns the mode it runs in.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Returns the address served: the loopback address in development, at the start's port.
    #[must_use]
    pub const fn address(&self) -> SocketAddrV4 {
        SocketAddrV4::new(self.address, self.port)
    }

    /// Returns the same start, listening at `port`, and serving A2A at `a2a`, where it does.
    #[must_use]
    pub(super) fn at(&self, port: u16, a2a: Option<u16>) -> Self {
        let mut start = self.clone();
        start.port = port;
        if let (Some(served), Some(port)) = (&mut start.a2a, a2a) {
            served.port = port;
        }
        start
    }

    /// Returns what the server takes its time from.
    #[must_use]
    pub const fn clock(&self) -> Clock {
        self.clock
    }

    /// Returns the one space served.
    #[must_use]
    pub fn space(&self) -> &str {
        &self.space
    }

    /// Returns the principal who owns the space.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Returns where what is served is kept.
    #[must_use]
    pub const fn storage(&self) -> &Storage {
        &self.storage
    }

    /// Returns how it knows a call's principal.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Returns how it rings a registration's door.
    #[must_use]
    pub const fn doors(&self) -> &Doors {
        &self.doors
    }

    /// Returns the roles its settings declare, which it applies before it listens.
    #[must_use]
    pub const fn charter(&self) -> &Charter {
        &self.charter
    }

    /// Returns how it serves A2A, none where it does not: production where its settings name no
    /// address clients call.
    #[must_use]
    pub const fn a2a(&self) -> Option<&A2a> {
        self.a2a.as_ref()
    }

    /// Returns the start as a value: its mode, its address, its space and owner, where it keeps
    /// what it serves, its clock, its token or its issuers, how it rings doors, its charter
    /// where its settings declare one, and how it serves A2A where it does, in that order.
    pub(super) fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("mode".to_owned(), json!(self.mode.word()));
        value.insert("api".to_owned(), json!(api(self.address())));
        value.insert("drain".to_owned(), json!(self.drain));
        value.insert("space".to_owned(), json!(self.space));
        value.insert("owner".to_owned(), json!(self.owner));
        stored(&mut value, &self.storage);
        value.insert("clock".to_owned(), json!(self.clock.name()));
        self.identity.written(&mut value);
        value.insert("doors".to_owned(), self.doors.value());
        if !self.charter.is_empty() {
            value.insert("charter".to_owned(), self.charter.value());
        }
        if let Some(a2a) = &self.a2a {
            value.insert("a2a".to_owned(), a2a.value());
        }
        Value::Object(value)
    }
}

/// Returns the address of the API at `address`, as a client calls it on this machine.
pub(super) fn api(address: SocketAddrV4) -> String {
    format!("http://{address}")
}

/// Returns the schema of the leaf's result: the start, under the key `serve`.
pub(super) fn result() -> Value {
    let text = json!({ "type": "string", "minLength": 1 });
    json!({
        "type": "object",
        "properties": {
            "serve": {
                "type": "object",
                "properties": {
                    "mode": { "enum": super::settings::MODES },
                    "api": { "type": "string", "pattern": "^http://[0-9]{1,3}(\\.[0-9]{1,3}){3}:[0-9]{1,5}$" },
                    "drain": { "type": "integer", "minimum": 0, "maximum": 120 },
                    "space": text,
                    "owner": text,
                    "storage": { "enum": Storage::NAMES },
                    "data": text,
                    "postgres": Postgres::schema(),
                    "clock": { "enum": Clock::NAMES },
                    "token": { "type": "string", "pattern": Token::PATTERN },
                    "issuers": Kind::Issuers.schema(),
                    "doors": {
                        "type": "object",
                        "properties": {
                            "allow": { "type": "array", "items": text },
                            "token": text
                        },
                        "required": ["allow"]
                    },
                    "charter": Charter::schema(),
                    "a2a": A2a::schema()
                },
                "required": ["mode", "api", "drain", "space", "owner", "storage", "clock", "doors"]
            }
        },
        "required": ["serve"]
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Map, Value, json};

    use super::{Clock, Serve, Storage};
    use crate::Error;
    use crate::serve::Token;

    /// A token for the tests, of the token's form.
    const TOKEN: &str = "dev_0123456789abcdef0123456789abcdef";

    /// Returns the start that `args` give, with the test's token, and where its token was asked for.
    fn read(args: Value) -> Result<(Serve, Storage), Error> {
        let args: Map<String, Value> = serde_json::from_value(args).unwrap();
        let mut asked = None;
        let serve = Serve::read(&args, |storage| {
            asked = Some(storage.clone());
            Token::read(TOKEN).ok_or(Error::Json)
        })?;
        Ok((serve, asked.unwrap()))
    }

    /// A line with no option starts the space `dev` of `owner` on `127.0.0.1:7117`, in memory,
    /// on the system's clock.
    ///
    /// Scenario: the arguments of `munus serve`, none, and a token that the test gives.
    ///
    /// Expected behavior:
    /// - the start's value is asserted whole: the mode `development`, the API at
    ///   `http://127.0.0.1:7117`, the space `dev`, the owner `owner`, the storage `memory`,
    ///   the clock `system`, the token, doors that may reach `127.0.0.1` with no token, and A2A at
    ///   port 7118, no caller named and its cards for anyone;
    /// - its token was asked for in memory.
    #[test]
    fn a_line_with_no_option_starts_the_defaults_on_the_loopback_address() {
        let (serve, asked) = read(json!({})).unwrap();
        assert_eq!(
            serve.value(),
            json!({
                "mode": "development",
                "api": "http://127.0.0.1:7117",
                "drain": 0,
                "space": "dev",
                "owner": "owner",
                "storage": "memory",
                "clock": "system",
                "token": TOKEN,
                "doors": { "allow": ["127.0.0.1"] },
                "a2a": { "port": 7118, "callers": {}, "public_cards": true }
            })
        );
        assert_eq!(asked, Storage::Memory);
    }

    /// Each option the line gives is the start's, and the address stays the loopback address.
    ///
    /// Scenario: the arguments of
    /// `munus serve --data kept --port 0 --clock held --space kit --owner ana`, and a token
    /// that the test gives.
    ///
    /// Expected behavior:
    /// - the address is `127.0.0.1:0`;
    /// - the clock is held, the space `kit`, the owner `ana`;
    /// - the storage is the directory `kept`, and the token was asked for there;
    /// - the start's value says the storage `directory` and the data `kept`, and the API at
    ///   `http://127.0.0.1:0`.
    #[test]
    fn each_option_is_the_start_s_and_the_address_stays_the_loopback_address() {
        let given =
            json!({ "data": "kept", "port": 0, "clock": "held", "space": "kit", "owner": "ana" });
        let (serve, asked) = read(given).unwrap();
        assert_eq!(serve.address().to_string(), "127.0.0.1:0");
        assert_eq!(
            (serve.clock(), serve.space(), serve.owner()),
            (Clock::Held, "kit", "ana")
        );
        let kept = Storage::Directory(PathBuf::from("kept"));
        assert_eq!((serve.storage(), &asked), (&kept, &kept));
        let value = serve.value();
        assert_eq!(
            (&value["storage"], &value["data"], &value["api"]),
            (
                &json!("directory"),
                &json!("kept"),
                &json!("http://127.0.0.1:0")
            )
        );
    }

    /// An argument of another type than the leaf declares is a fault of the program.
    ///
    /// Scenario: arguments that the reader would have refused, given to the start directly: a
    /// port of 65536, a port that is text, and a clock that is no clock.
    ///
    /// Expected behavior:
    /// - each is the fault `Error::Json`.
    #[test]
    fn an_argument_of_another_type_than_declared_is_a_fault() {
        for args in [
            json!({ "port": 65536 }),
            json!({ "port": "7117" }),
            json!({ "clock": "fast" }),
        ] {
            assert_eq!(read(args).err(), Some(Error::Json));
        }
    }
}
