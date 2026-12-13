// SPDX-License-Identifier: Apache-2.0
//! What resolves a host to its addresses: the system's resolver, or one a test scripts.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;

/// What [`Resolve::resolve`] answers: the addresses a host resolved to, at a port.
pub type Resolving<'a> =
    Pin<Box<dyn Future<Output = std::io::Result<Vec<SocketAddr>>> + Send + 'a>>;

/// What resolves a host to its addresses, once for each call.
pub trait Resolve: Send + Sync {
    /// Returns the addresses `host` resolves to, at `port`.
    fn resolve<'a>(&'a self, host: &'a str, port: u16) -> Resolving<'a>;
}

/// The system's resolver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct System;

impl Resolve for System {
    fn resolve<'a>(&'a self, host: &'a str, port: u16) -> Resolving<'a> {
        Box::pin(async move { Ok(tokio::net::lookup_host((host, port)).await?.collect()) })
    }
}
