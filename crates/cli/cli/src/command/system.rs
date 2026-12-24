// SPDX-License-Identifier: Apache-2.0
//! The program's plane: the client of munus over HTTP, as a command states its policy: how many
//! attempts, how long it tries again while the server's address refuses it, and the note it tells
//! as it starts to.

use std::fmt;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use client::{Client, Retry};
use wire::{Act, Health, Read, Receipt, Seen, Signal, Signalled, Until, Waited};

use super::random::SystemRandom;
use super::world::{Call, Plane, Unanswered, World};

/// How long a command tries again while the server's address refuses it, or answers no attempt to
/// connect, from the first such failure: long enough for a server being started again to listen,
/// short enough that nobody watches silence. The client's default, the deadline alone, is for a caller that runs for long.
const REFUSED_WITHIN: Duration = Duration::from_secs(10);

/// What is told a note of, once a command: the note's sentence.
pub type Noting = dyn Fn(&str) + Send + Sync;

/// Returns the sentence of the note that no server answers at `server` and that the caller tries
/// again: for `within` more, or, where none is given, until one answers.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use munus_cli::trying_again;
///
/// let server = "http://127.0.0.1:7117";
/// let soon = trying_again(server, Some(Duration::from_secs(10)));
/// assert_eq!(soon, "No server answers at `http://127.0.0.1:7117`; trying again for 10 seconds.");
/// let open = trying_again(server, None);
/// assert_eq!(open, "No server answers at `http://127.0.0.1:7117`; trying again until one does.");
/// ```
#[must_use]
pub fn trying_again(server: &str, within: Option<Duration>) -> String {
    let long = within.map_or_else(
        || "until one does".to_owned(),
        |within| format!("for {} seconds", within.as_secs()),
    );
    format!("No server answers at `{server}`; trying again {long}.")
}

/// The client of munus, over HTTP, which makes each act's attempts as its defaults say, or as
/// many as [`SystemPlane::trying`] gives; which ends a call 10 s after its first refused
/// connection, telling [`SystemPlane::noting`]'s note where it gives one.
#[derive(Clone, Default)]
pub struct SystemPlane {
    /// The attempts each call makes, where they are not the client's default.
    attempts: Option<NonZeroU32>,
    /// What a note is told, where anything is.
    noting: Option<Arc<Noting>>,
}

impl fmt::Debug for SystemPlane {
    /// Writes the attempts, and whether a note is told.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noting = self.noting.is_some();
        (formatter
            .debug_struct("SystemPlane")
            .field("attempts", &self.attempts))
        .field("noting", &noting)
        .finish()
    }
}

impl SystemPlane {
    /// Returns the client of munus, making `attempts` attempts of each call.
    #[must_use]
    pub const fn trying(attempts: NonZeroU32) -> Self {
        Self {
            attempts: Some(attempts),
            noting: None,
        }
    }

    /// Returns the client that tells `noting` the note that it tries again, the first time a call
    /// meets a refused connection.
    #[must_use]
    pub fn noting(mut self, noting: Arc<Noting>) -> Self {
        self.noting = Some(noting);
        self
    }

    /// Returns the client that makes `call`: one that states its principal, or, where the call
    /// states none, one whose token, an issuer's, names it.
    fn client(&self, call: &Call<'_>) -> Result<Client, Unanswered> {
        let made = match call.principal {
            Some(principal) => Client::new(call.server.clone(), call.token, principal),
            None => Client::issued(call.server.clone(), call.token),
        };
        let client = made
            .map_err(|unsendable| Unanswered::Fault(unsendable.to_string()))?
            .refused_within(REFUSED_WITHIN);
        let client = match &self.noting {
            Some(noting) => {
                let (noting, server) = (Arc::clone(noting), call.server.to_string());
                client.telling(Arc::new(move |within: Duration| {
                    noting(&trying_again(&server, Some(within)));
                }))
            }
            None => client,
        };
        Ok(match self.attempts {
            Some(attempts) => client.attempts(attempts),
            None => client,
        })
    }
}

impl Plane for SystemPlane {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        (self.client(call)?)
            .act(call.space, act)
            .map_err(|failure| Unanswered::of(&failure))
    }

    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        (self.client(call)?)
            .again(retry)
            .map_err(|failure| Unanswered::of(&failure))
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        (self.client(call)?)
            .signal(call.space, signal)
            .map_err(|failure| Unanswered::of_call(&failure))
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        (self.client(call)?)
            .read(call.space, read)
            .map_err(|failure| Unanswered::of_call(&failure))
    }

    fn wait(
        &self,
        call: &Call<'_>,
        read: &Read,
        (seconds, until): (u16, Until),
    ) -> Result<Waited, Unanswered> {
        (self.client(call)?)
            .wait_until(call.space, read, seconds, until)
            .map_err(|failure| Unanswered::of_call(&failure))
    }

    /// Asks once, whatever the attempts the plane makes of other calls: readiness is the state
    /// of the moment, and a server that is not ready says so at once.
    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered> {
        (self.client(call)?)
            .attempts(NonZeroU32::MIN)
            .ready()
            .map_err(|failure| Unanswered::of_call(&failure))
    }

    /// Asks once too: a space's health is the state of the moment, and a server whose store does
    /// not answer says so at once, never after the call's whole deadline.
    fn health(&self, call: &Call<'_>) -> Result<Health, Unanswered> {
        (self.client(call)?)
            .attempts(NonZeroU32::MIN)
            .health(call.space)
            .map_err(|failure| Unanswered::of_call(&failure))
    }
}

impl World {
    /// Returns the process's own world: its environment, its working directory, the system's
    /// random bytes, the client of munus and its standard input.
    #[must_use]
    pub fn system() -> Self {
        Self::system_noting(None)
    }

    /// Returns [`World::system`]'s world, whose plane tells `noting` it tries again, where given.
    #[must_use]
    pub fn system_noting(noting: Option<Arc<Noting>>) -> Self {
        let plane = SystemPlane::default();
        let plane = match noting {
            Some(noting) => plane.noting(noting),
            None => plane,
        };
        Self::new(
            |name| std::env::var_os(name),
            std::env::current_dir().ok(),
            SystemRandom,
            plane,
        )
        .reading(std::io::stdin())
    }
}
