// SPDX-License-Identifier: Apache-2.0
//! The outbound call to an address that a user registered, guarded against a forged address.
//!
//! Such an address is a door's URL, or an A2A agent's that an operator fronts. A call is a `POST`
//! of a body ([`Egress::post`]) or a `GET` ([`Egress::get`]) to a URL, made in this order:
//!
//! 1. the URL is read: `http`, or `https` where the egress was secured ([`Egress::secured`]), with
//!    a host and no user or password ([`Unanswered::Address`], [`Unanswered::Scheme`]);
//! 2. its host is resolved, by the [`Resolve`] given, once; an address written in the URL, in any
//!    spelling the system's resolver reads as one, is read here as the address it is, and never
//!    resolved, but IPv6 with a zone, which the resolver alone reads into a scope;
//! 3. each address it resolved to is checked against the [`Policy`] the host gives, and the first
//!    the policy allows is the one called ([`Unanswered::Forbidden`] where none is);
//!    A secured egress calls `http` only to an address of this machine or of a private network
//!    in a range the policy names ([`Policy::names`]), as a development agent on the operator's own
//!    machine: any other it calls over `https` alone ([`Unanswered::Unencrypted`]);
//! 4. the connection is made to that address, and to no other, by the [`Connect`] given, the
//!    system's unless a test gives one: the host is never resolved again,
//!    so an answer of the resolver's that changes between the check and the connection (DNS
//!    rebinding) changes nothing. Over `https`, the handshake verifies the server's certificate
//!    against the egress's [`Trust`] and its name against the URL's host ([`Unanswered::Untrusted`]);
//! 5. the request is sent with the URL's host in `Host`, and the answer read whole: its status and
//!    its body. An answer of any status is the call's answer, a redirect among them, whose
//!    `Location` is never followed.
//!
//! An egress calls `http` alone unless it is secured, as the doors' and the A2A front's are: then
//! a public address is called over `https` alone, whatever range the policy names.
//!
//! What the crate caps ([`Caps`]): the time to connect, the handshake of `https` among it, the size
//! of the answer's body, and the calls made at once by one `Egress`; and the whole call,
//! resolution and the wait for a slot among it, by the time each call is given. A call given long
//! keeps its connection: one that is quiet is probed, so that it is not dropped for its quiet, and
//! its loss is noticed. The crate carries no policy of its own: the host says
//! which of the addresses that are not public it may call. What it refuses whatever the policy
//! says are the addresses of a cloud's metadata services, where an instance's credentials are
//! served.

mod call;
mod connect;
mod policy;
mod private;
mod resolve;
mod tls;
mod written;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use hyper::Method;
use socket2::{SockRef, TcpKeepalive};
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout_at};
use tokio_rustls::TlsConnector;

use call::Scheme;
pub use connect::{Connect, Connecting, Direct};
pub use policy::{Policy, Unread};
pub use resolve::{Resolve, Resolving, System};
pub use tls::{Trust, Untrustworthy};

/// How long a connection may be quiet before it is probed, and between probes: under the shortest
/// time after which a network between commonly drops a quiet one, 350 seconds.
const QUIET: Duration = Duration::from_secs(60);

/// The caps an [`Egress`] holds every call to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// The longest a connection is waited for, with its handshake over `https`.
    pub connect: Duration,
    /// The largest body of an answer, in bytes.
    pub largest: usize,
    /// The most calls made at once; a call past it waits for a slot within its own time.
    pub at_once: usize,
}

impl Caps {
    /// Five seconds to connect, an answer's body of at most 64 KiB, and 64 calls at once.
    pub const STANDARD: Self = Self {
        connect: Duration::from_secs(5),
        largest: 64 * 1_024,
        at_once: 64,
    };
}

/// What a call was answered: its status and its whole body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The answer's status.
    pub status: u16,
    /// The answer's body, whole.
    pub body: Vec<u8>,
}

/// Why a call came to no answer. None of them names a header the call carried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// The URL is no URL, or names no host, or names a user or a password.
    Address(String),
    /// The URL's scheme is one this egress does not call: `https`, where it was not secured, and
    /// every other but `http`.
    Scheme(String),
    /// A secured egress was asked to call `http` to an address its policy does not name: a public
    /// address, whatever range holds it, is called over `https` alone.
    Unencrypted(IpAddr),
    /// The handshake over `https` failed: the server's certificate is not one the trust holds for
    /// the URL's host, or no TLS both ends speak was found.
    Untrusted,
    /// The host resolved to no address.
    Unresolved,
    /// Every address the host resolved to is one the policy refuses: the first of them.
    Forbidden(IpAddr),
    /// No connection was made to the address checked.
    Unreached,
    /// The call was not answered whole within its time, or not connected within the cap.
    TimedOut,
    /// The answer's body is larger than the cap.
    TooLarge,
    /// The connection broke, or what came back was no HTTP answer.
    Broken,
    /// A header the caller gave is not one HTTP carries: its name.
    Header(String),
}

/// The guarded outbound call: a policy, caps, a resolver, and the slots of the calls at once.
pub struct Egress<R = System> {
    /// What the host allows of the addresses that are not public.
    policy: Policy,
    /// The caps.
    caps: Caps,
    /// What resolves a host.
    resolver: R,
    /// A permit for each call made at once.
    slots: Arc<Semaphore>,
    /// What makes the handshake over `https`, where the egress was secured.
    tls: Option<TlsConnector>,
    /// What opens each call's connection.
    connector: Arc<dyn Connect>,
}

impl Egress<System> {
    /// Returns the outbound call under `policy` and `caps`, resolving by the system's resolver.
    #[must_use]
    pub fn new(policy: Policy, caps: Caps) -> Self {
        Self::resolving(policy, caps, System)
    }
}

impl<R: Resolve> Egress<R> {
    /// Returns the outbound call under `policy` and `caps`, resolving by `resolver`.
    #[must_use]
    pub fn resolving(policy: Policy, caps: Caps, resolver: R) -> Self {
        Self {
            policy,
            caps,
            resolver,
            slots: Arc::new(Semaphore::new(caps.at_once)),
            tls: None,
            connector: Arc::new(Direct),
        }
    }

    /// Returns the same egress, opening each call's connection by `connector`: a test's, which
    /// proves what was asked to be connected, or that nothing was. A host gives none.
    #[must_use]
    pub fn connecting(self, connector: Arc<dyn Connect>) -> Self {
        Self { connector, ..self }
    }

    /// Returns the same egress, secured: it calls `https` too, trusting a server by `trust`, and
    /// `http` only to an address in a range its policy names.
    ///
    /// # Errors
    ///
    /// [`Untrustworthy`] where the trust cannot be made: a bundle that holds no certificate, or
    /// one that does not read; or the platform's roots, unread.
    pub fn secured(self, trust: &Trust) -> Result<Self, Untrustworthy> {
        Ok(Self {
            tls: Some(tls::connector(trust)?),
            ..self
        })
    }

    /// Returns the resolver it resolves hosts by.
    #[must_use]
    pub const fn resolver(&self) -> &R {
        &self.resolver
    }

    /// Returns why a call to `url` is refused before any resolution, where it is: a URL the crate
    /// does not call, a host written as an address the policy does not allow, or, for a secured
    /// egress, `http` to a host written as an address its policy does not name; none where only a
    /// call can tell, as for a name, which may resolve to another address at each call.
    #[must_use]
    pub fn refuses(&self, url: &str) -> Option<Unanswered> {
        let target = match self.target(url) {
            Ok(target) => target,
            Err(why) => return Some(why),
        };
        match written::written(&target.host) {
            Some(address) if !self.policy.allows(address) => Some(Unanswered::Forbidden(address)),
            Some(address) if self.unencrypted(&target, address) => {
                Some(Unanswered::Unencrypted(address))
            }
            Some(_) | None => None,
        }
    }

    /// Posts `body` to `url` with `headers`, within `within`, and returns its answer, of any
    /// status.
    ///
    /// # Errors
    ///
    /// An [`Unanswered`] where the URL is not one the crate calls, the host resolves to no address
    /// the policy allows, no connection is made, the call is not answered whole within `within`,
    /// the body of the answer is past the cap, or the answer is no HTTP.
    pub async fn post(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: String,
        within: Duration,
    ) -> Result<Answer, Unanswered> {
        let called = self.called(url, (Method::POST, headers, body));
        (tokio::time::timeout(within, called).await).unwrap_or(Err(Unanswered::TimedOut))
    }

    /// Gets `url` with `headers`, within `within`, and returns its answer, of any status.
    ///
    /// # Errors
    ///
    /// As [`Egress::post`].
    pub async fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        within: Duration,
    ) -> Result<Answer, Unanswered> {
        let called = self.called(url, (Method::GET, headers, String::new()));
        (tokio::time::timeout(within, called).await).unwrap_or(Err(Unanswered::TimedOut))
    }

    /// Returns what `url` is read as, where this egress calls its scheme.
    fn target(&self, url: &str) -> Result<call::Target, Unanswered> {
        let target = call::Target::read(url)?;
        if target.scheme == Scheme::Https && self.tls.is_none() {
            return Err(Unanswered::Scheme("https".to_owned()));
        }
        Ok(target)
    }

    /// Whether a call to `target` at `address` is one this egress, secured, never makes in plain:
    /// `http` to an address its policy does not name.
    fn unencrypted(&self, target: &call::Target, address: IpAddr) -> bool {
        target.scheme == Scheme::Http && self.tls.is_some() && !self.policy.names(address)
    }

    /// Makes the call `request` says to `url`, with no cap on the whole time.
    async fn called(
        &self,
        url: &str,
        request: (Method, &[(&str, &str)], String),
    ) -> Result<Answer, Unanswered> {
        let target = self.target(url)?;
        let _slot = (self.slots.acquire().await).map_err(|_| Unanswered::Unreached)?;
        let address = self.checked(&target).await?;
        if self.unencrypted(&target, address.ip()) {
            return Err(Unanswered::Unencrypted(address.ip()));
        }
        let late = |_| Unanswered::TimedOut;
        let by = Instant::now() + self.caps.connect;
        let stream = (timeout_at(by, self.connector.connect(address)).await)
            .map_err(late)?
            .map_err(|_| Unanswered::Unreached)?;
        kept_alive(&SockRef::from(&stream))?;
        let largest = self.caps.largest;
        match (&self.tls, target.scheme) {
            (Some(connector), Scheme::Https) => {
                let handshake = tls::handshake(connector, &target.host, stream);
                let stream = timeout_at(by, handshake).await.map_err(late)??;
                call::exchange(stream, &target, request, largest).await
            }
            (_, Scheme::Http) | (None, Scheme::Https) => {
                call::exchange(stream, &target, request, largest).await
            }
        }
    }

    /// Returns the address of `target` to call: its host resolved once, and the first address the
    /// policy allows.
    async fn checked(&self, target: &call::Target) -> Result<SocketAddr, Unanswered> {
        let found = match written::whole(&target.host) {
            Some(ip) => vec![SocketAddr::new(ip, target.port)],
            None => (self.resolver.resolve(&target.host, target.port).await)
                .map_err(|_| Unanswered::Unresolved)?,
        };
        let first = found.first().ok_or(Unanswered::Unresolved)?;
        (found
            .iter()
            .find(|address| self.policy.allows(address.ip())))
        .copied()
        .ok_or(Unanswered::Forbidden(first.ip()))
    }
}

/// Has `stream` probed while it is quiet, after [`QUIET`] and each [`QUIET`] more, so that a call
/// given long neither loses its connection to a network that drops a quiet one, nor waits on a
/// server that is gone.
///
/// # Errors
///
/// [`Unanswered::Unreached`] where the connection is already gone.
fn kept_alive(socket: &SockRef<'_>) -> Result<(), Unanswered> {
    let probes = TcpKeepalive::new().with_time(QUIET).with_interval(QUIET);
    (socket.set_tcp_keepalive(&probes)).map_err(|_| Unanswered::Unreached)
}

#[cfg(test)]
mod tests {
    use socket2::{Domain, SockRef, Socket, Type};

    use super::kept_alive;

    /// A connection of a call is probed while it is quiet.
    ///
    /// Scenario: a socket as the system makes it, connected to nothing.
    ///
    /// Expected behavior:
    /// - it is not probed as it is made, and is once kept alive.
    #[test]
    fn a_quiet_connection_is_probed() {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();

        let made = socket.keepalive().unwrap();
        kept_alive(&SockRef::from(&socket)).unwrap();

        assert_eq!((made, socket.keepalive().unwrap()), (false, true));
    }
}
