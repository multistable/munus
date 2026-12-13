// SPDX-License-Identifier: Apache-2.0
//! The settings' one table, [`SETTINGS`]: each setting's path, the kind of value it takes, its
//! default and production's own where it differs, the variable that sets it and the option of
//! the line that sets it. Reading, checking, showing, the schema and the reference page all read
//! this table, so no setting can be known to one of them and not to another.

use std::net::{IpAddr, Ipv4Addr};

use serde_json::{Map, Value, json};

use crate::bound::{ARGUMENT, DIRECTORY};

/// The kind of value a setting takes, which reads a value of a file, a variable or an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One of these words.
    Word(&'static [&'static str]),
    /// A port: an integer from 0 to 65,535.
    Port,
    /// An IPv4 address, written as `127.0.0.1`.
    Address,
    /// A name: a text of 1 to [`ARGUMENT`] characters.
    Name,
    /// A directory: a path of 1 to [`DIRECTORY`] characters.
    Directory,
    /// A file: a path of 1 to [`DIRECTORY`] characters.
    File,
    /// Ranges of addresses: a list of at most 32 texts, each an IPv4 or IPv6 address, or a range
    /// of them in CIDR, as `10.0.0.0/8`.
    Ranges,
    /// The issuers of tokens a server trusts: a list of 1 to [`ISSUERS`] tables, each of
    /// `issuer`, `jwks`, `audience` and `prefix`, as [`ISSUER`] gives them, and `org` where it is
    /// named.
    Issuers,
}

/// The most issuers a server trusts.
pub const ISSUERS: usize = 8;

/// The longest `iss` and key set's address, in characters.
const ADDRESS: usize = 1_024;

/// The longest prefix, in characters.
const PREFIX: usize = 32;

/// The keys of an issuer's table, each with the longest text it takes.
pub const ISSUER: [(&str, usize); 4] = [
    ("issuer", ADDRESS),
    ("jwks", ADDRESS),
    ("audience", ARGUMENT),
    ("prefix", PREFIX),
];

/// The key of an issuer's table that may be left out, the organisation its tokens must name, with
/// the longest text it takes.
pub const ORG: (&str, usize) = ("org", ARGUMENT);

/// Whether `prefix` is a prefix of an issuer's subjects: a lowercase letter, then lowercase
/// letters, digits and `-`, so that `<prefix>:<sub>` is read back one way.
fn prefixed(prefix: &str) -> bool {
    let mut bytes = prefix.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Returns `value` where it is an issuer's table: each key of [`ISSUER`], and [`ORG`] or not, and
/// no other, each a text of 1 to its longest characters, its prefix [`prefixed`].
fn issuer(value: &Value) -> Option<Value> {
    let table = value.as_object()?;
    let (org, longest) = ORG;
    let text = |key: &str, longest: usize| {
        (table.get(key).and_then(Value::as_str))
            .is_some_and(|text| (1..=longest).contains(&text.chars().count()))
    };
    let held = table.len() == ISSUER.len() + usize::from(table.contains_key(org))
        && ISSUER.iter().all(|(key, longest)| text(key, *longest))
        && (!table.contains_key(org) || text(org, longest))
        && table
            .get("prefix")
            .and_then(Value::as_str)
            .is_some_and(prefixed);
    held.then(|| value.clone())
}

/// The most ranges a setting of ranges names.
pub const RANGES: usize = 32;

/// Whether `text` is an IPv4 or IPv6 address, or a range of them in CIDR.
fn ranged(text: &str) -> bool {
    let (address, length) = match text.split_once('/') {
        Some((address, length)) => (address, Some(length)),
        None => (text, None),
    };
    let most = match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => 32,
        Ok(IpAddr::V6(_)) => 128,
        Err(_) => return false,
    };
    length.is_none_or(|length| {
        !length.starts_with('+') && length.parse::<u8>().is_ok_and(|length| length <= most)
    })
}

impl Kind {
    /// Returns what the kind takes, as a refusal's change says it, as ``one of `system`, `held` ``.
    #[must_use]
    pub fn takes(self) -> String {
        match self {
            Self::Word(words) => format!(
                "one of {}",
                (words.iter().map(|word| format!("`{word}`")))
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
            Self::Port => "an integer from 0 to 65535".to_owned(),
            Self::Address => "an IPv4 address, as `127.0.0.1`".to_owned(),
            Self::Name => format!("a text of 1 to {ARGUMENT} characters"),
            Self::Directory | Self::File => format!("a path of 1 to {DIRECTORY} characters"),
            Self::Ranges => format!(
                "a list of at most {RANGES} texts, each an IPv4 or IPv6 address or a range of them in CIDR, as `10.0.0.0/8`"
            ),
            Self::Issuers => format!(
                "a list of 1 to {ISSUERS} tables, each of `issuer`, `jwks`, `audience` and `prefix`, and `org` or not, the first two texts of 1 to {ADDRESS} characters, `audience` and `org` of 1 to {ARGUMENT}, and `prefix` a lowercase letter then up to {} lowercase letters, digits and `-`",
                PREFIX - 1
            ),
        }
    }

    /// Returns the value that `text` gives, as a variable or a default writes it, or none where
    /// the kind does not take it.
    #[must_use]
    pub fn text(self, text: &str) -> Option<Value> {
        match self {
            Self::Port => text.parse::<u16>().ok().map(Value::from),
            Self::Ranges | Self::Issuers => serde_json::from_str(text)
                .ok()
                .and_then(|value| self.value(&value)),
            Self::Word(_) | Self::Address | Self::Name | Self::Directory | Self::File => {
                self.value(&Value::from(text))
            }
        }
    }

    /// Returns `value`, a value of a file or of the line, where the kind takes it, or none.
    #[must_use]
    pub fn value(self, value: &Value) -> Option<Value> {
        let counted = |most: usize| {
            value
                .as_str()
                .filter(|text| (1..=most).contains(&text.chars().count()))
                .map(Value::from)
        };
        match self {
            Self::Word(words) => value
                .as_str()
                .filter(|text| words.contains(text))
                .map(Value::from),
            Self::Port => value
                .as_u64()
                .and_then(|port| u16::try_from(port).ok())
                .map(Value::from),
            Self::Address => value
                .as_str()
                .filter(|text| text.parse::<Ipv4Addr>().is_ok())
                .map(Value::from),
            Self::Name => counted(ARGUMENT),
            Self::Directory | Self::File => counted(DIRECTORY),
            Self::Ranges => value
                .as_array()
                .filter(|ranges| ranges.len() <= RANGES)
                .filter(|ranges| (ranges.iter()).all(|range| range.as_str().is_some_and(ranged)))
                .map(|_| value.clone()),
            Self::Issuers => value
                .as_array()
                .filter(|issuers| (1..=ISSUERS).contains(&issuers.len()))
                .and_then(|issuers| issuers.iter().map(issuer).collect::<Option<Vec<_>>>())
                .map(Value::Array),
        }
    }

    /// Returns the kind's schema, as JSON Schema writes it, its description aside.
    #[must_use]
    pub fn schema(self) -> Value {
        match self {
            Self::Word(words) => json!({ "type": "string", "enum": words }),
            Self::Port => json!({ "type": "integer", "minimum": 0, "maximum": u16::MAX }),
            Self::Address => json!({ "type": "string", "format": "ipv4" }),
            Self::Name => json!({ "type": "string", "minLength": 1, "maxLength": ARGUMENT }),
            Self::Directory | Self::File => {
                json!({ "type": "string", "minLength": 1, "maxLength": DIRECTORY })
            }
            Self::Issuers => {
                let properties: Map<String, Value> = (ISSUER.iter().chain([&ORG]))
                    .map(|(key, longest)| {
                        let text = if *key == "prefix" {
                            json!({ "type": "string", "minLength": 1, "maxLength": longest, "pattern": "^[a-z][a-z0-9-]*$" })
                        } else {
                            json!({ "type": "string", "minLength": 1, "maxLength": longest })
                        };
                        ((*key).to_owned(), text)
                    })
                    .collect();
                json!({
                    "type": "array",
                    "minItems": 1,
                    "maxItems": ISSUERS,
                    "items": {
                        "type": "object",
                        "properties": properties,
                        "required": ISSUER.map(|(key, _)| key),
                        "additionalProperties": false
                    }
                })
            }
            Self::Ranges => json!({
                "type": "array",
                "maxItems": RANGES,
                "items": { "type": "string", "minLength": 1 }
            }),
        }
    }
}

/// How the line sets a setting: by no option, by an option that takes its value, or by an option
/// whose presence gives it one value, as `--data` gives the store's kind `directory`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// No option of the line sets it.
    None,
    /// The option of this name takes its value.
    Takes(&'static str),
    /// The option of this name, given any value, gives it this one.
    Implied(&'static str, &'static str),
}

/// One setting: its path, the kind of value it takes, its default and production's own, the
/// variable and the option that set it, and what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its path, as the file nests it and a refusal names it: `listen.port`.
    pub path: &'static str,
    /// The kind of value it takes.
    pub kind: Kind,
    /// Its default, as a variable writes it, or none where it has no value unless one is given.
    pub default: Option<&'static str>,
    /// Production's own default, where it differs from [`Setting::default`].
    pub production: Option<&'static str>,
    /// The variable that sets it.
    pub variable: &'static str,
    /// How the line sets it.
    pub line: Line,
    /// What it says, as the schema and the reference page give it.
    pub about: &'static str,
}

/// The words of `mode`.
pub const MODES: &[&str] = &["development", "production"];

/// The words of `clock`.
pub const CLOCKS: &[&str] = &["system", "held"];

/// The words of `store.kind`.
pub const STORES: &[&str] = &["memory", "directory"];

/// The words of `identity.kind`.
pub const IDENTITIES: &[&str] = &["development", "oidc"];

/// The one address development listens on.
pub const LOOPBACK: &str = "127.0.0.1";

/// Every setting, in the order the reference page and `munus config show` give them, and the
/// order a start checks them in.
pub const SETTINGS: [Setting; 12] = [
    Setting {
        path: "mode",
        kind: Kind::Word(MODES),
        default: Some("development"),
        production: None,
        variable: "MUNUS_MODE",
        line: Line::Takes("mode"),
        about: "How the server runs: `development`, on this machine alone; or `production`, which listens where `listen.address` says and knows each call's principal from an issuer's token alone.",
    },
    Setting {
        path: "listen.address",
        kind: Kind::Address,
        default: Some(LOOPBACK),
        production: Some("0.0.0.0"),
        variable: "MUNUS_LISTEN_ADDRESS",
        line: Line::None,
        about: "The IPv4 address the server listens on. Development listens on `127.0.0.1` alone, which no other machine reaches.",
    },
    Setting {
        path: "listen.port",
        kind: Kind::Port,
        default: Some("7117"),
        production: None,
        variable: "MUNUS_LISTEN_PORT",
        line: Line::Takes("port"),
        about: "The port the server listens on; `0` lets the system choose one, which `server.ready` gives.",
    },
    Setting {
        path: "space",
        kind: Kind::Name,
        default: Some("dev"),
        production: None,
        variable: "MUNUS_SPACE",
        line: Line::Takes("space"),
        about: "The one space served.",
    },
    Setting {
        path: "owner",
        kind: Kind::Name,
        default: Some("owner"),
        production: None,
        variable: "MUNUS_OWNER",
        line: Line::Takes("owner"),
        about: "The principal who owns the space; with `oidc`, one that an issuer's token names, `<prefix>:<sub>`.",
    },
    Setting {
        path: "clock",
        kind: Kind::Word(CLOCKS),
        default: Some("system"),
        production: None,
        variable: "MUNUS_CLOCK",
        line: Line::Takes("clock"),
        about: "What the server takes its time from: the system's clock, or `held`, one that only a call moves, which development alone allows.",
    },
    Setting {
        path: "store.kind",
        kind: Kind::Word(STORES),
        default: Some("memory"),
        production: None,
        variable: "MUNUS_STORE_KIND",
        line: Line::Implied("data", "directory"),
        about: "Where what is served is kept: in `memory`, lost at a stop, which development alone allows; or in the `directory` that `store.data` names. The line's `--data` sets it to `directory`.",
    },
    Setting {
        path: "store.data",
        kind: Kind::Directory,
        default: None,
        production: None,
        variable: "MUNUS_STORE_DATA",
        line: Line::Takes("data"),
        about: "The directory that keeps the store and the development token, made when it is missing; named where `store.kind` is `directory`, and only there.",
    },
    Setting {
        path: "identity.kind",
        kind: Kind::Word(IDENTITIES),
        default: Some("development"),
        production: None,
        variable: "MUNUS_IDENTITY_KIND",
        line: Line::None,
        about: "How a call's principal is known: `development`, the principal each call states, believed, with the development token, which development alone allows; or `oidc`, from a token that an issuer of `identity.issuers` signed, its principal `<prefix>:<sub>`.",
    },
    Setting {
        path: "identity.issuers",
        kind: Kind::Issuers,
        default: None,
        production: None,
        variable: "MUNUS_IDENTITY_ISSUERS",
        line: Line::None,
        about: "The issuers whose tokens `oidc` takes, named there and only there, in the file as `[[identity.issuers]]` tables, or the variable as a JSON list of them: each its `iss`, exactly; `jwks`, the address of its keys, `https`, or `http` on `127.0.0.1` or `localhost`; the `audience` its tokens must name; the `prefix` its subjects are named under, of its own; and, for a platform's issuer, which mints the plane's token for people, operators and runs, `org`, the organisation its tokens must name, the space's. A workload's issuer names none, and its tokens assert no run.",
    },
    Setting {
        path: "doors.allow",
        kind: Kind::Ranges,
        default: Some(r#"["127.0.0.1"]"#),
        production: Some("[]"),
        variable: "MUNUS_DOORS_ALLOW",
        line: Line::None,
        about: "The addresses that are not public which a door's bell may reach, beside every public one: in the file a list of addresses and ranges in CIDR, in the variable the same list as JSON. Development allows this machine's `127.0.0.1`; production none, so a door inside its network is named here, as `10.0.0.0/8`. A cloud's metadata services are never reached, whatever this names.",
    },
    Setting {
        path: "doors.token",
        kind: Kind::File,
        default: None,
        production: None,
        variable: "MUNUS_DOORS_TOKEN",
        line: Line::None,
        about: "The file of the workload's token that each bell carries as `authorization: Bearer`, read again at every bell, as a projected token is rotated; with none, a bell carries no token. A start is refused where the file cannot be read or holds no token.",
    },
];

/// Returns the setting at `path`, or none where no setting is there.
#[must_use]
pub fn setting(path: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|setting| setting.path == path)
}

/// Returns the tables that hold settings, as a file nests them: `listen`, `store`, `identity`.
#[must_use]
pub fn tables() -> Vec<&'static str> {
    let mut tables: Vec<&str> = Vec::new();
    for table in SETTINGS
        .iter()
        .filter_map(|setting| setting.path.split_once('.').map(|(table, _)| table))
    {
        if !tables.contains(&table) {
            tables.push(table);
        }
    }
    tables
}
