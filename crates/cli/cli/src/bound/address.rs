// SPDX-License-Identifier: Apache-2.0
//! An address a person typed, as the program shows it back: never the user and the password before
//! its host, nor its query, any of which may hold a credential. Every refusal and every `config
//! show` that repeats a URL shows it through here; the address of a database is
//! `postgres_address`'s.

use postgres_address::HIDDEN;

/// What a text given where a URL goes is called, where it is none: the text itself may be a
/// credential.
pub const NO_URL: &str = "a text that is no URL";

/// Returns the scheme, the host and the port of `text`, as it writes them, with [`HIDDEN`] in place
/// of a user and a password; none where `text` is no URL with a host.
///
/// # Examples
///
/// ```
/// use munus_cli::bound::address::origin;
///
/// assert_eq!(origin("http://h:1/a?token=t").as_deref(), Some("http://h:1"));
/// assert_eq!(origin("http://me:p@ss@h/a").as_deref(), Some("http://(hidden)@h"));
/// assert_eq!(origin("a-token"), None);
/// ```
#[must_use]
pub fn origin(text: &str) -> Option<String> {
    parted(text).map(|(origin, _)| origin)
}

/// Returns `text` as it is, but with [`HIDDEN`] in place of a user and a password, and of a query
/// and a fragment; none where it is no URL with a host.
///
/// # Examples
///
/// ```
/// use munus_cli::bound::address::redacted;
///
/// assert_eq!(redacted("https://h/keys").as_deref(), Some("https://h/keys"));
/// let hidden = redacted("https://me:p@h/keys?token=t");
/// assert_eq!(hidden.as_deref(), Some("https://(hidden)@h/keys?(hidden)"));
/// ```
#[must_use]
pub fn redacted(text: &str) -> Option<String> {
    let (origin, after) = parted(text)?;
    Some(match after.split_once(['?', '#']) {
        Some((path, _)) => format!("{origin}{path}?{HIDDEN}"),
        None => format!("{origin}{after}"),
    })
}

/// Returns `text` in two: its scheme, host and port, as [`origin`] says, and all that follows them.
/// What stands before its last `@` is hidden, wherever that is, since a password may hold any
/// character, a `/` and an `@` among them.
fn parted(text: &str) -> Option<(String, &str)> {
    let (scheme, rest) = text.split_once("://")?;
    let (user, rest) = match rest.rsplit_once('@') {
        Some((_, rest)) => (format!("{HIDDEN}@"), rest),
        None => (String::new(), rest),
    };
    let url = url::Url::parse(&format!("{scheme}://{rest}")).ok()?;
    if !url.has_host() {
        return None;
    }
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (host, after) = rest.split_at(end);
    Some((format!("{scheme}://{user}{host}"), after))
}
