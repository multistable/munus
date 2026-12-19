// SPDX-License-Identifier: Apache-2.0
//! An address a person typed, as the program shows it back: never the user and the password before
//! its host, nor its query or its fragment, any of which may hold a credential. Every refusal,
//! every `config show` and the start's line that repeat a URL show it through here; the address of
//! a database is `postgres_address`'s.

use postgres_address::HIDDEN;

/// What a text given where a URL goes is called, where it is none: the text itself may be a
/// credential.
pub const NO_URL: &str = "a text that is no URL";

/// Returns the scheme, the host and the port of `text`, as it writes them, with [`HIDDEN`] in place
/// of a user and a password, and of each part that follows them: its path, but `/` alone, and its
/// query or its fragment. It says that such a part was there, never what it held. Its scheme alone
/// where the rest cannot be read with certainty; none where it begins with no scheme and `://`.
///
/// # Examples
///
/// ```
/// use munus_cli::bound::address::outlined;
///
/// assert_eq!(outlined("http://h:1/").as_deref(), Some("http://h:1/"));
/// assert_eq!(outlined("http://h:1/v1").as_deref(), Some("http://h:1/(hidden)"));
/// assert_eq!(outlined("http://me:p@ss@h/?t=t").as_deref(), Some("http://(hidden)@h/?(hidden)"));
/// assert_eq!(outlined("http://h:1#t").as_deref(), Some("http://h:1#(hidden)"));
/// assert_eq!(outlined("http://12#p@h:1").as_deref(), Some("http://(hidden)"));
/// assert_eq!(outlined("http://h:1/p@m").as_deref(), Some("http://(hidden)"));
/// assert_eq!(outlined("a-token"), None);
/// ```
#[must_use]
pub fn outlined(text: &str) -> Option<String> {
    let (origin, after) = parted(text)?;
    let (path, rest) = tailed(&after);
    let path = match path {
        "" | "/" => path.to_owned(),
        _ => format!("/{HIDDEN}"),
    };
    Some(format!("{origin}{path}{rest}"))
}

/// Returns `text` as it is, but with [`HIDDEN`] in place of a user and a password, and of a query
/// and a fragment; its scheme alone where the rest cannot be read with certainty, as [`outlined`]
/// says; none where it begins with no scheme and `://`.
///
/// # Examples
///
/// ```
/// use munus_cli::bound::address::redacted;
///
/// assert_eq!(redacted("https://h/keys").as_deref(), Some("https://h/keys"));
/// let hidden = redacted("https://me:p@h/keys?token=t");
/// assert_eq!(hidden.as_deref(), Some("https://(hidden)@h/keys?(hidden)"));
/// let hidden = redacted("https://h/keys?me@corp.example&token=t");
/// assert_eq!(hidden.as_deref(), Some("https://(hidden)"));
/// assert_eq!(redacted("http://#t@h").as_deref(), Some("http://(hidden)"));
/// assert_eq!(redacted("platform"), None);
/// ```
#[must_use]
pub fn redacted(text: &str) -> Option<String> {
    let (origin, after) = parted(text)?;
    let (path, rest) = tailed(&after);
    Some(format!("{origin}{path}{rest}"))
}

/// Returns `text` in two: its scheme, host and port, as [`outlined`] says, and all that follows
/// them. What stands before the last `@` ahead of its query and its fragment is hidden, since a
/// password may hold any character, an `@` among them. But where that may not be all of a user's
/// part, all but the scheme is hidden, and nothing follows: where a `/` stands before that `@`, which
/// may then be a path's; where an `@` follows the first `?` or `#`, which may then be a password's;
/// and where the rest is no URL with a host.
///
/// `munus-postgres-address` keeps the twin of the first two for a database's address (`unsure`),
/// since a crate of `utils` imports nothing of the workspace: a change to one is a change to both.
fn parted(text: &str) -> Option<(String, String)> {
    let (scheme, rest) = text.split_once("://")?;
    if !schemed(scheme) {
        return None;
    }
    let alone = Some((format!("{scheme}://{HIDDEN}"), String::new()));
    let (before, tail) = rest.split_at(rest.find(['?', '#']).unwrap_or(rest.len()));
    let (user, before) = match before.rsplit_once('@') {
        Some((user, _)) if user.contains(['/', '\\']) => return alone,
        Some((_, before)) => (format!("{HIDDEN}@"), before),
        None => (String::new(), before),
    };
    if tail.contains('@') {
        return alone;
    }
    let rest = format!("{before}{tail}");
    if !url::Url::parse(&format!("{scheme}://{rest}")).is_ok_and(|url| url.has_host()) {
        return alone;
    }
    let (host, after) = rest.split_at(rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len()));
    Some((format!("{scheme}://{user}{host}"), after.to_owned()))
}

/// Whether `scheme` is one: a letter, then letters, digits, `+`, `-` and `.`.
fn schemed(scheme: &str) -> bool {
    let mut characters = scheme.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|next| next.is_ascii_alphanumeric() || matches!(next, '+' | '-' | '.'))
}

/// Returns what follows a URL's host in two: its path, and its query or its fragment, which may
/// hold a credential, as its first character and [`HIDDEN`]; nothing where it has neither.
fn tailed(after: &str) -> (&str, String) {
    let (path, tail) = after.split_at(after.find(['?', '#']).unwrap_or(after.len()));
    let tail = tail
        .chars()
        .next()
        .map_or_else(String::new, |mark| format!("{mark}{HIDDEN}"));
    (path, tail)
}
