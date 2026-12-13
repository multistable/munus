// SPDX-License-Identifier: Apache-2.0
//! The outbound call to an address that a user registered, guarded against a forged address.
//!
//! Such an address is a door's URL. A call is a `POST` of a body to a URL in `http`, which [`Egress::post`] makes in this order:
//!
//! 1. the URL is read: `http` alone, with a host and no user or password ([`Unanswered::Address`],
//!    [`Unanswered::Scheme`]);
//! 2. its host is resolved, by the [`Resolve`] given, once; an address written in the URL is
//!    resolved to itself;
//! 3. each address it resolved to is checked against the [`Policy`] the host gives, and the first
//!    the policy allows is the one called ([`Unanswered::Forbidden`] where none is);
//! 4. the connection is made to that address, and to no other: the host is never resolved again,
//!    so an answer of the resolver's that changes between the check and the connection (DNS
//!    rebinding) changes nothing;
//! 5. the request is sent with the URL's host in `Host`, and the answer read whole: its status and
//!    its body. An answer of any status is the call's answer, a redirect among them, whose
//!    `Location` is never followed.
//!
//! What the crate caps ([`Caps`]): the time to connect, the size of the answer's body, and the
//! calls made at once by one `Egress`; and the whole call, resolution and the wait for a slot
//! among it, by the time each call is given. It carries no policy of its own: the host says
//! which of the addresses that are not public it may call. What it refuses whatever the policy
//! says are the addresses of a cloud's metadata services, where an instance's credentials are
//! served.

mod call;
mod policy;
mod resolve;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::sync::Semaphore;

pub use policy::{Policy, Unread};
pub use resolve::{Resolve, Resolving, System};

/// The caps an [`Egress`] holds every call to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// The longest a connection is waited for.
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
    /// The URL's scheme is one this crate does not call: `https` and every other but `http`.
    Scheme(String),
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
        }
    }

    /// Returns the resolver it resolves hosts by.
    #[must_use]
    pub const fn resolver(&self) -> &R {
        &self.resolver
    }

    /// Returns why a call to `url` is refused before any resolution, where it is: a URL the crate
    /// does not call, or a host written as an address the policy does not allow; none where only
    /// a call can tell, as for a name, which may resolve to another address at each call.
    #[must_use]
    pub fn refuses(&self, url: &str) -> Option<Unanswered> {
        let target = match call::Target::read(url) {
            Ok(target) => target,
            Err(why) => return Some(why),
        };
        match target.host.parse::<IpAddr>() {
            Ok(address) if !self.policy.allows(address) => Some(Unanswered::Forbidden(address)),
            Ok(_) | Err(_) => None,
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
        tokio::time::timeout(within, self.posted(url, headers, body))
            .await
            .unwrap_or(Err(Unanswered::TimedOut))
    }

    /// Posts, with no cap on the whole time.
    async fn posted(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: String,
    ) -> Result<Answer, Unanswered> {
        let target = call::Target::read(url)?;
        let _slot = (self.slots.acquire().await).map_err(|_| Unanswered::Unreached)?;
        let address = self.checked(&target).await?;
        let stream = tokio::time::timeout(self.caps.connect, TcpStream::connect(address))
            .await
            .map_err(|_| Unanswered::TimedOut)?
            .map_err(|_| Unanswered::Unreached)?;
        call::exchange(stream, &target, headers, body, self.caps.largest).await
    }

    /// Returns the address of `target` to call: its host resolved once, and the first address the
    /// policy allows.
    async fn checked(&self, target: &call::Target) -> Result<SocketAddr, Unanswered> {
        let found = match target.host.parse::<IpAddr>() {
            Ok(ip) => vec![SocketAddr::new(ip, target.port)],
            Err(_) => (self.resolver.resolve(&target.host, target.port).await)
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
