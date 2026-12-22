// SPDX-License-Identifier: Apache-2.0
//! What opens a call's connection to the address checked: the system's, or one a test gives.
//!
//! It is a seam of its own so that a test can prove that no connection was asked, or that the one
//! asked was to the very address the policy judged; a host gives none, and the egress connects
//! directly. The handshake of `https` runs over the connection it opens, so no call opens one by
//! another way.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;

use tokio::net::TcpStream;

/// What [`Connect::connect`] answers: the connection opened, or why none was.
pub type Connecting<'a> = Pin<Box<dyn Future<Output = std::io::Result<TcpStream>> + Send + 'a>>;

/// What opens the connection of a call to the address the policy judged, and to no other.
pub trait Connect: Send + Sync {
    /// Returns the connection opened to `address`.
    fn connect(&self, address: SocketAddr) -> Connecting<'_>;
}

/// The connection the system opens, to the address asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direct;

impl Connect for Direct {
    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        Box::pin(TcpStream::connect(address))
    }
}
