// SPDX-License-Identifier: Apache-2.0
//! The edge as one value, [`Server`], made of what its host gives it, and its run, over
//! `listen::run`; and the bounds it holds callers to, [`BOUNDS`].

use std::fmt;
use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use listen::{Bounds, Held, Phases, Stop};
use machine::{Identity, Speak};
use tokio::net::TcpListener;

use crate::call::Serving;
use crate::facing::{Facing, Hosts, Told};

/// The bounds the edge holds its callers to, each chosen so:
///
/// - `body`, 1 MiB: the wire's [`BODY_BOUND`](wire::BODY_BOUND), since a message sent here is an
///   act's content;
/// - `head`, 16 KiB, `headers`, 32, and 10 s to send a head or a body, or for an answer to wait for
///   its caller to read: as the HTTP API's, for a client of A2A sends about ten headers, and a proxy
///   adds its own; a stream with nothing to send waits for no one;
/// - `connections`, 64: the HTTP API of the same process holds 128, and the two together stay
///   below macOS's default limit of 256 open files, which the store's files share; of them, calls
///   held open take `listen::share` of them together, 48, as the API's waits take theirs, so that
///   16 stay for cards, reads and cancels, whatever is held;
/// - `drain_time`, 10 s: as the HTTP API's, so that the two end their drains together.
pub const BOUNDS: Bounds = Bounds {
    body: wire::BODY_BOUND,
    head: 16_384,
    headers: 32,
    head_time: Duration::from_secs(10),
    body_time: Duration::from_secs(10),
    stall_time: Duration::from_secs(10),
    connections: 64,
    drain_time: Duration::from_secs(10),
};

/// A2A over a machine, as one value.
///
/// # Examples
///
/// ```no_run
/// # async fn serve<M: machine::Speak + 'static>(machine: std::sync::Arc<M>) -> Result<(), Box<dyn std::error::Error>> {
/// use std::sync::Arc;
///
/// use machine::Development;
/// use munus_api_a2a::{Callers, Cards, Declares, Facing, Hosts, Others, Server};
/// use wire::Text;
///
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
/// let facing = Facing {
///     space: Text::new("dev")?,
///     base: format!("http://{}", listener.local_addr()?),
///     hosts: Hosts::Loopback,
///     callers: Callers { named: [].into(), others: Others::Under(Text::new("a2a")?) },
///     cards: Cards::Anyone,
///     root: None,
///     issuers: Vec::new(),
///     declares: Declares::CharterOrRule,
/// };
/// let identity = Arc::new(Development::new("dev_0123").unstated("guest"));
/// Server::new(listener, machine, identity, facing).run(std::future::pending()).await?;
/// # Ok(())
/// # }
/// ```
pub struct Server<M> {
    /// The listener it accepts connections on.
    listener: TcpListener,
    /// The bounds it holds its callers to.
    bounds: Bounds,
    /// What every connection shares.
    serving: Serving<M>,
}

// jscpd:ignore-start: each server says in its own words why it did not run
/// Why the edge did not run.
#[derive(Debug)]
pub enum Unserved {
    /// Its listener is not on `127.0.0.1`, the one address it may listen on
    /// ([`Hosts::Loopback`]).
    NotLoopback(SocketAddr),
    /// Its listener's address could not be read.
    Unaddressed(io::Error),
}

impl fmt::Display for Unserved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoopback(at) => {
                write!(formatter, "A2A listens on {at}, and may on 127.0.0.1 alone")
            }
            Self::Unaddressed(error) => {
                write!(formatter, "A2A's listener has no address to read: {error}")
            }
        }
    }
}

impl std::error::Error for Unserved {}
// jscpd:ignore-end

impl<M> Server<M> {
    /// Returns the edge that accepts calls on `listener` and asks `machine` each, letting a call in
    /// by `identity`, and standing as `facing` says, within [`BOUNDS`]. Building it asks nothing of
    /// the machine.
    #[must_use]
    pub fn new(
        listener: TcpListener,
        machine: Arc<M>,
        identity: Arc<dyn Identity>,
        facing: Facing,
    ) -> Self {
        Self {
            listener,
            bounds: BOUNDS,
            serving: Serving {
                machine,
                identity,
                facing,
                bounds: BOUNDS,
                held: Held::new(listen::share(BOUNDS.connections)),
                phases: Phases::new(),
                told: None,
            },
        }
    }
}

impl<M: Speak + 'static> Server<M> {
    /// Returns the same edge, telling `tell` of each call the machine took to no answer but what it
    /// has not built, whose words the answer carries, and of each principal it finds no seat for. So
    /// the host writes what no answer says where its operator reads it.
    #[must_use]
    pub fn telling(mut self, tell: impl Fn(Told<'_>) + Send + Sync + 'static) -> Self {
        self.serving.told = Some(Arc::new(tell));
        self
    }

    /// Returns the same edge, holding its callers to `bounds`, and its held calls to their share
    /// of its connections.
    #[must_use]
    pub fn bounded(mut self, bounds: Bounds) -> Self {
        self.bounds = bounds;
        self.serving.bounds = bounds;
        self.serving.held = Held::new(listen::share(bounds.connections));
        self
    }

    /// Runs the edge until `stop` is ready, then stops as it says ([`Stop`]), before it returns.
    ///
    /// # Errors
    ///
    /// An [`Unserved`] where a call must name this machine's loopback address and the listener is
    /// not on `127.0.0.1`, or where its address could not be read; it then serves nothing.
    pub async fn run(self, stop: impl Future<Output = Stop>) -> Result<(), Unserved> {
        let at = self.listener.local_addr().map_err(Unserved::Unaddressed)?;
        if self.serving.facing.hosts == Hosts::Loopback && at.ip() != Ipv4Addr::LOCALHOST {
            return Err(Unserved::NotLoopback(at));
        }
        let phases = self.serving.phases.clone();
        let answers = Arc::new(self.serving);
        listen::run(self.listener, answers, self.bounds, phases, stop).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use listen::{Phases, Unheld};
    use machine::Development;
    use wire::Text;

    use super::{BOUNDS, Server};
    use crate::caller::{Callers, Others};
    use crate::facing::{Cards, Declares, Facing, Hosts};

    /// An edge built by `Server::new` holds its callers to [`BOUNDS`], which its listener is given,
    /// and its held calls to their share of its connections.
    ///
    /// Scenario: an edge built on a listener of `127.0.0.1` over a machine that is asked nothing;
    /// then as many calls held as `listen::share` gives of `BOUNDS`' connections, and one more.
    ///
    /// Expected behavior:
    /// - the bounds its listener is given and those its calls are held to are both `BOUNDS`;
    /// - each of those calls is held, and the one more is refused, the share full.
    #[test]
    fn an_edge_is_built_within_its_bounds() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .unwrap();
        let listener = (runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))).unwrap();
        let identity = Arc::new(Development::new("dev_00112233445566778899aabbccddee"));
        let facing = Facing {
            space: Text::new("dev").unwrap(),
            base: "https://here.example".to_owned(),
            hosts: Hosts::Loopback,
            callers: Callers {
                named: [].into(),
                others: Others::Nobody,
            },
            cards: Cards::Anyone,
            root: None,
            issuers: Vec::new(),
            declares: Declares::Charter,
        };
        let edge = Server::new(listener, Arc::new(()), identity, facing);
        let (phases, share) = (Phases::new(), listen::share(BOUNDS.connections));

        let held: Vec<_> = (0..=share)
            .map(|_| edge.serving.held.take(&phases))
            .collect();

        assert_eq!((edge.bounds, edge.serving.bounds), (BOUNDS, BOUNDS));
        assert!(held.iter().take(share).all(Result::is_ok));
        assert_eq!(
            held.last().and_then(|last| last.as_ref().err()),
            Some(&Unheld::Full)
        );
    }

    /// The edge's bound on a stall is a head's time, 10 s, as the HTTP API's is, so that a caller
    /// that stops reading its answer holds its place no longer than one that stops sending its head.
    ///
    /// Scenario: the bounds the edge holds its callers to.
    ///
    /// Expected behavior:
    /// - the bound on a stall is the bound on a head's time, 10 s.
    #[test]
    fn the_edge_s_bound_on_a_stall_is_a_head_s_time() {
        let bounds = BOUNDS;

        let (stall, head) = (bounds.stall_time, bounds.head_time);

        assert_eq!(
            (stall, head),
            (Duration::from_secs(10), Duration::from_secs(10))
        );
    }
}
