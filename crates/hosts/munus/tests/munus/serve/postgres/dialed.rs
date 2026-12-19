// SPDX-License-Identifier: Apache-2.0
//! A start on Postgres dials the address its settings name, as they name it, though an `@` stands
//! in its query, in its database's name or in its bundle's path: a listener of the test's own on
//! `127.0.0.1`, which speaks no Postgres, stands in for the database and keeps what each
//! connection sends first, then closes it.

use std::io::Read as _;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::relay::issuer;
use super::{folders, refused};

/// What a connection sends first: its length, 8, and the code of a request for TLS.
const ASKS_TLS: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];

/// What a connection to the listener sent first.
#[derive(Debug, PartialEq, Eq)]
enum First {
    /// A request for TLS.
    AsksTls,
    /// A start-up message, with its parameters in the order sent.
    Starts(Vec<(String, String)>),
}

/// Starts a listener on `127.0.0.1`, on a thread of its own, that reads what each connection
/// sends first and closes it; returns its port and what it read, in order.
fn listened() -> (u16, Arc<Mutex<Vec<First>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let read = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&read);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            if let Some(first) = first(&mut stream) {
                kept.lock().unwrap().push(first);
            }
        }
    });
    (port, read)
}

/// Returns what `stream` sends first: a request for TLS, or a start-up message; none where it
/// sends neither whole.
fn first(stream: &mut TcpStream) -> Option<First> {
    let mut length = [0_u8; 4];
    stream.read_exact(&mut length).ok()?;
    let mut body = vec![
        0;
        usize::try_from(u32::from_be_bytes(length))
            .ok()?
            .checked_sub(4)?
    ];
    stream.read_exact(&mut body).ok()?;
    if [length.as_slice(), &body].concat() == ASKS_TLS {
        return Some(First::AsksTls);
    }
    let words: Vec<String> = (body.get(4..)?.split(|byte| *byte == 0))
        .filter(|word| !word.is_empty())
        .map(|word| String::from_utf8_lossy(word).into_owned())
        .collect();
    let pairs = (words.chunks(2))
        .filter_map(|pair| Some((pair.first()?.clone(), pair.get(1)?.clone())))
        .collect();
    Some(First::Starts(pairs))
}

/// Writes development settings to `folder`, its data directory `data`, that keep the store at
/// `url`, waiting for it a second.
fn settings(folder: &Path, data: &Path, url: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let text = format!(
        "[listen]\nport = 0\ndrain = 0\n[store]\nkind = \"postgres\"\ndata = \"{}\"\nurl = \"{url}\"\ntimeout = 1\n",
        data.display()
    );
    std::fs::write(folder.join("munus.toml"), text).unwrap();
}

/// A start on Postgres dials the address its settings name as they name it, though an `@` stands
/// in its query, in its database's name or in its bundle's path, none of which holds a password,
/// and though its line gives the address by its scheme alone.
///
/// Scenario: a listener of the test's own on `127.0.0.1` in the database's place, and a CA's
/// bundle the run makes written to a file whose name holds an `@`; development settings of a store
/// on Postgres at the listener, waiting for it a second: as the user `munus` on the database
/// `munus` with `application_name=me@corp`; as `munus` on the database `mu@nus`; as `munus` on
/// `munus` with `sslmode=verify-full` and `sslrootcert` naming that bundle; and with no user in its
/// head, on `munus` with `user=me@corp`, which its line gives by its scheme alone, a `:` before its
/// `?` and an `@` after it. `munus serve` on each.
///
/// Expected behavior:
/// - each start reaches the listener: the first sends its start-up message as `munus` on the
///   database `munus` with the application `me@corp`, the second as `munus` on `mu@nus`, the third
///   asks for TLS, and the fourth starts as `me@corp` on `munus`;
/// - each start, met by no Postgres, is refused, exiting 1, as `database_refused`.
#[test]
fn a_start_dials_the_address_its_settings_name_though_an_at_stands_in_it() {
    let (held, _) = folders("dialed");
    std::fs::create_dir_all(&held).unwrap();
    let bundle = held.join("a@b.pem");
    std::fs::write(&bundle, issuer("munus program dialed CA").pem()).unwrap();
    let urls = |port: u16| {
        let at = format!("postgresql://munus@127.0.0.1:{port}");
        [
            format!("{at}/munus?application_name=me@corp"),
            format!("{at}/mu@nus"),
            format!(
                "{at}/munus?sslmode=verify-full&sslrootcert={}",
                bundle.display()
            ),
            format!("postgresql://127.0.0.1:{port}/munus?user=me@corp"),
        ]
    };

    let mut said = Vec::new();
    for count in 0..4 {
        let (port, read) = listened();
        let url = urls(port).into_iter().nth(count).unwrap();
        let (folder, data) = folders(&format!("dialed-{count}"));
        settings(&folder, &data, &url);
        let (code, line, _) = refused(&folder);
        let first = read.lock().unwrap().drain(..).next();
        said.push((first, code, line["error"]["reason"].clone()));
    }

    let starts = |pairs: &[(&str, &str)]| {
        let mut pairs: Vec<(String, String)> = (pairs.iter())
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        pairs.sort();
        First::Starts(pairs)
    };
    let sorted = |first: Option<First>| match first {
        Some(First::Starts(mut pairs)) => {
            pairs.retain(|(name, _)| {
                ["user", "database", "application_name"].contains(&name.as_str())
            });
            pairs.sort();
            Some(First::Starts(pairs))
        }
        other => other,
    };
    let said: Vec<(Option<First>, Option<i32>, serde_json::Value)> = (said.into_iter())
        .map(|(first, code, reason)| (sorted(first), code, reason))
        .collect();
    let refused = serde_json::json!("database_refused");
    assert_eq!(
        said,
        [
            (
                Some(starts(&[
                    ("application_name", "me@corp"),
                    ("database", "munus"),
                    ("user", "munus")
                ])),
                Some(1),
                refused.clone()
            ),
            (
                Some(starts(&[("database", "mu@nus"), ("user", "munus")])),
                Some(1),
                refused.clone()
            ),
            (Some(First::AsksTls), Some(1), refused.clone()),
            (
                Some(starts(&[("database", "munus"), ("user", "me@corp")])),
                Some(1),
                refused
            ),
        ]
    );
}
