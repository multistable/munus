// SPDX-License-Identifier: Apache-2.0
//! A space served as a host serves one in development: the machine on the embedded store in
//! memory, whose clock is a held one; the space's follower and the courier's loop running beside
//! the server, on one seam; and the loop's reports telling the held clock each pass's time. So a
//! wait is held and woken as it is in a running server, and a move of the clock is answered after
//! the loop's own pass.

use std::net::{SocketAddr, TcpListener as Listening};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use api_http::{Clock as Served, HeldClock, Mode, Server, Stop};
use kernel::shape::ledger::{Name, Space, Time};
use kernel::shape::parties::Principal;
use machine::{Machine, Setting, courier, follow};
use store::MemoryAnchor;
use store_embedded::{Clock, Embedded, Memory};
use tokio::sync::{Notify, oneshot};

use super::served::{RULE, TOKEN, act, dev};

/// The time the held clock starts at, in the store's seconds.
pub const START: u64 = 100;

/// The longest the seam keeps a listener without a nudge: it may wake one sooner, never later.
const TICK: Duration = Duration::from_millis(20);

/// The store's clock: what the held clock holds.
#[derive(Clone, Debug)]
struct Held(Arc<HeldClock>);

impl Clock for Held {
    fn now(&self) -> Time {
        Time(self.0.now())
    }
}

/// The seam: a nudge kept for the space's follower and one for the courier's loop, each listener
/// woken by its own, or after a tick.
#[derive(Clone, Debug, Default)]
struct Seam(Arc<(Notify, Notify)>);

impl follow::Nudge for Seam {
    fn nudge(&self, _: &Space) {
        self.0.0.notify_one();
        self.0.1.notify_one();
    }

    fn nudged(&self, _: &Space, _: Time) -> impl Future<Output = ()> + std::marker::Send {
        let seam = self.clone();
        async move {
            let _woken = tokio::time::timeout(TICK, seam.0.0.notified()).await;
        }
    }

    fn nudged_any(&self, _: Time) -> impl Future<Output = ()> + std::marker::Send {
        let seam = self.clone();
        async move {
            let _woken = tokio::time::timeout(TICK, seam.0.1.notified()).await;
        }
    }
}

/// A space `dev` served over HTTP on a held clock, until it is dropped.
pub struct Live {
    /// The address the server listens on.
    pub address: SocketAddr,
    /// The held clock.
    pub clock: Arc<HeldClock>,
    /// The store in memory, kept while the space stands.
    _place: Memory<Held>,
    /// What stops the server.
    stop: Option<oneshot::Sender<()>>,
    /// The server's thread.
    ran: Option<JoinHandle<()>>,
}

impl Live {
    /// Serves `dev`, as the machine makes it, on a store in memory named `name`, its clock held
    /// at [`START`], where the owner has declared the role `agent` and each of `agents` has
    /// registered, each through the client.
    pub fn new(name: &str, agents: &[&str]) -> Self {
        let seam = Seam::default();
        let nudging = seam.clone();
        let clock = Arc::new(HeldClock::new(START, move || {
            follow::Nudge::nudge(&nudging, &Space(Name("dev".to_owned())));
        }));
        let place = Memory::new(name, Held(Arc::clone(&clock))).unwrap();
        let setting = Setting::new(
            Space(Name("dev".to_owned())),
            Principal(Name("owner".to_owned())),
        );
        let machine =
            Machine::new(place.open().unwrap(), MemoryAnchor::new(), setting).nudging(seam.clone());
        let courier_store = place.open().unwrap();
        let listening = Listening::bind("127.0.0.1:0").unwrap();
        let address = listening.local_addr().unwrap();
        listening.set_nonblocking(true).unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let reporting = Arc::clone(&clock);
        let serving = Served::Held(Arc::clone(&clock));
        let ran = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                machine.make().await.unwrap();
                let machine = Arc::new(machine);
                let (following, passing) = (Arc::clone(&machine), Arc::clone(&machine));
                let follow_seam = seam.clone();
                drop(tokio::spawn(async move {
                    loop {
                        let _failed = follow::follow(&*following, &follow_seam).await;
                    }
                }));
                drop(tokio::spawn(async move {
                    let machines: [&Machine<Embedded<Held>, MemoryAnchor>; 1] = [&*passing];
                    loop {
                        let _failed = courier::run(&courier_store, &machines, &seam, |passes| {
                            reporting.reported(passes.at.0);
                        })
                        .await;
                    }
                }));
                let listener = tokio::net::TcpListener::from_std(listening).unwrap();
                let _ran = Server::new(
                    listener,
                    machine,
                    std::sync::Arc::new(machine::Development::new(TOKEN)),
                    Mode::Development,
                    serving,
                )
                .run(async {
                    let _stopped = stopped.await;
                    Stop::Now
                })
                .await;
            });
        });
        let live = Self {
            address,
            clock,
            _place: place,
            stop: Some(stop),
            ran: Some(ran),
        };
        live.client("owner").act(&dev(), &act(RULE)).unwrap();
        for agent in agents {
            let registration = format!(
                r#"{{"id":"r-{agent}","act":"take","as":{{"seat":"agent/{agent}"}},"declared":["agent/{agent}"]}}"#
            );
            live.client(agent).act(&dev(), &act(&registration)).unwrap();
        }
        live
    }

    /// A client of the server by the principal `who`, seated at `agent/<who>`.
    pub fn client(&self, who: &str) -> client::Client {
        super::served::client_of(self.address, who)
    }

    /// The bytes of a `POST` of `body` to `path`, by `who`, with the token.
    pub fn post(&self, who: &str, path: &str, body: &str) -> Vec<u8> {
        super::served::posted(self.address, who, path, body)
    }

    /// Writes `bytes` on a connection of its own, and reads every byte of the answer.
    pub fn sent(&self, bytes: &[u8]) -> Vec<u8> {
        super::served::sent_to(self.address, bytes)
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _sent = stop.send(());
        }
        if let Some(ran) = self.ran.take() {
            let _ran = ran.join();
        }
    }
}
