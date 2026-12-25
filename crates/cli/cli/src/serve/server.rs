// SPDX-License-Identifier: Apache-2.0
//! What serves a start: the program's own composition of the store, the machine and the API,
//! which the command tree imports none of, so that the program hands it to [`crate::main`] as a
//! value, as it hands the clock.
//!
//! A start is served in two steps, so that `server.ready` is written only once the server
//! listens: [`Server::start`] opens what the start keeps and listens on its address, or says why
//! it does not; [`Serving::serve`] then serves until a signal stops it. The one writer writes
//! `server.ready` between the two, with the port the listener holds, and `server.stopped` after
//! the second, once every held call is let go.

use std::sync::Arc;

use super::{Event, Serve, Why};
use crate::Error;
use crate::command::Composition;

/// Where a server writes its events: its log, which the program writes to standard output as
/// the one writer's `Log` does, from whichever thread tells it, and never keeps that thread
/// waiting on the stream.
pub trait Logs: Send + Sync {
    /// Writes `event`, whole, or holds it to be written so; a failure may be dropped where the
    /// log has no room, and is then counted.
    ///
    /// # Errors
    ///
    /// [`Error::Write`] when the stream could not be written; [`Error::Unread`] when nobody read
    /// it while `server.stopped` waited; [`Error::Json`] when the event did not become its line,
    /// a fault of the program.
    fn event(&self, event: &Event) -> Result<(), Error>;

    /// Returns how many lines it has dropped since it was made, for want of room: none for a log
    /// that drops none.
    fn dropped(&self) -> u64 {
        0
    }
}

/// What serves a start that the leaf `serve` checked: the program's composition, which
/// [`crate::main`] is given and hands every start the line asks for.
pub trait Server: Composition + Sync {
    /// Starts `start`: opens the store and the anchor where it keeps them, makes the space it
    /// serves where it is new, and listens on its address, and on A2A's port where it serves
    /// A2A; from then on, each failure of the
    /// server's own loops and calls is told to `log`.
    ///
    /// # Errors
    ///
    /// [`Error::Unstarted`] with why the server does not listen, which its note says the change
    /// for; any other [`Error`] for a fault of the program.
    fn start(&self, start: &Serve, log: Arc<dyn Logs>) -> Result<Box<dyn Serving>, Error>;
}

/// A server that listens on its start's address, and serves once asked to.
pub trait Serving {
    /// Returns the port its listener holds: the start's, or the one the system chose for `0`.
    fn port(&self) -> u16;

    /// Returns the port A2A is served on, none where the start serves none.
    fn a2a_port(&self) -> Option<u16>;

    /// Serves until `SIGINT` or `SIGTERM`, or until it finds its store put back under it; then
    /// accepts no more calls, lets every call it holds go, a wait among them, and stops; and
    /// returns which signal stopped it, or that its store was found put back.
    ///
    /// # Errors
    ///
    /// An [`Error`] for a fault of the program that ended its serving.
    fn serve(self: Box<Self>) -> Result<Why, Error>;
}
