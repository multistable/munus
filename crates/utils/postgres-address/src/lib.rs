// SPDX-License-Identifier: Apache-2.0
//! The address of a Postgres database, read one way: its keys decoded, each given once, each one the store reads, and no password in it.
//!
//! An address is in one of the two forms libpq reads: `postgresql://…` (or `postgres://…`), its
//! user, host, port and database in its head and its other keys in its query; or `key=value`
//! pairs, a value quoted in `'` where it holds a space. [`read`] reads either into an [`Address`]:
//! each key decoded from `%XX` and in lower case, so that `SSLMODE`, `sslmode` and `ssl%6Dode` are
//! one key; and it refuses the address ([`Unread`]) where a key is given twice, in the query or in
//! the head and the query both, so that no two readers take different values of one key; where it
//! names a key the store does not read ([`KEYS`]); and where it holds a password, in its user's
//! part, which the driver takes to the first `@` of what the store hands it, or as the key
//! `password`, since an address is said where a password must not be. Every reader of an address,
//! the settings' check and the store alike, reads it through [`read`].
//!
//! [`Address::place`] says where it names its database ([`Place`]); [`Address::written`] writes it again for the driver, each key in lower case, leaving out the
//! keys its reader keeps for itself; [`redacted`] writes any text that may be an address with every
//! credential replaced, for a person to read, whether or not it reads as an address.

use std::fmt;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

mod place;
#[cfg(test)]
mod tests;

pub use place::Place;

/// The keys an address may name, beside its head's: those the store's driver takes and the store
/// reads, `sslrootcert` the store's own.
pub const KEYS: [&str; 16] = [
    "application_name",
    "connect_timeout",
    "dbname",
    "host",
    "hostaddr",
    "keepalives",
    "keepalives_idle",
    "keepalives_interval",
    "keepalives_retries",
    "options",
    "port",
    "sslmode",
    "sslrootcert",
    "target_session_attrs",
    "tcp_user_timeout",
    "user",
];

/// The beginnings of an address in the form of a URI.
const SCHEMES: [&str; 2] = ["postgresql://", "postgres://"];

/// What a credential is written as where it is redacted.
pub const HIDDEN: &str = "(hidden)";

/// What a value of the query is encoded from: all but a letter, a digit, `-`, `.`, `_`, `~` and `/`.
const VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'/');

/// Why an address was not read.
///
/// # Examples
///
/// ```
/// use munus_postgres_address::{Unread, read};
///
/// let twice = read("postgresql://munus@db/munus?sslmode=verify-full&SSLMODE=disable");
/// assert_eq!(twice, Err(Unread::Twice("sslmode".to_owned())));
/// let secret = ["made", "word"].join("-");
/// assert_eq!(read(&format!("postgresql://munus:{secret}@db/munus")), Err(Unread::Password));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It holds a password: in its user's part, or as the key `password`.
    Password,
    /// It gives this key twice, after decoding and case.
    Twice(String),
    /// It names this key, which the store does not read.
    Unknown(String),
    /// It is in neither form, or a part of it does not decode; the words say which.
    Malformed(String),
}

impl Unread {
    /// Returns what it found and what an address needs, in full sentences, naming no value.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Password => "the address holds a password, which an address must never hold, since an address is said where a password must not be".to_owned(),
            Self::Twice(key) => format!("the address gives the key `{key}` twice, after decoding and case, and each key is given once"),
            Self::Unknown(key) => format!("the address names the key `{key}`, which the store does not read"),
            Self::Malformed(why) => format!("the address does not read: {why}"),
        }
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.words())
    }
}

impl std::error::Error for Unread {}

/// An address, as [`read`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The head of an address in the form of a URI, as it was given; none in the form `key=value`.
    head: Option<String>,
    /// Its keys, decoded and in lower case, each with its value decoded, in the order given.
    pairs: Vec<(String, String)>,
}

impl Address {
    /// Returns the value of the key `key`, decoded, where the address gives it outside its head.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        (self.pairs.iter())
            .find(|(named, _)| named == key)
            .map(|(_, value)| value.as_str())
    }

    /// Returns whether it is in the form of a URI, not `key=value`.
    #[must_use]
    pub const fn is_uri(&self) -> bool {
        self.head.is_some()
    }

    /// Returns it written again, for the driver, without the keys in `leaving`: its head as it was
    /// given, then each key in lower case with its value encoded again; or each `key='value'`.
    #[must_use]
    pub fn written(&self, leaving: &[&str]) -> String {
        let kept = || (self.pairs.iter()).filter(|(key, _)| !leaving.contains(&key.as_str()));
        let Some(head) = &self.head else {
            let pairs: Vec<String> = kept()
                .map(|(key, value)| {
                    let quoted = value.replace('\\', "\\\\").replace('\'', "\\'");
                    format!("{key}='{quoted}'")
                })
                .collect();
            return pairs.join(" ");
        };
        let query: Vec<String> = kept()
            .map(|(key, value)| format!("{key}={}", utf8_percent_encode(value, VALUE)))
            .collect();
        if query.is_empty() {
            head.clone()
        } else {
            format!("{head}?{}", query.join("&"))
        }
    }
}

/// Reads `text`, an address in the form `postgresql://…` or `key=value`.
///
/// # Errors
///
/// [`Unread::Password`] where it holds a password: a `:` in the user's part of a URI as the driver
/// reads what the store hands it, its head as given and its query encoded, so all of the head, the
/// text before its first `?`, that precedes its first `@`; or the key `password`, looked for before
/// any part is named. Where a URI's user's part is in doubt, a `:` before its first `?` with no
/// `@` there and an `@` after it, as where a password holds a `?`, each refusal below is
/// [`Unread::Password`] too, since the part or key it would name may be a password's.
/// [`Unread::Twice`] where it gives a key twice; [`Unread::Unknown`] where it names a key the store
/// does not read, `sslpassword` looked for before any part is named; [`Unread::Malformed`] where it
/// is in neither form, or a part of it does not decode.
///
/// # Examples
///
/// ```
/// let address = munus_postgres_address::read(
///     "postgresql://munus@db.example:5432/munus?SSLMODE=verify-full&sslrootcert=%2Fetc%2Fca.pem",
/// )?;
/// assert_eq!(address.get("sslmode"), Some("verify-full"));
/// assert_eq!(address.get("sslrootcert"), Some("/etc/ca.pem"));
/// assert_eq!(address.written(&["sslmode", "sslrootcert"]), "postgresql://munus@db.example:5432/munus");
/// # Ok::<(), munus_postgres_address::Unread>(())
/// ```
pub fn read(text: &str) -> Result<Address, Unread> {
    let doubted = SCHEMES
        .iter()
        .find_map(|scheme| text.strip_prefix(scheme))
        .is_some_and(doubted);
    plainly(text).map_err(|unread| if doubted { Unread::Password } else { unread })
}

/// Reads `text` as [`read`] says, but for the refusals of a URI whose user's part is in doubt.
fn plainly(text: &str) -> Result<Address, Unread> {
    let (head, given) = match SCHEMES.iter().find_map(|scheme| text.strip_prefix(scheme)) {
        Some(rest) => {
            let (before, query) = rest.split_once('?').unwrap_or((rest, ""));
            if (before.split_once('@')).is_some_and(|(user, _)| user.contains(':')) {
                return Err(Unread::Password);
            }
            secret(query)?;
            let named = headed(before)?;
            let head = text.split_once('?').map_or(text, |(head, _)| head);
            (Some(head.to_owned()), (named, queried(query)?))
        }
        None => (None, (Vec::new(), paired(text)?)),
    };
    let (named, pairs) = given;
    let mut seen: Vec<&str> = named.clone();
    for (key, _) in &pairs {
        if key == "password" {
            return Err(Unread::Password);
        }
        if !KEYS.contains(&key.as_str()) {
            return Err(Unread::Unknown(key.clone()));
        }
        if seen.contains(&key.as_str()) {
            return Err(Unread::Twice(key.clone()));
        }
        seen.push(key);
    }
    Ok(Address { head, pairs })
}

/// Returns the keys that the head of a URI names, `before` its query: `user`, `host`, `port` and
/// `dbname` where it gives each.
///
/// # Errors
///
/// [`Unread::Password`] where its user's part holds a password.
fn headed(before: &str) -> Result<Vec<&'static str>, Unread> {
    let (authority, path) = before.split_once('/').unwrap_or((before, ""));
    let (user, host) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    if user.is_some_and(|user| user.contains(':')) {
        return Err(Unread::Password);
    }
    let port = host
        .rsplit_once(']')
        .map_or(host, |(_, after)| after)
        .contains(':');
    let given = [
        ("user", user.is_some_and(|user| !user.is_empty())),
        ("host", !host.is_empty()),
        ("port", port),
        ("dbname", !path.is_empty()),
    ];
    Ok((given.into_iter())
        .filter(|(_, given)| *given)
        .map(|(key, _)| key)
        .collect())
}

/// Refuses `query`, a URI's, where a part's key is a password's, `password` or `sslpassword`,
/// whatever its case or encoding: before any part of it is named, since what follows an `&` in a
/// password reads as a part of its own.
///
/// # Errors
///
/// [`Unread::Password`] for `password`; [`Unread::Unknown`] for `sslpassword`, a key the store does
/// not read.
fn secret(query: &str) -> Result<(), Unread> {
    let keys = (query.split('&'))
        .filter_map(|part| part.split_once('=').map(|(key, _)| key))
        .filter_map(decoded)
        .map(|key| key.to_lowercase());
    for key in keys {
        match key.as_str() {
            "password" => return Err(Unread::Password),
            "sslpassword" => return Err(Unread::Unknown(key)),
            _ => {}
        }
    }
    Ok(())
}

/// Returns the keys and values of a URI's `query`, each decoded, the key in lower case.
///
/// # Errors
///
/// [`Unread::Malformed`] where a part is no `key=value`, or does not decode as UTF-8, naming the
/// part's key and never its value.
fn queried(query: &str) -> Result<Vec<(String, String)>, Unread> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    (query.split('&'))
        .map(|pair| {
            let (key, value) = pair.split_once('=').ok_or_else(|| {
                Unread::Malformed(format!("its query's part `{pair}` gives no value"))
            })?;
            let key = decoded(key).ok_or_else(|| {
                Unread::Malformed(format!("its query's key `{key}` does not decode as UTF-8"))
            })?;
            let value = decoded(value).ok_or_else(|| {
                Unread::Malformed(format!(
                    "the value of its query's key `{key}` does not decode as UTF-8"
                ))
            })?;
            Ok((key.to_lowercase(), value))
        })
        .collect()
}

/// Returns `part` decoded from `%XX`, or none where it does not decode as UTF-8.
fn decoded(part: &str) -> Option<String> {
    (percent_decode_str(part).decode_utf8())
        .map(std::borrow::Cow::into_owned)
        .ok()
}

/// Returns the keys and values of an address in the form `key=value`, each key in lower case,
/// a value quoted in `'` read with its `\` escapes.
///
/// # Errors
///
/// [`Unread::Malformed`] where it is empty, or a part is no `key=value`, or a quote is not closed.
fn paired(text: &str) -> Result<Vec<(String, String)>, Unread> {
    let malformed = |why: &str| Unread::Malformed(why.to_owned());
    let mut chars = text.chars().peekable();
    let mut pairs = Vec::new();
    loop {
        while chars.next_if(|char| char.is_whitespace()).is_some() {}
        if chars.peek().is_none() {
            break;
        }
        let mut key = String::new();
        while let Some(char) = chars.next_if(|char| *char != '=' && !char.is_whitespace()) {
            key.push(char);
        }
        while chars.next_if(|char| char.is_whitespace()).is_some() {}
        if chars.next() != Some('=') || key.is_empty() {
            return Err(malformed(
                "it is neither `postgresql://…` nor `key=value` pairs",
            ));
        }
        while chars.next_if(|char| char.is_whitespace()).is_some() {}
        let mut value = String::new();
        if chars.next_if_eq(&'\'').is_some() {
            loop {
                match chars.next() {
                    Some('\'') => break,
                    Some('\\') => value.push(
                        chars
                            .next()
                            .ok_or_else(|| malformed("a quote is not closed"))?,
                    ),
                    Some(char) => value.push(char),
                    None => return Err(malformed("a quote is not closed")),
                }
            }
        } else {
            while let Some(char) = chars.next_if(|char| !char.is_whitespace()) {
                value.push(char);
            }
        }
        pairs.push((key.to_lowercase(), value));
    }
    if pairs.is_empty() {
        return Err(malformed("it is empty"));
    }
    Ok(pairs)
}

/// Returns `text`, which may be an address, for a person to read. An address that reads, as
/// [`read`] says, is given as it was written, since it holds no credential then; but a URI whose
/// user's part is in doubt, a `:` before its first `?` with no `@` there and an `@` after it, is
/// not, since a password that holds a `?` reads so. Any other text is given with every credential
/// written as [`HIDDEN`]: the password of a URI's user's part, and the value of each key `password`
/// or `sslpassword`, whatever its case or encoding, in either form, with all of a query that
/// follows it; whether or not the rest of it reads. A URI whose user's part cannot be told with
/// certainty is its scheme and [`HIDDEN`] alone, since a password may hold any character: where a
/// `/` or a `\` stands before the last `@` ahead of its first `?` or `#`, or an `@` follows that
/// first `?` or `#`.
///
/// # Examples
///
/// ```
/// use munus_postgres_address::{HIDDEN, redacted};
///
/// let secret = ["made", "word"].join("-");
/// let said = redacted(&format!("postgresql://munus:{secret}@db/munus"));
/// assert_eq!(said, format!("postgresql://munus:{HIDDEN}@db/munus"));
/// let said = redacted(&format!("postgresql://munus@db/munus?x=1&PassWord={secret}&y=2"));
/// assert_eq!(said, format!("postgresql://munus@db/munus?x=1&PassWord={HIDDEN}"));
/// let said = redacted(&format!("host=db password = '{secret} x'"));
/// assert_eq!(said, format!("host=db password={HIDDEN}"));
/// for marked in [format!("{secret}?x"), format!("{secret}/x")] {
///     let said = redacted(&format!("postgresql://munus:{marked}@db/munus"));
///     assert_eq!(said, format!("postgresql://{HIDDEN}"));
/// }
/// let reads = "postgresql://munus@db/munus?application_name=me@corp";
/// assert_eq!(redacted(reads), reads);
/// ```
#[must_use]
pub fn redacted(text: &str) -> String {
    let is_password = |key: &str| {
        let key = percent_decode_str(key.trim()).decode_utf8_lossy();
        ["password", "sslpassword"]
            .iter()
            .any(|secret| key.eq_ignore_ascii_case(secret))
    };
    if let Some((scheme, rest)) = SCHEMES
        .iter()
        .find_map(|scheme| text.strip_prefix(scheme).map(|rest| (*scheme, rest)))
    {
        if read(text).is_ok() && !doubted(rest) {
            return text.to_owned();
        }
        if unsure(rest) {
            return format!("{scheme}{HIDDEN}");
        }
        let (before, query) = rest
            .split_once('?')
            .map_or((rest, None), |(b, q)| (b, Some(q)));
        let (authority, path) = before
            .split_once('/')
            .map_or((before, None), |(a, p)| (a, Some(p)));
        let authority = match authority.rsplit_once('@') {
            Some((user, host)) => match user.split_once(':') {
                Some((name, _)) => format!("{name}:{HIDDEN}@{host}"),
                None => authority.to_owned(),
            },
            None => authority.to_owned(),
        };
        let mut written = format!("{scheme}{authority}");
        if let Some(path) = path {
            written.push('/');
            written.push_str(path);
        }
        if let Some(query) = query {
            let mut pairs = Vec::new();
            for pair in query.split('&') {
                match pair.split_once('=') {
                    Some((key, _)) if is_password(key) => {
                        pairs.push(format!("{key}={HIDDEN}"));
                        break;
                    }
                    _ => pairs.push(pair.to_owned()),
                }
            }
            written.push('?');
            written.push_str(&pairs.join("&"));
        }
        return written;
    }
    match paired(text) {
        Ok(pairs) if !pairs.iter().any(|(key, _)| is_password(key)) => text.to_owned(),
        Ok(pairs) => (pairs.iter())
            .map(|(key, value)| {
                if is_password(key) {
                    format!("{key}={HIDDEN}")
                } else {
                    format!("{key}={value}")
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        Err(_) if text.to_lowercase().contains("password") => HIDDEN.to_owned(),
        Err(_) => text.to_owned(),
    }
}

/// Whether the user's part of `rest`, a URI's text after its scheme, cannot be told with certainty,
/// a password holding any character, an `@` among them: where a `/` or a `\` stands before the
/// last `@` ahead of its first `?` or `#`, which may then be a path's; or where an `@` follows that
/// first `?` or `#`, which may then be a password's. Elsewhere the last `@` ahead of them ends it.
///
/// The twin of the rule by which `munus-cli` hides a URL a person typed (`bound::address`), kept
/// here since a crate of `utils` imports nothing of the workspace, and one named for a Postgres
/// address is no home of a rule for every URL: a change to one is a change to both.
fn unsure(rest: &str) -> bool {
    let (before, tail) = rest.split_at(rest.find(['?', '#']).unwrap_or(rest.len()));
    (before.rsplit_once('@')).is_some_and(|(user, _)| user.contains(['/', '\\']))
        || tail.contains('@')
}

/// Whether the user's part of `rest`, a URI's text after its scheme, is in doubt where the URI
/// reads: a `:` before its first `?`, with no `@` there, and an `@` after it. A password that holds
/// a `?` then reads as a host, a port and a query, which the driver, given the query encoded, takes
/// as no password, and a refusal of that query would name a piece of it.
fn doubted(rest: &str) -> bool {
    let (before, query) = rest.split_once('?').unwrap_or((rest, ""));
    before.contains(':') && !before.contains('@') && query.contains('@')
}
