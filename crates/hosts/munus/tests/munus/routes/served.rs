// SPDX-License-Identifier: Apache-2.0
//! A space as the machine makes it, `dev` owned by `owner`, on the embedded store in memory behind
//! the storage suite's `Faults`, served by `api-http` on a port of the loopback address on a
//! runtime of its own; a client of it for each principal; and a call written byte for byte.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener as Listening, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use api_http::{Bounds, Clock as Clocked, Mode, Server, Stop, Unserved};
use client::Client;
use kernel::shape::ledger::{Name, Space, Time};
use kernel::shape::parties::Principal;
use machine::{Failed, Machine, Setting};
use store::{Advance, Anchor, Anchored, Checkpoint, Error, MemoryAnchor};
use store_embedded::{Clock, Embedded, Memory};
use store_suite::Faults;
use tokio::sync::oneshot;
use wire::{Act, AgentSeat, Text};

/// The token the server lets a call in by.
pub const TOKEN: &str = "dev_0123456789abcdef0123456789abcdef";

/// The owner's `rule` of the role `agent`, whose seats are keys, open to any principal.
pub const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// The machine the server asks.
pub type Served = Machine<Faults<Embedded<Hands>>, Armed>;

/// The anchor in memory, which fails its next call with the error a test arms it with, and
/// refuses as many of its next advances as a test says as behind.
#[derive(Debug, Default)]
pub struct Armed {
    /// The anchor every call reaches, but the one armed.
    anchor: MemoryAnchor,
    /// The error the next call fails with, where one is armed.
    failing: Arc<Mutex<Option<Error>>>,
    /// How many of the next advances to refuse as behind.
    behind: Arc<AtomicUsize>,
}

impl Armed {
    /// The error the next call fails with, where one is armed, disarmed.
    fn failed(&self) -> Option<Error> {
        self.failing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl Anchor for Armed {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        let failed = self.failed();
        async move {
            match failed {
                Some(error) => Err(error),
                None => self.anchor.read().await,
            }
        }
    }

    fn advance(
        &self,
        to: Advance,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        let failed = self.failed().or_else(|| {
            let behind = (self.behind).try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            });
            behind.is_ok().then_some(Error::AdvanceBehind)
        });
        async move {
            match failed {
                Some(error) => Err(error),
                None => self.anchor.advance(to).await,
            }
        }
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        let failed = self.failed();
        async move {
            match failed {
                Some(error) => Err(error),
                None => self.anchor.record(checkpoint).await,
            }
        }
    }
}

/// The clock of the store, which stands where a test leaves it.
#[derive(Clone, Debug, Default)]
pub struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// A space served over HTTP until it is dropped.
pub struct World {
    /// The address the server listens on.
    pub address: SocketAddr,
    /// The machine the server asks, whose store a test may arm a fault in.
    pub machine: Arc<Served>,
    /// The error the anchor's next call fails with, where a test arms one.
    pub anchor: Arc<Mutex<Option<Error>>>,
    /// How many of the anchor's next advances to refuse as behind, moving nothing, as where
    /// another writer moved it past them: each decision they meet is made again.
    pub behind: Arc<AtomicUsize>,
    /// Each call the machine took to no answer that the server told its host of, in order.
    pub told: Arc<Mutex<Vec<Failed>>>,
    /// The store in memory, kept while the world stands.
    _place: Memory<Hands>,
    /// What stops the server.
    stop: Option<oneshot::Sender<()>>,
    /// The server's thread.
    ran: Option<JoinHandle<Result<(), Unserved>>>,
}

impl World {
    /// Serves the space `dev`, as the machine makes it, on a store in memory named `name`, where
    /// the owner has declared the role `agent` and each of `agents` has registered at its own
    /// seat, each through the client.
    pub fn new(name: &str, agents: &[&str]) -> Self {
        Self::bounded(name, agents, Bounds::STANDARD)
    }

    /// Serves the space as [`World::new`] does, holding callers to `bounds`.
    pub fn bounded(name: &str, agents: &[&str], bounds: Bounds) -> Self {
        let place = Memory::new(name, Hands::default()).unwrap();
        let setting = Setting::new(
            Space(Name("dev".to_owned())),
            Principal(Name("owner".to_owned())),
        );
        let anchor = Arc::new(Mutex::new(None));
        let behind = Arc::new(AtomicUsize::new(0));
        let armed = Armed {
            anchor: MemoryAnchor::new(),
            failing: Arc::clone(&anchor),
            behind: Arc::clone(&behind),
        };
        let machine = Machine::new(Faults::new(place.open().unwrap()), armed, setting);
        let made = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(machine.make());
        made.unwrap();
        let machine = Arc::new(machine);
        let listening = Listening::bind("127.0.0.1:0").unwrap();
        let address = listening.local_addr().unwrap();
        listening.set_nonblocking(true).unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = Arc::clone(&machine);
        let told = Arc::new(Mutex::new(Vec::new()));
        let telling = Arc::clone(&told);
        let ran = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listening).unwrap();
                Server::new(
                    listener,
                    serving,
                    std::sync::Arc::new(machine::Development::new(TOKEN)),
                    Mode::Development,
                    Clocked::System,
                )
                .bounded(bounds)
                .telling(move |failed| telling.lock().unwrap().push(failed.clone()))
                .run(async {
                    let _stopped = stopped.await;
                    Stop::Now
                })
                .await
            })
        });
        let world = Self {
            address,
            machine,
            anchor,
            behind,
            told,
            _place: place,
            stop: Some(stop),
            ran: Some(ran),
        };
        world.client("owner").act(&dev(), &act(RULE)).unwrap();
        for agent in agents {
            let registration = format!(
                r#"{{"id":"r-{agent}","act":"take","as":{{"seat":"agent/{agent}"}},"declared":["agent/{agent}"]}}"#
            );
            world
                .client(agent)
                .act(&dev(), &act(&registration))
                .unwrap();
        }
        world
    }

    /// A client of the server by the principal `who`, seated at `agent/<who>`, that tries a call
    /// again quickly.
    pub fn client(&self, who: &str) -> Client {
        client_of(self.address, who)
    }

    /// The bytes of a `POST` of `body` to the route `route` of `dev`, by `who`, with the token.
    pub fn post(&self, who: &str, route: &str, body: &str) -> Vec<u8> {
        posted(self.address, who, &format!("/v1/spaces/dev/{route}"), body)
    }

    /// Writes `bytes` on a connection of its own, and reads every byte of the answer.
    pub fn sent(&self, bytes: &[u8]) -> Vec<u8> {
        sent_to(self.address, bytes)
    }
}

/// A client of the server at `address` by the principal `who`, seated at `agent/<who>`, that tries
/// a call again quickly.
pub fn client_of(address: SocketAddr, who: &str) -> Client {
    Client::new(address, TOKEN, &Text::new(who).unwrap())
        .unwrap()
        .seated(AgentSeat::new(Text::new(&format!("agent/{who}")).unwrap()))
        .backoff(Duration::from_millis(1), Duration::from_millis(8))
        .deadline(Duration::from_secs(2))
}

/// The bytes of a `POST` of `body` to `path` of the server at `address`, by `who`, with the token.
pub fn posted(address: SocketAddr, who: &str, path: &str, body: &str) -> Vec<u8> {
    format!(
        "POST {path} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {TOKEN}\r\nmunus-principal: {who}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    )
    .into_bytes()
}

/// Writes `bytes` on a connection of its own to `address`, and reads every byte of the answer.
pub fn sent_to(address: SocketAddr, bytes: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream.write_all(bytes).unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    answer
}

impl Drop for World {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _sent = stop.send(());
        }
        if let Some(ran) = self.ran.take() {
            let _ran = ran.join();
        }
    }
}

/// The space the server serves, as the wire's text.
pub fn dev() -> Text {
    Text::new("dev").unwrap()
}

/// The act a line of the wire carries.
pub fn act(line: &str) -> Act {
    serde_json::from_str(line).unwrap()
}
