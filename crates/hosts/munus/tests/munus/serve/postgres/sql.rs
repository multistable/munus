// SPDX-License-Identifier: Apache-2.0
//! The tests' own statements to their database, for what the store never does itself: a schema
//! made empty, a role made or dropped. They are spoken in Postgres's simple query protocol over a
//! connection of their own, with no driver, since the driver enters through the store alone
//! (MAP-006); the tests' database lets its user in with no password, as the stage's does.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;

/// The tests' database, as its address names it.
#[derive(Clone, Debug)]
pub struct Database {
    /// Its user.
    pub user: String,
    /// Its host and port, as `host:port`.
    pub at: String,
    /// Its name.
    pub name: String,
}

impl Database {
    /// Returns the database that `MUNUS_TEST_POSTGRES_URL` names, `postgresql://user@host:port/name`,
    /// or fails the test in words that say what to set.
    pub fn tests() -> Self {
        let url = std::env::var("MUNUS_TEST_POSTGRES_URL").unwrap_or_else(|_| {
            panic!(
                "the program's tests on Postgres found no database: `MUNUS_TEST_POSTGRES_URL` is \
                 unset. Set it to `postgresql://<user>@<host>:<port>/<database>`, or run `cargo \
                 xtask verify`, which starts one"
            )
        });
        let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
        let rest = rest.split('?').next().unwrap_or_default();
        let (user, rest) = rest.split_once('@').unwrap();
        let (at, name) = rest.split_once('/').unwrap();
        Self {
            user: user.to_owned(),
            at: at.to_owned(),
            name: name.to_owned(),
        }
    }

    /// Returns its address as the user `user`, with `query` after it.
    pub fn address(&self, user: &str, query: &str) -> String {
        format!("postgresql://{user}@{}/{}{query}", self.at, self.name)
    }

    /// Runs `statements`, fixed text, as its own user, and fails the test where the server answers
    /// with an error.
    pub fn ask(&self, statements: &str) {
        let mut stream = TcpStream::connect(&self.at).unwrap();
        let mut startup = 196_608_u32.to_be_bytes().to_vec();
        for (key, value) in [
            ("user", self.user.as_str()),
            ("database", self.name.as_str()),
        ] {
            startup.extend_from_slice(key.as_bytes());
            startup.push(0);
            startup.extend_from_slice(value.as_bytes());
            startup.push(0);
        }
        startup.push(0);
        stream.write_all(&framed(None, &startup)).unwrap();
        let mut text = statements.as_bytes().to_vec();
        text.push(0);
        let mut said = until_ready(&mut stream);
        stream.write_all(&framed(Some(b'Q'), &text)).unwrap();
        said.extend(until_ready(&mut stream));
        stream.write_all(&framed(Some(b'X'), &[])).unwrap();
        assert!(
            said.is_empty(),
            "the server refused `{statements}`: {}",
            said.join("; ")
        );
    }
}

/// Returns a message of the protocol: its type, where it has one, its length, then `body`.
fn framed(kind: Option<u8>, body: &[u8]) -> Vec<u8> {
    let mut message: Vec<u8> = kind.into_iter().collect();
    let length = u32::try_from(body.len() + 4).unwrap();
    message.extend_from_slice(&length.to_be_bytes());
    message.extend_from_slice(body);
    message
}

/// Reads the server's messages until it says it is ready for a query, and returns the errors among
/// them in the server's own words, its severity, code and message; a request for a password is one
/// too, since the tests give none.
fn until_ready(stream: &mut TcpStream) -> Vec<String> {
    let mut errors = Vec::new();
    loop {
        let mut head = [0_u8; 5];
        stream.read_exact(&mut head).unwrap();
        let [kind, length @ ..] = head;
        let mut body = vec![0_u8; usize::try_from(u32::from_be_bytes(length)).unwrap() - 4];
        stream.read_exact(&mut body).unwrap();
        let asked_password = kind == b'R' && body.first_chunk() != Some(&[0, 0, 0, 0]);
        if asked_password {
            errors.push("the tests' user's password was asked".to_owned());
            return errors;
        }
        if kind == b'E' {
            errors.push(worded(&body));
        }
        if kind == b'Z' {
            return errors;
        }
    }
}

/// Returns an error's severity, code and message, as the server words them in its fields, each a
/// letter then its text ending in a nul.
fn worded(body: &[u8]) -> String {
    let field = |letter: u8| {
        body.split(|byte| *byte == 0)
            .find(|field| field.first() == Some(&letter))
            .map_or_default(|field| String::from_utf8_lossy(&field[1..]).into_owned())
    };
    format!("{} {}: {}", field(b'S'), field(b'C'), field(b'M'))
}
