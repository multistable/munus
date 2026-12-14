// SPDX-License-Identifier: Apache-2.0
//! The built program on a server that stops answering, or that answers a statement as a wait on a
//! lock past its bound: a relay of the tests' own in front of their Postgres carries each
//! connection until the client sends a given text, then answers that connection nothing more, or
//! answers that statement in the server's place and carries what follows. Through it, a start
//! whose server stops answering at the user's rights is refused within `store.timeout`, and a
//! migration that waited past its bound for another's lock says so, and that it changed nothing.

use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

use super::sql::Database;
use super::{emptied, folders, migrated, named, refused, settings};

/// What a relay does to a connection once the client sends its text.
#[derive(Clone, Copy)]
enum Then {
    /// It carries the statement, and answers the connection nothing more, as a server that hangs.
    Hangs,
    /// It answers the statement in the server's place, as a wait on a lock past `lock_timeout`,
    /// and carries what follows.
    TimesOut,
}

/// Returns what the server answers a statement that waited on a lock past its `lock_timeout`:
/// an error of the code `55P03`, then that it is ready again, in a transaction that failed.
fn timed_out() -> Vec<u8> {
    let mut fields = Vec::new();
    for (kind, value) in [
        (b'S', "ERROR"),
        (b'V', "ERROR"),
        (b'C', "55P03"),
        (b'M', "canceling statement due to lock timeout"),
    ] {
        fields.push(kind);
        fields.extend_from_slice(value.as_bytes());
        fields.push(0);
    }
    fields.push(0);
    let mut answer = vec![b'E'];
    answer.extend_from_slice(&u32::try_from(fields.len() + 4).unwrap().to_be_bytes());
    answer.extend_from_slice(&fields);
    answer.extend_from_slice(&[b'Z', 0, 0, 0, 5, b'E']);
    answer
}

/// Starts a relay on `127.0.0.1`, on a thread of its own, in front of the Postgres at `upstream`,
/// `host:port`, that carries each connection until the client sends `text`, then does as `then`
/// says; returns its port.
fn relay(upstream: &str, text: &'static [u8], then: Then) -> u16 {
    let listening = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listening.set_nonblocking(true).unwrap();
    let port = listening.local_addr().unwrap().port();
    let upstream = upstream.to_owned();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let listener = TcpListener::from_std(listening).unwrap();
            while let Ok((socket, _)) = listener.accept().await {
                let upstream = upstream.clone();
                tokio::spawn(async move { drop(carried(socket, &upstream, text, then).await) });
            }
        });
    });
    port
}

/// Carries `socket` to the Postgres at `upstream` and back, until the client sends `text`, then
/// as `then` says, until the client ends it.
async fn carried(
    socket: TcpStream,
    upstream: &str,
    text: &[u8],
    then: Then,
) -> std::io::Result<()> {
    let server = TcpStream::connect(upstream).await?;
    let ((mut from_client, to_client), (from_server, mut to_server)) =
        (socket.into_split(), server.into_split());
    let (to_client, hung) = (
        Arc::new(Mutex::new(to_client)),
        Arc::new(AtomicBool::new(false)),
    );
    let answers = tokio::spawn(answered(
        from_server,
        Arc::clone(&to_client),
        Arc::clone(&hung),
    ));
    let mut chunk = vec![0; 16 * 1024];
    while let Some(bytes) = (from_client.read(&mut chunk).await)
        .ok()
        .and_then(|read| chunk.get(..read))
        .filter(|bytes| !bytes.is_empty())
    {
        let sends = bytes.windows(text.len()).any(|window| window == text);
        match then {
            Then::TimesOut if sends => to_client.lock().await.write_all(&timed_out()).await?,
            Then::Hangs | Then::TimesOut => {
                hung.fetch_or(sends && matches!(then, Then::Hangs), Ordering::SeqCst);
                to_server.write_all(bytes).await?;
            }
        }
    }
    answers.abort();
    Ok(())
}

/// Carries what the server answers to the client, until the connection hangs.
async fn answered(
    mut from_server: OwnedReadHalf,
    to_client: Arc<Mutex<OwnedWriteHalf>>,
    hung: Arc<AtomicBool>,
) -> std::io::Result<()> {
    let mut chunk = vec![0; 16 * 1024];
    while let Some(bytes) = (from_server.read(&mut chunk).await)
        .ok()
        .and_then(|read| chunk.get(..read))
        .filter(|bytes| !bytes.is_empty())
    {
        if !hung.load(Ordering::SeqCst) {
            to_client.lock().await.write_all(bytes).await?;
        }
    }
    Ok(())
}

/// Writes the settings of `folder`, its data directory `data`, for the store in the schema
/// `schema` through the relay at `port`, with `store.timeout` one second.
fn relayed(folder: &Path, data: &Path, database: &Database, schema: &str, port: u16) {
    let through = format!(
        "postgresql://{}@127.0.0.1:{port}/{}",
        database.user, database.name
    );
    settings(folder, data, (&through, schema, None), "");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(folder.join("munus.toml"))
        .unwrap();
    file.write_all(b"timeout = 1\n").unwrap();
}

/// A start whose server stops answering at the user's rights is refused within `store.timeout`,
/// with its one line, as one whose server stops answering at its settings is.
///
/// Scenario: a migrated schema; development settings of the store on Postgres through a relay
/// that answers a connection nothing more once it asks the user's rights, with `store.timeout`
/// one second; `munus serve`.
///
/// Expected behavior:
/// - the start ends within the three seconds the test waits for it, exiting 1 with one line,
///   refused `database_refused`, its cause that the store did not answer.
#[test]
fn a_start_whose_server_stops_answering_at_the_rights_is_refused_within_its_timeout() {
    let database = Database::tests();
    let schema = named("hung");
    emptied(&database, &schema);
    let (folder, data) = folders("hung");
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let port = relay(&database.at, b"has_schema_privilege", Then::Hangs);
    relayed(&folder, &data, &database, &schema, port);

    let (code, refusal, _) = refused(&folder);

    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &json!("database_refused")),
        "{refusal}"
    );
    let cause = refusal["error"]["details"]["cause"].as_str().unwrap();
    assert!(cause.contains("did not answer"), "{cause}");
}

/// A migration whose wait for another's lock passed its bound is refused `schema_locked`, of the
/// exit class transient: another migration holds the schema's lock, and this one waited and
/// changed nothing; it is run again once that one ends. Its details name the schema and the
/// seconds it waited.
///
/// Scenario: an empty schema; settings of the store on Postgres through a relay that answers the
/// migration's statement for its lock as the server answers a wait past its `lock_timeout`, and
/// carries the rest; `munus migrate`; then `munus migrate --plan` straight to the database.
///
/// Expected behavior:
/// - the migration exits 7 with its one line: refused `schema_locked`, code `transient`, its
///   message that another migration holds the schema's lock and this one changed nothing, its fix
///   that the same migration is run again once the other ends, and its details the schema and
///   `30`, the seconds of a migration's bound on the wait;
/// - the plan finds no store in the schema, which it would make.
#[test]
fn a_migration_refused_on_another_s_lock_says_so_and_that_it_changed_nothing() {
    let database = Database::tests();
    let schema = named("locked");
    emptied(&database, &schema);
    let (folder, data) = folders("locked");
    let port = relay(&database.at, b"pg_advisory_lock(", Then::TimesOut);
    relayed(&folder, &data, &database, &schema, port);

    let (code, said) = migrated(&folder, &[]);
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    let (_, plan) = migrated(&folder, &["--plan"]);

    let error = &said["error"];
    assert_eq!(
        (code, &error["reason"], &error["code"]),
        (Some(7), &json!("schema_locked"), &json!("transient")),
        "{said}"
    );
    let (message, fix) = (error["message"].as_str().unwrap(), said["fix"].as_str());
    assert!(
        message.contains("Another migration holds the schema's lock")
            && message.contains("changed nothing"),
        "{message}"
    );
    assert!(
        fix.is_some_and(|fix| fix.contains("again once the other one ends")),
        "{said}"
    );
    assert_eq!(
        error["details"],
        json!({ "schema": schema, "waited": "30" })
    );
    assert_eq!(plan["result"]["migrate"]["moved"], json!("made"), "{plan}");
}
