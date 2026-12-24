// SPDX-License-Identifier: Apache-2.0
//! The operator's two reads of a server, each a `GET` that sends nothing: whether it is ready,
//! `/readyz`, which the server answers with no shape; and a space's health as its owner reads it,
//! `/v1/spaces/<space>/health`, the published shape `health.v1`.

use std::time::Duration;

use hyper::Method;
use wire::{Health, Text};

use super::{Client, Reader};
use crate::attempt;
use crate::failure::Failure;
use crate::server::route;
use crate::verdict::{Ended, Landed};

/// The path of the server's readiness: open, with no token asked.
const READY: &str = "/readyz";

impl Client {
    /// Returns nothing where the server answers that it is ready, its store and anchor answering
    /// it: `GET /readyz`, which asks no token.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`crate::Class`]: refused `unavailable`, 503, where the server's
    /// store or anchor does not answer it; a transport's where no server answers.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("owner")?)?;
    /// client.ready()?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn ready(&self) -> Result<(), Failure> {
        let path = |_| READY.to_owned();
        let read = (Landed::No, attempt::readied as Reader<()>);
        (self.call((Method::GET, path), "", Duration::ZERO, read)).map_err(Ended::of_call)
    }

    /// Returns the health of the space `space`, as its owner reads it: `GET
    /// /v1/spaces/<space>/health`, answered as `health.v1`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`crate::Class`], which carries no retry: a read writes nothing.
    /// Any principal but the space's owner is refused `not_holder`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("owner")?)?;
    /// let health = client.health(&Text::new("dev")?)?;
    /// assert!(health.doors.more.get() < 1 << 63);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn health(&self, space: &Text) -> Result<Health, Failure> {
        let path = |_| route(space, "health");
        let read = (Landed::No, attempt::answered::<Health> as Reader<Health>);
        (self.call((Method::GET, path), "", Duration::ZERO, read)).map_err(Ended::of_call)
    }
}
