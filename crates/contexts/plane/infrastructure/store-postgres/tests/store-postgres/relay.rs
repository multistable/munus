// SPDX-License-Identifier: Apache-2.0
//! A relay of the tests' own on `127.0.0.1` in front of the tests' Postgres, which carries each
//! connection both ways and can end one as a pooler in front of the server does: the next
//! statement a connection sends once [`Relay::end_next`] is called never reaches the server, and is
//! answered with the error frame given in its place; the connection stays open past it until
//! [`Relay::close`]. Once [`Relay::hold`] is called, a connection the server ends stays open to the
//! client until then too, as a pooler that has not yet read the end keeps it. A test waits until
//! no connection through it is open ([`Relay::drained`]), which a client's connection ends only
//! once its task has read the end.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use munus_store_postgres::{Postgres, Schema};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, watch};

use crate::factory::{connected, emptied, named, url};
use crate::tls::upstream;

/// How long a test waits for the connections through a relay to close before it finds one never
/// will.
const LIMIT: Duration = Duration::from_secs(2);

/// The fields of an error frame, each its code and its text, in their order.
pub type Frame = &'static [(u8, &'static str)];

/// The frame `PgBouncer` ends a client's connection with (`send_pooler_error`): its severity
/// `FATAL` in the field `S` alone, never the untranslated `V` a server since 9.6 sends, and its
/// SQLSTATE `08P01`, which it gives every connection it ends with no code of its own.
pub const POOLER: Frame = &[
    (b'S', "FATAL"),
    (b'C', "08P01"),
    (b'M', "server conn crashed?"),
];

/// What a relay and the connections it carries share.
struct Shared {
    /// The frame the next statement a connection sends is answered with, ending it, if any.
    ending: std::sync::Mutex<Option<Frame>>,
    /// Whether a connection the server ends stays open to the client until it is to be closed.
    holding: AtomicBool,
    /// Whether each connection ended is to be closed.
    closing: watch::Sender<bool>,
    /// How many connections through the relay are open.
    open: watch::Sender<usize>,
}

/// A relay on `127.0.0.1` in front of the tests' Postgres: each connection it takes is carried to
/// that Postgres and back, as a task of the runtime it was made on.
pub struct Relay {
    /// The port it listens on.
    port: u16,
    /// What its connections share.
    shared: Arc<Shared>,
}

impl Relay {
    /// Returns a relay listening on a port the system chose, carrying everything.
    pub async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let shared = Arc::new(Shared {
            ending: std::sync::Mutex::new(None),
            holding: AtomicBool::new(false),
            closing: watch::channel(false).0,
            open: watch::channel(0).0,
        });
        let server = upstream(&url().parse().unwrap());
        let carrying = Arc::clone(&shared);
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let Ok(to) = TcpStream::connect(server).await else {
                    continue;
                };
                carrying.open.send_modify(|open| *open += 1);
                tokio::spawn(carried(socket, to, Arc::clone(&carrying)));
            }
        });
        Self { port, shared }
    }

    /// Returns a new store in a schema of its own under the test's word, made through the tests'
    /// own address, and a handle on it opened through the relay.
    pub async fn opened(&self, word: &str) -> (Schema, Postgres) {
        let name = named(word, 0);
        emptied(&connected().await, &name).await;
        drop(Schema::new(&url(), &name).await.unwrap());
        let address: tokio_postgres::Config = url().parse().unwrap();
        let user = address.get_user().unwrap_or_default();
        let database = address.get_dbname().unwrap_or_default();
        let through = format!("postgresql://{user}@127.0.0.1:{}/{database}", self.port);
        let place = Schema::at(&through, &name).await.unwrap();
        let store = place.open().await.unwrap();
        (place, store)
    }

    /// Ends the connection that sends the next statement, as a pooler does: the statement never
    /// reaches the server, and is answered with `frame` in its place.
    pub fn end_next(&self, frame: Frame) {
        *(self.shared.ending.lock()).unwrap_or_else(PoisonError::into_inner) = Some(frame);
    }

    /// Keeps each connection the server ends from now open to the client until [`Relay::close`],
    /// as a pooler does until it reads the server's end.
    pub fn hold(&self) {
        self.shared.holding.store(true, Ordering::SeqCst);
    }

    /// Closes each connection ended, as a pooler does once it has said why.
    pub fn close(&self) {
        self.shared.closing.send_replace(true);
    }

    /// Waits until no connection through the relay is open, failing the test past its limit.
    pub async fn drained(&self) {
        let mut open = self.shared.open.subscribe();
        let drained = tokio::time::timeout(LIMIT, open.wait_for(|open| *open == 0)).await;
        assert!(
            matches!(drained, Ok(Ok(_))),
            "a connection through the relay is still open after {LIMIT:?}"
        );
    }
}

/// Carries one connection, `from` the client `to` the server and back, until the client closes
/// it, ending it where the relay says.
async fn carried(from: TcpStream, to: TcpStream, shared: Arc<Shared>) {
    let ((from_client, to_client), (from_server, to_server)) = (from.into_split(), to.into_split());
    let to_client = Arc::new(Mutex::new(to_client));
    let ended = Arc::new(AtomicBool::new(false));
    tokio::spawn(answered(
        from_server,
        Arc::clone(&to_client),
        Arc::clone(&ended),
        Arc::clone(&shared),
    ));
    sent(from_client, to_server, &to_client, &ended, &shared).await;
    shared.open.send_modify(|open| *open -= 1);
}

/// Carries what the client sends to the server until the client closes its side, but for the
/// statement that ends the connection, and anything after it.
async fn sent(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    client: &Arc<Mutex<OwnedWriteHalf>>,
    ended: &AtomicBool,
    shared: &Shared,
) {
    let mut chunk = vec![0; 16 * 1024];
    while let Ok(read) = from.read(&mut chunk).await {
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        if ended.load(Ordering::SeqCst) {
            continue;
        }
        let frame = (shared.ending.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(frame) = frame {
            ended.store(true, Ordering::SeqCst);
            tokio::spawn(ending(
                Arc::clone(client),
                frame,
                shared.closing.subscribe(),
            ));
            continue;
        }
        if to.write_all(bytes).await.is_err() {
            break;
        }
    }
    drop(to.shutdown().await);
}

/// Carries what the server answers to the client until the server ends, and nothing once the
/// connection is ended; then closes the client's side, once it is to be closed where the relay
/// holds what the server ends.
async fn answered(
    mut from: OwnedReadHalf,
    to: Arc<Mutex<OwnedWriteHalf>>,
    ended: Arc<AtomicBool>,
    shared: Arc<Shared>,
) {
    let mut chunk = vec![0; 16 * 1024];
    while let Ok(read) = from.read(&mut chunk).await {
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        if !ended.load(Ordering::SeqCst) && to.lock().await.write_all(bytes).await.is_err() {
            break;
        }
    }
    if ended.load(Ordering::SeqCst) {
        return;
    }
    if shared.holding.load(Ordering::SeqCst) {
        drop(
            shared
                .closing
                .subscribe()
                .wait_for(|closing| *closing)
                .await,
        );
    }
    drop(to.lock().await.shutdown().await);
}

/// Answers the client of an ended connection with `frame`, then closes it once `closing` says so.
async fn ending(
    client: Arc<Mutex<OwnedWriteHalf>>,
    frame: Frame,
    mut closing: watch::Receiver<bool>,
) {
    let mut client = client.lock().await;
    drop(client.write_all(&framed(frame)).await);
    drop(closing.wait_for(|closing| *closing).await);
    drop(client.shutdown().await);
}

/// Returns the error message of `frame`'s fields as the server's protocol frames it.
fn framed(frame: Frame) -> Vec<u8> {
    let mut fields = Vec::new();
    for &(field, value) in frame {
        fields.push(field);
        fields.extend_from_slice(value.as_bytes());
        fields.push(0);
    }
    fields.push(0);
    let length = u32::try_from(fields.len() + 4).unwrap();
    let mut message = vec![b'E'];
    message.extend_from_slice(&length.to_be_bytes());
    message.extend(fields);
    message
}
