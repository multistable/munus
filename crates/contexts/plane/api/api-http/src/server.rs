// SPDX-License-Identifier: Apache-2.0
//! The server as one value, [`Server`], made of what its host gives it, and its run: its listener
//! accepts each call within the bounds and the calls are answered until its [`Stop`]
//! (`listen::run`). Stopped to drain, its readiness fails first, while it serves on for the time the
//! stop gives, and each wait it holds is answered at once, as it stands; then it lets each other
//! call in flight end. Stopped at once, it lets every wait go unanswered.

use std::fmt;
use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use listen::{Held, Phases, Stop};
use machine::{Failed, Identity, Speak};
use tokio::net::TcpListener;
use wire::Text;

use crate::answer::Mode;
use crate::bounds::Bounds;
use crate::call::{Serving, Stated};
use crate::clock::Clock;
use crate::known::Known;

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

impl<M> Serving<M> {
    /// Returns what every connection of a server over `machine` shares, letting a call in by
    /// `identity`, stating `mode` and reading `clock`: the bounds [`Bounds::STANDARD`], and the
    /// waits held to their share of them; and the fields of a body, read from the published schemas.
    fn new(machine: Arc<M>, identity: Arc<dyn Identity>, mode: Mode, clock: Clock) -> Self {
        Self {
            machine,
            identity,
            mode,
            clock,
            known: Known::published(),
            bounds: Bounds::STANDARD,
            waits: Held::new(Bounds::STANDARD.waits),
            told: None,
            phases: Phases::new(),
            stated: None,
        }
    }
}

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
            serving: Serving::new(machine, identity, mode, clock),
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

    /// Returns the same server, stating to its operator, in each space's health, the release
    /// `version` of the program that serves, and the count `dropped` gives at each read of the
    /// lines its log has dropped since it started. A server whose host states neither answers a
    /// read of a space's health as not built.
    #[must_use]
    pub fn stating(
        mut self,
        version: Text,
        dropped: impl Fn() -> u64 + Send + Sync + 'static,
    ) -> Self {
        self.serving.stated = Some(Stated {
            version,
            dropped: Box::new(dropped),
        });
        self
    }

    /// Returns the same server, holding its callers to `bounds`.
    #[must_use]
    pub fn bounded(mut self, bounds: Bounds) -> Self {
        self.serving.bounds = bounds;
        self.serving.waits = Held::new(bounds.waits);
        self
    }

    /// Runs the server until `stop` is ready, then stops as it says ([`Stop`]), before it
    /// returns. Stopped to drain, its readiness fails at once, while it serves on; then it lets
    /// every wait go, unanswered, and each other call in flight end within [`Bounds::drain_time`].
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
        let (bounds, phases) = (self.serving.bounds.listening(), self.serving.phases.clone());
        listen::run(self.listener, Arc::new(self.serving), bounds, phases, stop).await;
        Ok(())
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use listen::{Phases, Unheld};
    use machine::Development;

    use super::{Bounds, Clock, Mode, Serving, Unserved, served_at};

    /// What every connection of a server shares, as `Server::new` builds it, holds its callers to
    /// the standard bounds, which the server gives its listener, and its waits to their share of
    /// them.
    ///
    /// Scenario: what a server's connections share, built over a machine that is asked nothing;
    /// then as many waits held as the standard bounds give waits, and one more.
    ///
    /// Expected behavior:
    /// - its bounds are `Bounds::STANDARD`;
    /// - each of those waits is held, and the one more is refused, the share full.
    #[test]
    fn a_server_is_built_within_the_standard_bounds() {
        let identity = Arc::new(Development::new("dev_00112233445566778899aabbccddee"));
        let serving = Serving::new(Arc::new(()), identity, Mode::Development, Clock::System);
        let (phases, waits) = (Phases::new(), Bounds::STANDARD.waits);

        let held: Vec<_> = (0..=waits).map(|_| serving.waits.take(&phases)).collect();

        assert_eq!(serving.bounds, Bounds::STANDARD);
        assert!(held.iter().take(waits).all(Result::is_ok));
        assert_eq!(
            held.last().and_then(|last| last.as_ref().err()),
            Some(&Unheld::Full)
        );
    }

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
