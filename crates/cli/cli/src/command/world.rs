// SPDX-License-Identifier: Apache-2.0
//! The world a leaf runs in: the environment's variables, the working directory, the source of
//! random bytes, the plane, which takes an act at a server, and the credential a profile's command
//! printed in this process. One value holds them, kept in the
//! [`Tree`](crate::Tree), so that a test gives a leaf a world of its own: a state directory of
//! its own, and a plane that answers as it says, never the machine's own server.

use std::ffi::OsString;
use std::fmt;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use client::{Class, Client, Failure, Retry, Server, Transport};
use wire::{Act, Read, Receipt, Refusal, Seen, Signal, Signalled, Text, Until, Waited};

use super::migrating::Migrating;
use super::random::{Random, SystemRandom};
use crate::profile::credential::Fetched;

/// Where an act is taken: the server, by its URL, the token it lets a call in by, the principal
/// that calls, where the call states one, and the space.
pub struct Call<'a> {
    /// The server's URL.
    pub server: &'a Server,
    /// The token: a development server's, read from its data directory for this call alone, or a
    /// served munus's credential, kept in memory for this process alone; never printed.
    pub token: &'a str,
    /// The principal that makes the act, where the call states one: a development server's
    /// session's; none where the token is an issuer's, which names it.
    pub principal: Option<&'a Text>,
    /// The space the act is made in.
    pub space: &'a Text,
}

/// The status of the plane's refusal of an act, which no attempt before it changes (409).
const REFUSED: u16 = 409;

/// Why the plane gave an act no receipt, sorted by the client's table of verdicts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// The plane refused the act, as its refusal says, relayed as it came. `kept` where an
    /// earlier attempt may still have landed, by the client's table, so that the act's retry is
    /// kept: a later answer about its id is what settles it.
    Refused {
        /// The refusal, as the plane gave it.
        refusal: Box<Refusal>,
        /// Whether the act's retry is kept.
        kept: bool,
    },
    /// The server did not take the call's token. `kept` where an earlier attempt of an act may
    /// still have landed, by the client's table, so that the act's retry is kept.
    Unauthenticated {
        /// Whether the act's retry is kept.
        kept: bool,
    },
    /// No connection was made to the server: no server answers at its address. An earlier attempt
    /// may have landed, so the act's retry is kept.
    Unreached,
    /// No answer said whether the act was recorded: it may or may not have landed, and its retry
    /// is kept.
    Unsure,
    /// The call was never sent, or its answer is one no reader of the wire reads: a fault, in its
    /// own words, which leaves nothing to send again.
    Fault(String),
}

impl Unanswered {
    /// Returns what the client's `failure` of an act says, by the client's table: a refusal where
    /// the server refused it, its retry kept where an earlier attempt may have landed, unless the
    /// refusal is the plane's own (409), which the act's id decides; unauthenticated where the
    /// server did not take the token, its retry kept so too; unreached, or unsure, where
    /// the failure hands the act's retry back; and a fault where the client sent nothing it could
    /// send again.
    #[must_use]
    pub fn of(failure: &Failure) -> Self {
        let kept = failure.retry().is_some();
        let refused = |refusal: &Refusal| Self::Refused {
            refusal: Box::new(refusal.clone()),
            kept,
        };
        match (failure.class(), kept) {
            (Class::Refused(problem), false) => refused(problem.refusal()),
            (Class::Refused(problem), true) if problem.status() == REFUSED => {
                refused(problem.refusal())
            }
            (Class::Unauthenticated, kept) => Self::Unauthenticated { kept },
            (Class::Transport(Transport::Unreached | Transport::Refused), true) => Self::Unreached,
            (
                Class::Refused(_)
                | Class::Transport(_)
                | Class::NotTheShape { .. }
                | Class::Withheld(_),
                true,
            ) => Self::Unsure,
            (
                class @ (Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_)),
                false,
            ) => Self::Fault(format!("{class:?}")),
        }
    }
}

impl Unanswered {
    /// Returns what the client's `failure` of a call that is no act, a signal, a read or a wait,
    /// says: the server's refusal; unauthenticated where it did not take the token; unreached where
    /// no connection was made; unsure where no whole
    /// answer came, which the same call, made again, answers as it would have; and a fault for an
    /// answer of no shape, or a call the client withheld.
    #[must_use]
    pub fn of_call(failure: &Failure) -> Self {
        let refused = |refusal: &Refusal| Self::Refused {
            refusal: Box::new(refusal.clone()),
            kept: false,
        };
        match failure.class() {
            Class::Refused(problem) => refused(problem.refusal()),
            Class::Unauthenticated => Self::Unauthenticated { kept: false },
            Class::Transport(Transport::Unreached | Transport::Refused) => Self::Unreached,
            Class::Transport(Transport::Unsent | Transport::Dropped | Transport::Late) => {
                Self::Unsure
            }
            class @ (Class::NotTheShape { .. } | Class::Withheld(_)) => {
                Self::Fault(format!("{class:?}"))
            }
        }
    }
}

/// What takes an act at a server: the client of munus in the program, and a test's own plane
/// where it answers otherwise.
pub trait Plane: Send + Sync {
    /// Takes `act` where `call` says, as an act never sent before, and returns its receipt.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], with why the act has no receipt.
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered>;

    /// Sends again, byte for byte, the act that `retry` holds, where `call` says, and returns
    /// its receipt: the one recorded, where it landed before.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], with why the act has no receipt.
    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered>;

    /// Sends `signal`, a pull or a cursor, where `call` says, and returns what munus kept of it.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], [`Unanswered::of_call`]'s.
    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered>;

    /// Reads `read` where `call` says, and returns what is seen.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], [`Unanswered::of_call`]'s.
    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered>;

    /// Waits on `read` where `call` says, for at most `seconds`, and returns what came of it.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], [`Unanswered::of_call`]'s.
    fn wait(&self, call: &Call<'_>, read: &Read, until: (u16, Until))
    -> Result<Waited, Unanswered>;
}

/// How long a command tries again while the server's address refuses the connection, from the
/// first refusal: long enough for a server that is being started again to listen, short enough
/// that nobody watches silence before `not_running`. A command states it; the client's default,
/// which only the call's deadline bounds, is for a caller that runs for long.
pub const REFUSED_WITHIN: Duration = Duration::from_secs(10);

/// What is told a note of, once a command: the note's sentence.
pub type Noting = dyn Fn(&str) + Send + Sync;

/// The client of munus, over HTTP, which makes each act's attempts as its defaults say, or as
/// many as [`SystemPlane::trying`] gives; which ends a call [`REFUSED_WITHIN`] after the server's
/// address first refused it; and which tells a note where [`SystemPlane::noting`] gives one, as
/// it starts to try again after a refused connection.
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
        formatter
            .debug_struct("SystemPlane")
            .field("attempts", &self.attempts)
            .field("noting", &self.noting.is_some())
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
                    noting(&format!(
                        "No server answers at `{server}`; trying again for {} seconds.",
                        within.as_secs()
                    ));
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
}

/// The variables of the environment, read by their name.
type Variables = dyn Fn(&str) -> Option<OsString> + Send + Sync;

/// What the world holds.
struct Held {
    /// The environment's variables.
    variables: Box<Variables>,
    /// The working directory, where the process has one.
    directory: Option<PathBuf>,
    /// The source of random bytes.
    random: Box<dyn Random>,
    /// The plane acts are taken at.
    plane: Box<dyn Plane>,
    /// The time now, in seconds since the Unix epoch, as the ledger of a server on the system's
    /// clock counts it.
    seconds: Box<Seconds>,
    /// The program's composition, where the program gave it one: what migrates a store.
    server: OnceLock<&'static dyn Migrating>,
    /// The credential the profile's command printed in this process, kept in its memory alone.
    fetched: Fetched,
}

/// The time now, in seconds since the Unix epoch.
type Seconds = dyn Fn() -> u64 + Send + Sync;

/// The world a leaf runs in: the environment's variables, the working directory, the source of
/// random bytes and the plane.
///
/// # Examples
///
/// ```
/// use munus_cli::{SystemPlane, SystemRandom, World};
///
/// let world = World::new(|_| None, None, SystemRandom, SystemPlane::default());
/// assert!(world.variable("MUNUS_KEY").is_none());
/// ```
#[derive(Clone)]
pub struct World(Arc<Held>);

impl fmt::Debug for World {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("World")
            .field("directory", &self.0.directory)
            .finish_non_exhaustive()
    }
}

impl World {
    /// Returns the world of `variables`, the working directory `directory`, the source `random`
    /// and the plane `plane`.
    pub fn new(
        variables: impl Fn(&str) -> Option<OsString> + Send + Sync + 'static,
        directory: Option<PathBuf>,
        random: impl Random + 'static,
        plane: impl Plane + 'static,
    ) -> Self {
        Self::timed(variables, directory, random, plane, system_seconds)
    }

    /// Returns the world [`World::new`] returns, its time now told by `seconds`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_cli::{SystemPlane, SystemRandom, World};
    ///
    /// let world = World::timed(|_| None, None, SystemRandom, SystemPlane::default(), || 7200);
    /// assert_eq!(world.seconds(), 7200);
    /// ```
    pub fn timed(
        variables: impl Fn(&str) -> Option<OsString> + Send + Sync + 'static,
        directory: Option<PathBuf>,
        random: impl Random + 'static,
        plane: impl Plane + 'static,
        seconds: impl Fn() -> u64 + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Held {
            variables: Box::new(variables),
            directory,
            random: Box::new(random),
            plane: Box::new(plane),
            seconds: Box::new(seconds),
            server: OnceLock::new(),
            fetched: Fetched::default(),
        }))
    }

    /// Returns the same world, holding `server`, the program's composition, which migrates a
    /// store: the first one given stands.
    #[must_use]
    pub fn serving(self, server: &'static dyn Migrating) -> Self {
        let _first = self.0.server.set(server);
        self
    }

    /// Returns the program's composition, where the program gave the world one: none in a world a
    /// test or the tree made.
    #[must_use]
    pub fn server(&self) -> Option<&'static dyn Migrating> {
        self.0.server.get().copied()
    }

    /// Returns the process's own world: its environment, its working directory, the system's
    /// random bytes and the client of munus.
    #[must_use]
    pub fn system() -> Self {
        Self::system_noting(None)
    }

    /// Returns the world [`World::system`] returns, whose plane tells `noting`, where given, the
    /// note that a call tries again after a refused connection.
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
    }

    /// Returns a world with no variable, no working directory and no server: what a tree is made
    /// in until the program gives it its own, so that no leaf reads the machine's state by
    /// default.
    #[must_use]
    pub fn none() -> Self {
        Self::new(|_| None, None, SystemRandom, NoServer)
    }

    /// Returns the value of the variable `name`, where it is set.
    #[must_use]
    pub fn variable(&self, name: &str) -> Option<OsString> {
        (self.0.variables)(name)
    }

    /// Returns the working directory, where the process has one.
    #[must_use]
    pub fn directory(&self) -> Option<&Path> {
        self.0.directory.as_deref()
    }

    /// Returns `path` as the working directory reads it: itself where it is absolute.
    #[must_use]
    pub fn resolved(&self, path: &Path) -> PathBuf {
        match self.directory() {
            Some(directory) if path.is_relative() => directory.join(path),
            Some(_) | None => path.to_owned(),
        }
    }

    /// Returns the source of random bytes.
    #[must_use]
    pub fn random(&self) -> &dyn Random {
        self.0.random.as_ref()
    }

    /// Returns the plane acts are taken at.
    #[must_use]
    pub fn plane(&self) -> &dyn Plane {
        self.0.plane.as_ref()
    }

    /// Returns the time now, in seconds since the Unix epoch.
    #[must_use]
    pub fn seconds(&self) -> u64 {
        (self.0.seconds)()
    }

    /// Returns what this world keeps of the credential its profile's command printed: one
    /// process's, never written anywhere.
    pub(crate) fn fetched(&self) -> &Fetched {
        &self.0.fetched
    }
}

/// Returns the system's time now, in seconds since the Unix epoch; 0 before it.
#[expect(
    clippy::disallowed_methods,
    reason = "the world is where the program chooses its clock, and the system's is the process's own"
)]
fn system_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A plane that no server answers at.
#[derive(Clone, Copy, Debug)]
struct NoServer;

impl Plane for NoServer {
    fn act(&self, _: &Call<'_>, _: &Act) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn again(&self, _: &Call<'_>, _: &Retry) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn signal(&self, _: &Call<'_>, _: &Signal) -> Result<Signalled, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn read(&self, _: &Call<'_>, _: &Read) -> Result<Seen, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn wait(&self, _: &Call<'_>, _: &Read, _: (u16, Until)) -> Result<Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }
}
