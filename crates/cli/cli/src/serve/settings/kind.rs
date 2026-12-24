// SPDX-License-Identifier: Apache-2.0
//! The kinds of value a setting takes ([`Kind`]): what each takes, how it reads a value of a file,
//! a variable or the line, and its schema.

use std::net::{IpAddr, Ipv4Addr};

use serde_json::{Map, Value, json};

use super::{a2a, charter, limits, once};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::describe::told::{Told, listed};

/// The kind of value a setting takes, which reads a value of a file, a variable or an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One of these words, each with what it says.
    Word(&'static [Told]),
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
    /// The file of a secret: as [`File`](Self::File), and shown only where a file is there.
    SecretFile,
    /// Ranges of addresses: a list of at most 32 texts, each an IPv4 or IPv6 address, or a range
    /// of them in CIDR, as `10.0.0.0/8`.
    Ranges,
    /// The issuers of tokens a server trusts: a list of 1 to [`ISSUERS`] tables, each of
    /// `issuer`, `jwks`, `audience` and `prefix`, as [`ISSUER`] gives them, and `org` where it is
    /// named.
    Issuers,
    /// The roles the settings declare: a list of tables, each a role's five fields, as
    /// `charter::takes` says.
    Roles,
    /// The lines of §6.7 the settings set: a table from a line an owner sets to its value, as
    /// `limits::takes` says.
    Limits,
    /// The address of a database on Postgres: `postgresql://` or `postgres://`, then up to
    /// [`DIRECTORY`] characters in all.
    Database,
    /// A secret: a text of 1 to [`DIRECTORY`] characters, which nothing shows.
    Secret,
    /// An integer from the first to the second, each included.
    Between(u64, u64),
    /// `true` or `false`.
    Truth,
    /// An address that clients call, as `a2a::url` says: `https://` or `http://`, a host, and a
    /// path or none, up to [`DIRECTORY`] characters in all.
    Url,
    /// An address of a space, `<role>/<key>`, of up to [`ARGUMENT`] characters.
    Seat,
    /// A table of principals, each with the address it acts as, as `a2a::callers` says.
    Callers,
}

/// The beginnings an address of a database on Postgres takes.
pub const SCHEMES: [&str; 2] = ["postgresql://", "postgres://"];

/// The most issuers a server trusts.
pub const ISSUERS: usize = 8;

/// The longest `iss` and key set's address, in characters.
const ADDRESS: usize = 1_024;

/// The longest prefix, in characters.
const PREFIX: usize = 32;

/// The keys of an issuer's table, each with the longest text it takes and what it says, in the
/// words of `identity.issuers` and of the settings' page on a token an issuer signed.
pub const ISSUER: [(&str, usize, &str); 4] = [
    (
        "issuer",
        ADDRESS,
        "The issuer's `iss`, which a token's `iss` names exactly.",
    ),
    (
        "jwks",
        ADDRESS,
        "The address of the issuer's keys, `https`, or `http` on `127.0.0.1` or `localhost`, one of which a token's `kid` names.",
    ),
    (
        "audience",
        ARGUMENT,
        "What a token's `aud` must be for that issuer's tokens to be taken.",
    ),
    (
        "prefix",
        PREFIX,
        "The prefix the issuer's subjects are named under, of its own, so that a token's principal is `<prefix>:<sub>`.",
    ),
];

/// The key of an issuer's table that may be left out, the organisation its tokens must name, with
/// the longest text it takes and what it says.
pub const ORG: (&str, usize, &str) = (
    "org",
    ARGUMENT,
    "For a platform's issuer, which mints the plane's token for people, operators and runs, the organisation its tokens must name, the space's.",
);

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
    let (org, longest, _) = ORG;
    let text = |key: &str, longest: usize| {
        (table.get(key).and_then(Value::as_str))
            .is_some_and(|text| (1..=longest).contains(&text.chars().count()))
    };
    let held = table.len() == ISSUER.len() + usize::from(table.contains_key(org))
        && ISSUER.iter().all(|(key, longest, _)| text(key, *longest))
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
                (words.iter().map(|(word, _)| format!("`{word}`")))
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
            Self::Port => "an integer from 0 to 65535".to_owned(),
            Self::Address => "an IPv4 address, as `127.0.0.1`".to_owned(),
            Self::Name => format!("a text of 1 to {ARGUMENT} characters"),
            Self::Directory | Self::File | Self::SecretFile => {
                format!("a path of 1 to {DIRECTORY} characters")
            }
            Self::Ranges => format!(
                "a list of at most {RANGES} texts, each an IPv4 or IPv6 address or a range of them in CIDR, as `10.0.0.0/8`"
            ),
            Self::Issuers => format!(
                "a list of 1 to {ISSUERS} tables, each of `issuer`, `jwks`, `audience` and `prefix`, and `org` or not, the first two texts of 1 to {ADDRESS} characters, `audience` and `org` of 1 to {ARGUMENT}, and `prefix` a lowercase letter then up to {} lowercase letters, digits and `-`",
                PREFIX - 1
            ),
            Self::Roles => charter::takes(),
            Self::Limits => limits::takes(),
            Self::Database => format!(
                "an address of 1 to {DIRECTORY} characters that begins `postgresql://` or `postgres://`"
            ),
            Self::Secret => format!("a text of 1 to {DIRECTORY} characters"),
            Self::Between(least, most) => format!("an integer from {least} to {most}"),
            Self::Truth => "`true` or `false`".to_owned(),
            Self::Url => format!(
                "an address of at most {DIRECTORY} characters, `https://` or `http://`, then a host, and a path or none, with no user, query or fragment"
            ),
            Self::Seat => format!("an address `<role>/<key>` of at most {ARGUMENT} characters"),
            Self::Callers => a2a::called(),
        }
    }

    /// Returns the change a refused value needs, in words: what the kind takes, or, for the
    /// lines of §6.7, what is wrong with `given`, the value refused, where it can be read.
    #[must_use]
    pub fn wants(self, given: Option<&Value>) -> String {
        match (self, given) {
            (Self::Limits, Some(given)) => {
                limits::refusal(given).unwrap_or_else(|| format!("Give it {}.", self.takes()))
            }
            _ => format!("Give it {}.", self.takes()),
        }
    }

    /// Returns the change a value `text` of the variable `variable` needs, where the kind does not
    /// take it: for the lines of §6.7, what is wrong with it where it is read, and else to set it to
    /// what the kind takes, or to unset it.
    #[must_use]
    pub fn unset(self, variable: &str, text: &str) -> String {
        match once::read(text).filter(|_| self == Self::Limits) {
            Some(given) => self.wants(Some(&given)),
            None => format!("Set `{variable}` to {}, or unset it.", self.takes()),
        }
    }

    /// Returns the value that `text` gives, as a variable or a default writes it, or none where
    /// the kind does not take it.
    #[must_use]
    pub fn text(self, text: &str) -> Option<Value> {
        match self {
            Self::Port => text.parse::<u16>().ok().map(Value::from),
            Self::Between(..) => {
                (text.parse::<u64>().ok()).and_then(|number| self.value(&Value::from(number)))
            }
            Self::Ranges | Self::Issuers => serde_json::from_str(text)
                .ok()
                .and_then(|value| self.value(&value)),
            Self::Roles | Self::Limits | Self::Callers => {
                once::read(text).and_then(|value| self.value(&value))
            }
            Self::Truth => text.parse::<bool>().ok().map(Value::from),
            Self::Word(_)
            | Self::Address
            | Self::Name
            | Self::Directory
            | Self::File
            | Self::SecretFile
            | Self::Database
            | Self::Secret
            | Self::Url
            | Self::Seat => self.value(&Value::from(text)),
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
                .filter(|text| words.iter().any(|(word, _)| word == text))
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
            Self::Directory | Self::File | Self::SecretFile | Self::Secret => counted(DIRECTORY),
            Self::Database => counted(DIRECTORY).filter(|address| {
                (address.as_str())
                    .is_some_and(|address| SCHEMES.iter().any(|scheme| address.starts_with(scheme)))
            }),
            Self::Between(least, most) => value
                .as_u64()
                .filter(|number| (least..=most).contains(number))
                .map(Value::from),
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
            Self::Roles => charter::listed(value),
            Self::Limits => limits::listed(value),
            Self::Truth => value.as_bool().map(Value::from),
            Self::Url => value
                .as_str()
                .filter(|text| a2a::url(text))
                .map(Value::from),
            Self::Seat => value
                .as_str()
                .filter(|text| a2a::seat(text))
                .map(Value::from),
            Self::Callers => a2a::callers(value).then(|| value.clone()),
        }
    }

    /// Returns the kind's schema, as JSON Schema writes it, its description aside.
    #[must_use]
    pub fn schema(self) -> Value {
        match self {
            Self::Word(words) => listed(words),
            Self::Port => json!({ "type": "integer", "minimum": 0, "maximum": u16::MAX }),
            Self::Address => json!({ "type": "string", "format": "ipv4" }),
            Self::Name => json!({ "type": "string", "minLength": 1, "maxLength": ARGUMENT }),
            Self::Directory | Self::File | Self::SecretFile | Self::Secret => {
                json!({ "type": "string", "minLength": 1, "maxLength": DIRECTORY })
            }
            Self::Database => json!({
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY,
                "pattern": "^postgres(ql)?://"
            }),
            Self::Between(least, most) => {
                json!({ "type": "integer", "minimum": least, "maximum": most })
            }
            Self::Issuers => {
                let properties: Map<String, Value> = (ISSUER.iter().chain([&ORG]))
                    .map(|(key, longest, about)| {
                        let text = if *key == "prefix" {
                            json!({ "type": "string", "minLength": 1, "maxLength": longest, "pattern": "^[a-z][a-z0-9-]*$", "description": about })
                        } else {
                            json!({ "type": "string", "minLength": 1, "maxLength": longest, "description": about })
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
                        "required": ISSUER.map(|(key, _, _)| key),
                        "additionalProperties": false
                    }
                })
            }
            Self::Ranges => json!({
                "type": "array",
                "maxItems": RANGES,
                "items": { "type": "string", "minLength": 1 }
            }),
            Self::Roles => charter::schema(),
            Self::Limits => limits::schema(),
            Self::Truth => json!({ "type": "boolean" }),
            Self::Url => json!({
                "type": "string",
                "maxLength": DIRECTORY,
                "pattern": "^https?://[^/?#@\\s]+(/[^?#@\\s]*)?$"
            }),
            Self::Seat => a2a::seated(),
            Self::Callers => a2a::calling(),
        }
    }
}
