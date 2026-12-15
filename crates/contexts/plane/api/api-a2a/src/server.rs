// SPDX-License-Identifier: Apache-2.0
//! The edge as one value, [`Server`], made of what its host gives it, and its run, over
//! `listen::run`; what stands around it, [`Facing`], and the bounds it holds callers to, [`BOUNDS`].

use std::fmt;
use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use listen::{Bounds, Phases, Stop};
use machine::{Failed, Identity, Speak};
use tokio::net::TcpListener;
use wire::Text;

use crate::call::Serving;
use crate::caller::Callers;

/// The bounds the edge holds its callers to, each chosen so:
///
/// - `body`, 1 MiB: the wire's [`BODY_BOUND`](wire::BODY_BOUND), since a message sent here is an
///   act's content;
/// - `head`, 16 KiB, `headers`, 32, and 10 s to send a head or a body: as the HTTP API's, for a
///   client of A2A sends about ten headers, and a proxy adds its own;
/// - `connections`, 64: the HTTP API of the same process holds 128, and the two together stay
///   below macOS's default limit of 256 open files, which the store's files share;
/// - `drain_time`, 10 s: as the HTTP API's, so that the two end their drains together.
pub const BOUNDS: Bounds = Bounds {
    body: wire::BODY_BOUND,
    head: 16_384,
    headers: 32,
    head_time: Duration::from_secs(10),
    body_time: Duration::from_secs(10),
    connections: 64,
    drain_time: Duration::from_secs(10),
};

/// What stands around the edge: values alone, each its host's to choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facing {
    /// The one space served.
    pub space: Text,
    /// What every agent's URL begins with, with no `/` at its end: what a client calls it by.
    pub base: String,
    /// The hosts a call may name, and the address the edge may listen on.
    pub hosts: Hosts,
    /// The seat each principal acts as.
    pub callers: Callers,
    /// Who may read a card.
    pub cards: Cards,
    /// The address, `<role>/<key>`, whose card the host's own root gives, where it gives one.
    pub root: Option<Text>,
    /// The issuers of the tokens a call may carry, which a card names; none where none is named.
    pub issuers: Vec<Issuer>,
}

/// The hosts a call may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hosts {
    /// This machine's loopback address alone, as `127.0.0.1` or `localhost`, so that a web page
    /// whose own name was rebound to this machine is not served; and the edge listens there alone.
    Loopback,
    /// Any.
    Any,
}

/// Who may read a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cards {
    /// Anyone, with no credential.
    Anyone,
    /// Whoever the identity seam lets in.
    LetIn,
}

/// An issuer whose tokens a call may carry, as a card names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its `iss`.
    pub issuer: String,
    /// The audience it issues them for.
    pub audience: String,
}

/// What the edge tells its host of a call, which no answer says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told<'a> {
    /// The machine took the call to no answer.
    Failed(&'a Failed),
    /// The call's principal, this one, has no seat to act as.
    Unseated(&'a Text),
}

/// A2A over a machine, as one value.
///
/// # Examples
///
/// ```no_run
/// # async fn serve<M: machine::Speak + 'static>(machine: std::sync::Arc<M>) -> Result<(), Box<dyn std::error::Error>> {
/// use std::sync::Arc;
///
/// use machine::Development;
/// use munus_api_a2a::{Callers, Cards, Facing, Hosts, Others, Server};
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

impl<M: Speak + 'static> Server<M> {
    /// Returns the edge that accepts calls on `listener` and asks `machine` each, letting a call in
    /// by `identity`, and standing as `facing` says, within [`BOUNDS`].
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
                told: None,
            },
        }
    }

    /// Returns the same edge, telling `tell` of each call the machine took to no answer but what it
    /// has not built, whose words the answer carries, and of each principal it finds no seat for. So
    /// the host writes what no answer says where its operator reads it.
    #[must_use]
    pub fn telling(mut self, tell: impl Fn(Told<'_>) + Send + Sync + 'static) -> Self {
        self.serving.told = Some(Box::new(tell));
        self
    }

    /// Returns the same edge, holding its callers to `bounds`.
    #[must_use]
    pub const fn bounded(mut self, bounds: Bounds) -> Self {
        self.bounds = bounds;
        self.serving.bounds = bounds;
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
        let answers = Arc::new(self.serving);
        listen::run(self.listener, answers, self.bounds, Phases::new(), stop).await;
        Ok(())
    }
}
