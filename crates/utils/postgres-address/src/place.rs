// SPDX-License-Identifier: Apache-2.0
//! Where an address says its database is ([`Place`]): its first host, that host's port and the
//! database, each as it names them, decoded, and none of them taken from a default of the driver's.

use std::borrow::Cow;

use percent_encoding::percent_decode_str;

use super::{Address, SCHEMES};

#[cfg(test)]
mod tests;

/// Where an address says its database is, as it names it: what it leaves to the driver's
/// defaults is none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// The first host it names: of its head's, or of the key `host`, else of `hostaddr`.
    pub host: Option<String>,
    /// The port it names for that host: its head's, or the first of the key `port`.
    pub port: Option<String>,
    /// The database it names: its head's path, or the key `dbname`.
    pub database: Option<String>,
}

impl Address {
    /// Returns where it says its database is, each part decoded: the first host where it names
    /// several, with that host's port, and the database; none for a part it leaves to the driver,
    /// whose defaults may be the user's name or the machine's.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_postgres_address::{Place, read};
    ///
    /// let place = read("postgresql://munus@one.example:5433,two.example/kept?sslmode=require")?.place();
    /// assert_eq!(place, Place {
    ///     host: Some("one.example".to_owned()),
    ///     port: Some("5433".to_owned()),
    ///     database: Some("kept".to_owned()),
    /// });
    /// let unnamed = read("host=db.example user=munus")?.place();
    /// assert_eq!(unnamed.database, None);
    /// assert_eq!(unnamed.port, None);
    /// # Ok::<(), munus_postgres_address::Unread>(())
    /// ```
    #[must_use]
    pub fn place(&self) -> Place {
        let headed = self.head.as_deref().map_or_else(Place::default, headed);
        let first = |key: &str| self.get(key).map(|value| listed(value).to_owned());
        Place {
            host: (headed.host)
                .or_else(|| first("host"))
                .or_else(|| first("hostaddr")),
            port: headed.port.or_else(|| first("port")),
            database: headed
                .database
                .or_else(|| self.get("dbname").map(str::to_owned)),
        }
    }
}

/// Returns what the head of a URI, `head`, names of where its database is: the first host of its
/// authority, after its user's part, with that host's port, and its path; each decoded, none where
/// it is empty.
fn headed(head: &str) -> Place {
    let rest = (SCHEMES.iter())
        .find_map(|scheme| head.strip_prefix(scheme))
        .unwrap_or(head);
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let hosts = authority
        .rsplit_once('@')
        .map_or(authority, |(_, hosts)| hosts);
    let first = listed(hosts);
    let (host, port) = match first
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
    {
        Some((host, after)) => (host, after.strip_prefix(':')),
        None => first
            .split_once(':')
            .map_or((first, None), |(host, port)| (host, Some(port))),
    };
    Place {
        host: given(host),
        port: port.and_then(given),
        database: given(path),
    }
}

/// Returns the first of the values `value` lists, each after a `,`.
fn listed(value: &str) -> &str {
    value.split(',').next().unwrap_or(value)
}

/// Returns `part` decoded from `%XX`, a byte that is no UTF-8 replaced; none where it is empty.
fn given(part: &str) -> Option<String> {
    let decoded = percent_decode_str(part).decode_utf8_lossy();
    (!decoded.is_empty()).then(|| Cow::into_owned(decoded))
}
