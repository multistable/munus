// SPDX-License-Identifier: Apache-2.0
//! How a place connects ([`Connect`]): its address, its password where it is given apart from
//! the address, as a value or a file read again at each new connection, how many connections a
//! pooled handle holds, how long a connection is waited for, and how long a call's answer is.
//!
//! No password is ever said: [`Connect`]'s `Debug` names neither the address nor the password,
//! and no refusal holds either.

use std::fmt;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

use crate::unopened::Unopened;

/// How long a connection is waited for, where [`Connect`] names no other: its opening, its
/// settings and the schema's version read back.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);

/// How long a call's answer is waited for, where [`Connect`] names no other: past the longest wait
/// the store asks of the server, the ten seconds a commit or a keep over a value waits on a lock.
/// The operator's calls are held to it too, and a backup or a restore of a large store will need a
/// bound of its own once a command calls them.
pub(crate) const ANSWERED: Duration = Duration::from_secs(30);

/// The password a connection gives the server, apart from its address.
#[derive(Clone, PartialEq, Eq)]
pub enum Password {
    /// The password itself.
    Value(String),
    /// The file that holds it, read again at each new connection, so that a password rotated
    /// there is used from the next connection on, with no restart; its last line's end is not
    /// part of it.
    File(PathBuf),
}

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(_) => formatter.write_str("Value(..)"),
            Self::File(file) => formatter.debug_tuple("File").field(file).finish(),
        }
    }
}

impl Password {
    /// Returns the password as it stands: the value, or what the file holds now, its last line's
    /// end taken off.
    ///
    /// # Errors
    ///
    /// [`Unopened::Password`] where the file cannot be read, or holds nothing.
    pub(crate) fn read(&self) -> Result<String, Unopened> {
        match self {
            Self::Value(value) => Ok(value.clone()),
            Self::File(file) => {
                let unread = |why: String| Unopened::Password {
                    file: file.display().to_string(),
                    why,
                };
                let text =
                    std::fs::read_to_string(file).map_err(|failure| unread(failure.to_string()))?;
                let password = text.strip_suffix('\n').unwrap_or(&text);
                let password = password.strip_suffix('\r').unwrap_or(password);
                if password.is_empty() {
                    return Err(unread("it holds no password".to_owned()));
                }
                Ok(password.to_owned())
            }
        }
    }
}

/// How a place connects: the database's address, a password given apart from it, how many
/// connections a pooled handle holds ([`crate::Schema::pooled`]), how long a connection is
/// waited for, and how long a call's answer is: a call that waits longer, on a server that hangs,
/// is cut, and a migration waits that long for another's lock.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroUsize;
/// use std::time::Duration;
///
/// use munus_store_postgres::{Connect, Password};
///
/// let connect = Connect::new("postgresql://munus@db.example:5432/munus")
///     .password(Password::File("/run/secrets/munus".into()))
///     .connections(NonZeroUsize::new(8).ok_or("eight")?)
///     .timeout(Duration::from_secs(5))
///     .answered(Duration::from_secs(20));
/// assert_eq!(connect.pooled().get(), 8);
/// assert!(!format!("{connect:?}").contains("db.example"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Connect {
    /// The address, `postgresql://…`, with its TLS in its query.
    pub(crate) url: String,
    /// The password, where it is given apart from the address.
    pub(crate) password: Option<Password>,
    /// How many connections a pooled handle holds.
    pooled: NonZeroUsize,
    /// How long a connection is waited for.
    pub(crate) timeout: Duration,
    /// How long a call's answer is waited for.
    pub(crate) answered: Duration,
}

impl fmt::Debug for Connect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Connect")
            .field("password", &self.password)
            .field("pooled", &self.pooled)
            .field("timeout", &self.timeout)
            .field("answered", &self.answered)
            .finish_non_exhaustive()
    }
}

impl Connect {
    /// Returns how to connect to the database `url` names: with no password apart from it, one
    /// connection a pooled handle, a connection waited for for ten seconds, and a call's answer
    /// for thirty.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            password: None,
            pooled: NonZeroUsize::MIN,
            timeout: TIMEOUT,
            answered: ANSWERED,
        }
    }

    /// Returns it with `password` given to the server at each connection, over any the address
    /// names.
    #[must_use]
    pub fn password(self, password: Password) -> Self {
        Self {
            password: Some(password),
            ..self
        }
    }

    /// Returns it with `connections` held by each pooled handle.
    #[must_use]
    pub fn connections(self, connections: NonZeroUsize) -> Self {
        Self {
            pooled: connections,
            ..self
        }
    }

    /// Returns it with a connection waited for for `timeout`.
    #[must_use]
    pub fn timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    /// Returns it with a call's answer waited for for `answered`.
    #[must_use]
    pub fn answered(self, answered: Duration) -> Self {
        Self { answered, ..self }
    }

    /// Returns how many connections a pooled handle holds.
    #[must_use]
    pub const fn pooled(&self) -> NonZeroUsize {
        self.pooled
    }
}

impl From<&str> for Connect {
    fn from(url: &str) -> Self {
        Self::new(url)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::ANSWERED;
    use crate::commit::BEGIN;

    /// A call's answer is waited for thirty seconds where its place names no other: past the ten
    /// seconds a commit waits on a lock, so that a commit that waits its whole lock wait is
    /// refused by the server, never cut by its own bound.
    ///
    /// Scenario: the bound on an answer a place has by default, and the opening of a commit's
    /// transaction.
    ///
    /// Expected behavior:
    /// - the bound is thirty seconds; the commit's transaction waits ten seconds on a lock.
    #[test]
    fn a_call_is_answered_within_thirty_seconds_past_the_ten_a_commit_waits_on_a_lock() {
        assert_eq!(ANSWERED, Duration::from_secs(30));
        assert!(BEGIN.ends_with("SET LOCAL lock_timeout = '10s'"), "{BEGIN}");
    }
}
