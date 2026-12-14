// SPDX-License-Identifier: Apache-2.0
//! The server as one value, [`Server`], made of what its host gives it, and its run: it accepts
//! each connection on its listener while it holds fewer than its bound, serves each on a task of
//! its own with hyper's HTTP/1.1, one call to a connection, until its [`Stop`]. Stopped now, it
//! accepts no more and drops every connection it holds, a call in the middle among them. Stopped
//! to drain, its readiness fails first, while it serves on for the time the stop gives, so that
//! whoever sends it calls stops; then it accepts no more, lets every wait go, lets each other call
//! in flight end within the bound on a drain's time, and drops what is left.

use std::fmt;
use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use machine::{Failed, Identity, Speak};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use wire::Text;

use crate::clock::Clock;
use tokio::task::JoinSet;

use crate::answer::Mode;
use crate::bounds::Bounds;
use crate::call::{Phase, Serving, answered};
use crate::race::{Raced, raced};

/// How long the server waits after its listener fails to accept a connection, as when the
/// process has no file left to open, before it tries again.
const AFTER_A_FAILED_ACCEPT: Duration = Duration::from_millis(100);

/// The HTTP API of munus as one value: what its host gives it, the listener it accepts on, the
/// machine it asks, the identity seam's adapter it lets a call in by, the mode every answer states
/// and the clock the store reads; and the bounds it holds callers to, [`Bounds::STANDARD`] unless a test gives others.
///
/// # Examples
///
/// ```no_run
/// # async fn serve<M: machine::Speak + 'static>(machine: std::sync::Arc<M>) -> Result<(), munus_api_http::Unserved> {
/// use std::sync::Arc;
///
/// use machine::Development;
/// use munus_api_http::{Clock, Mode, Server};
///
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(munus_api_http::Unserved::Unaddressed)?;
/// let identity = Arc::new(Development::new("dev_0123"));
/// let server = Server::new(listener, machine, identity, Mode::Development, Clock::System);
/// server.run(std::future::pending()).await
/// # }
/// ```
pub struct Server<M> {
    /// The listener it accepts connections on.
    listener: TcpListener,
    /// What every connection shares.
    serving: Serving<M>,
}

/// How a server stops.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use munus_api_http::Stop;
///
/// assert_ne!(Stop::Now, Stop::Draining(Duration::from_secs(5)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// At once: it accepts no more, and drops every connection it holds, a call in the middle
    /// among them.
    Now,
    /// After a drain: its readiness fails at once, while it serves on for this long, so that
    /// whoever sends it calls stops; then it accepts no more, lets every wait go, unanswered, and
    /// lets each other call in flight end within [`Bounds::drain_time`], dropping what is left.
    Draining(Duration),
}

/// Why a server did not run.
#[derive(Debug)]
pub enum Unserved {
    /// Its listener is not on `127.0.0.1`, the one address a server in development serves.
    NotLoopback(SocketAddr),
    /// Its listener's address could not be read.
    Unaddressed(io::Error),
}

impl fmt::Display for Unserved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoopback(at) => write!(
                formatter,
                "the listener is on {at}, and a server in development listens on 127.0.0.1 alone"
            ),
            Self::Unaddressed(error) => {
                write!(
                    formatter,
                    "the listener's address could not be read: {error}"
                )
            }
        }
    }
}

impl std::error::Error for Unserved {}

impl<M: Speak + 'static> Server<M> {
    /// Returns the server that accepts calls on `listener` and asks `machine` each, letting a call
    /// in by `identity`, stating `mode` on every answer, serving the held clock's route where `clock`
    /// is held, within [`Bounds::STANDARD`].
    #[must_use]
    pub fn new(
        listener: TcpListener,
        machine: Arc<M>,
        identity: Arc<dyn Identity>,
        mode: Mode,
        clock: Clock,
    ) -> Self {
        Self {
            listener,
            serving: Serving {
                machine,
                identity,
                mode,
                clock,
                bounds: Bounds::STANDARD,
                waits: Semaphore::new(Bounds::STANDARD.waits),
                told: None,
                phase: watch::Sender::new(Phase::Serving),
                chartered: Vec::new(),
            },
        }
    }

    /// Returns the same server, telling `tell` of each call the machine took to no answer and
    /// that it answers with no word of what failed: a fault, the store's error, or a commit whose
    /// answer was lost. So the host writes those words where its operator reads them, and no
    /// answer carries them.
    #[must_use]
    pub fn telling(mut self, tell: impl Fn(&Failed) + Send + Sync + 'static) -> Self {
        self.serving.told = Some(Box::new(tell));
        self
    }

    /// Returns the same server, refusing `chartered` each `rule` that names one of `roles`: the
    /// roles its host's settings declare, which the host made stand before it listened, and
    /// whose one writer the settings are.
    #[must_use]
    pub fn chartered(mut self, roles: Vec<Text>) -> Self {
        self.serving.chartered = roles;
        self
    }

    /// Returns the same server, holding its callers to `bounds`.
    #[must_use]
    pub fn bounded(mut self, bounds: Bounds) -> Self {
        self.serving.bounds = bounds;
        self.serving.waits = Semaphore::new(bounds.waits);
        self
    }

    /// Runs the server until `stop` is ready, then stops as it says ([`Stop`]), before it
    /// returns.
    ///
    /// # Errors
    ///
    /// An [`Unserved`] where it serves in development and its listener is not on `127.0.0.1`, or
    /// where its listener's address could not be read; it then serves nothing.
    pub async fn run(self, stop: impl Future<Output = Stop>) -> Result<(), Unserved> {
        served_at(
            self.serving.mode,
            self.listener.local_addr().map_err(Unserved::Unaddressed)?,
        )?;
        let serving = Arc::new(self.serving);
        let mut accepting = Accepting {
            listener: self.listener,
            slots: Arc::new(Semaphore::new(serving.bounds.connections)),
            connections: JoinSet::new(),
        };
        if let Stop::Draining(serving_on) = accepting.until(&serving, stop).await {
            serving.phase.send_replace(Phase::Draining);
            accepting
                .until(&serving, tokio::time::sleep(serving_on))
                .await;
            serving.phase.send_replace(Phase::Closing);
            let Accepting {
                listener,
                mut connections,
                ..
            } = accepting;
            drop(listener);
            let ended = async { while connections.join_next().await.is_some() {} };
            drop(tokio::time::timeout(serving.bounds.drain_time, ended).await);
            connections.shutdown().await;
            return Ok(());
        }
        accepting.connections.shutdown().await;
        Ok(())
    }
}

/// What a running server accepts connections with: its listener, its connections' slots, and the
/// connections it serves.
struct Accepting {
    /// The listener.
    listener: TcpListener,
    /// The slots, one taken for each connection held.
    slots: Arc<Semaphore>,
    /// The connections served, each on a task of its own.
    connections: JoinSet<()>,
}

impl Accepting {
    /// Accepts each connection while it holds fewer than its bound, serving each with `serving`,
    /// until `stop` is ready; returns what `stop` gives.
    async fn until<M: Speak + 'static, T>(
        &mut self,
        serving: &Arc<Serving<M>>,
        stop: impl Future<Output = T>,
    ) -> T {
        let mut stop = pin!(stop);
        loop {
            let acquired = Arc::clone(&self.slots).acquire_owned();
            let slot = match raced(stop.as_mut(), acquired).await {
                Raced::Stopped(stopped) => return stopped,
                Raced::Done(Ok(slot)) => slot,
                Raced::Done(Err(_)) => return stop.await,
            };
            match raced(stop.as_mut(), self.listener.accept()).await {
                Raced::Stopped(stopped) => return stopped,
                Raced::Done(Ok((stream, _))) => {
                    (self.connections).spawn(connection(Arc::clone(serving), stream, slot));
                }
                Raced::Done(Err(_)) => tokio::time::sleep(AFTER_A_FAILED_ACCEPT).await,
            }
            while self.connections.try_join_next().is_some() {}
        }
    }
}

/// Says that `at`, a listener's address, is one a server in `mode` serves: `127.0.0.1` alone in
/// development; any in production, whose host gives the address its settings name.
///
/// # Errors
///
/// [`Unserved::NotLoopback`] in development for any other address, IPv6's loopback and the rest of
/// `127.0.0.0/8` among them.
fn served_at(mode: Mode, at: SocketAddr) -> Result<(), Unserved> {
    if mode == Mode::Production || at.ip() == Ipv4Addr::LOCALHOST {
        Ok(())
    } else {
        Err(Unserved::NotLoopback(at))
    }
}

/// Serves one connection, `stream`, with hyper's HTTP/1.1 within the bounds of `serving`, holding
/// `slot` until it closes: one call, then the connection closes. A head that does not come whole
/// in its time, a caller that leaves and a body cut off each close it with no answer.
async fn connection<M: Speak + 'static>(
    serving: Arc<Serving<M>>,
    stream: TcpStream,
    slot: OwnedSemaphorePermit,
) {
    let bounds = serving.bounds;
    let service = service_fn(move |request| answered(Arc::clone(&serving), request));
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(bounds.head_time)
        .max_buf_size(bounds.head)
        .max_headers(bounds.headers)
        .keep_alive(false)
        .auto_date_header(false);
    let _closed = builder
        .serve_connection(TokioIo::new(stream), service)
        .await;
    drop(slot);
}

#[cfg(test)]
mod tests {
    use super::{Mode, Unserved, served_at};

    /// A server in development serves a listener on `127.0.0.1` alone.
    ///
    /// Scenario: listeners' addresses: `127.0.0.1` on two ports, every address, another of
    /// `127.0.0.0/8`, IPv6's loopback and every IPv6 address.
    ///
    /// Expected behavior:
    /// - the two on `127.0.0.1` are served;
    /// - each other is refused as not the loopback's, naming the address.
    #[test]
    fn a_server_serves_a_listener_on_127_0_0_1_alone() {
        let at = |text: &str| text.parse().unwrap();
        let loopback = |at| served_at(Mode::Development, at);
        let served = ["127.0.0.1:0", "127.0.0.1:7117"].map(|text| loopback(at(text)).is_ok());
        let refused = ["0.0.0.0:7117", "127.0.0.2:7117", "[::1]:7117", "[::]:7117"]
            .map(|text| matches!(loopback(at(text)), Err(Unserved::NotLoopback(named)) if named == at(text)));

        assert_eq!(served, [true, true]);
        assert_eq!(refused, [true; 4]);
    }

    /// A server in production serves a listener on any address its host gives it.
    ///
    /// Scenario: the same listeners' addresses, served in production.
    ///
    /// Expected behavior:
    /// - each is served.
    #[test]
    fn a_production_server_serves_a_listener_on_any_address() {
        let addresses = [
            "127.0.0.1:7117",
            "0.0.0.0:7117",
            "10.0.4.7:7117",
            "[::]:7117",
        ];

        let served =
            addresses.map(|text| served_at(Mode::Production, text.parse().unwrap()).is_ok());

        assert_eq!(served, [true; 4]);
    }
}
