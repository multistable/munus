// SPDX-License-Identifier: Apache-2.0
//! The world a leaf runs in: the environment's variables, the working directory, the source of
//! random bytes, the plane, which takes an act at a server, the credential a profile's command
//! printed in this process, and standard input, where the program gives it. One value holds them, kept in the
//! [`Tree`](crate::Tree), so that a test gives a leaf a world of its own: a state directory of
//! its own, and a plane that answers as it says, never the machine's own server.

use std::ffi::OsString;
use std::fmt;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use client::{Class, Failure, Retry, Server};
use wire::{Act, Health, Read, Receipt, Refusal, Seen, Signal, Signalled, Text, Until, Waited};

use super::random::{Random, SystemRandom};
use super::restoring::Composition;
use crate::profile::credential::Fetched;

mod none;
mod reached;

use none::NoServer;
use reached::{unreached, untrusted};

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
    /// No attempt of the call reached the server: no server answers at its address. Nothing of
    /// the act landed by this call, so its retry is given up, but where another run has picked it up.
    Unreached,
    /// No answer said whether the act was recorded: it may or may not have landed, and its retry
    /// is kept.
    Unsure,
    /// The client did not call the server, as it cannot trust it with the token, for `cause`:
    /// `in_clear`, a server written `http` whose host has no private address; `certificate`, a
    /// certificate not trusted for its host, or a platform's trust that could not be made; or
    /// `handshake`, no TLS it speaks. Nothing was sent, so no retry of an act is kept: where an
    /// earlier attempt may have landed, the act is [`Unanswered::Unsure`] instead.
    Untrusted {
        /// Why, as the wire's `server_untrusted` names it.
        cause: &'static str,
    },
    /// The call was never sent, or its answer is one no reader of the wire reads: a fault, in its
    /// own words, which leaves nothing to send again.
    Fault(String),
}

impl Unanswered {
    /// Returns what the client's `failure` of an act says, by the client's table: a refusal where
    /// the server refused it, its retry kept where an earlier attempt may have landed, unless the
    /// refusal is the plane's own (409), which the act's id decides; unauthenticated where the
    /// server did not take the token, its retry kept so too; untrusted where the client did not
    /// call a server it cannot trust with the token, and no attempt before may have landed;
    /// unreached where no attempt reached the server, and unsure where one may have, whatever the
    /// last met, each handing the act's retry back; and a fault where the client sent nothing it
    /// could send again.
    #[must_use]
    pub fn of(failure: &Failure) -> Self {
        Self::of_act(failure.class(), failure.retry(), Landed::of(failure))
    }

    /// Returns what an act's failure of `class` says, which hands back `retry`, where it keeps
    /// the act's, and where `landed` says whether an attempt of it may have landed:
    /// [`Unanswered::of`]'s.
    fn of_act(class: &Class, retry: Option<&Retry>, landed: Landed) -> Self {
        let kept = retry.is_some();
        let refused = |refusal: &Refusal| Self::Refused {
            refusal: Box::new(refusal.clone()),
            kept,
        };
        if let (Some(cause), false) = (untrusted(class), kept) {
            return Self::Untrusted { cause };
        }
        let undecided = || {
            if kept {
                Self::Unsure
            } else {
                Self::Fault(format!("{class:?}"))
            }
        };
        match class {
            Class::Refused(problem) if !kept || problem.status() == REFUSED => {
                refused(problem.refusal())
            }
            Class::Refused(_) => Self::Unsure,
            Class::Unauthenticated => Self::Unauthenticated { kept },
            Class::Transport(transport) if kept && unreached(*transport, landed) => Self::Unreached,
            Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_) => undecided(),
            // A class a later client adds: may have landed where a retry is kept, and a fault
            // where none is.
            #[expect(
                clippy::match_same_arms,
                reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
            )]
            _ => undecided(),
        }
    }
}

impl Unanswered {
    /// Returns what the client's `failure` of a call that is no act, a signal, a read or a wait,
    /// says: the server's refusal; unauthenticated where it did not take the token; untrusted
    /// where the client did not call a server it cannot trust with the token; unreached where
    /// no attempt reached the server; unsure where no whole answer came, or an attempt before
    /// the last may have reached it, which the same call, made again, answers as it would have; and
    /// a fault for an answer of no shape, or a call the client withheld.
    #[must_use]
    pub fn of_call(failure: &Failure) -> Self {
        Self::of_called(failure.class(), Landed::of(failure))
    }

    /// Returns what the failure of `class` of a call that is no act says, where `landed` says
    /// whether an attempt of it may have reached the server: [`Unanswered::of_call`]'s.
    fn of_called(class: &Class, landed: Landed) -> Self {
        let refused = |refusal: &Refusal| Self::Refused {
            refusal: Box::new(refusal.clone()),
            kept: false,
        };
        if let Some(cause) = untrusted(class) {
            return Self::Untrusted { cause };
        }
        match class {
            Class::Refused(problem) => refused(problem.refusal()),
            Class::Unauthenticated => Self::Unauthenticated { kept: false },
            Class::Transport(transport) if unreached(*transport, landed) => Self::Unreached,
            Class::Transport(_) => Self::Unsure,
            Class::NotTheShape { .. } | Class::Withheld(_) => Self::Fault(format!("{class:?}")),
            // A class a later client adds: an attempt may have reached the server.
            #[expect(
                clippy::match_same_arms,
                reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
            )]
            _ => Self::Unsure,
        }
    }
}

/// Whether an attempt of a call that failed may have landed, over every attempt made of it, as
/// the client says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landed {
    /// No attempt may have: none reached the server, or each was answered with its decision.
    No,
    /// An attempt may have landed.
    Maybe,
}

impl Landed {
    /// Returns what `failure` says of its call's attempts.
    const fn of(failure: &Failure) -> Self {
        if failure.may_have_landed() {
            Self::Maybe
        } else {
            Self::No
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
    /// [`Unanswered`], with why the act has no receipt: [`Unanswered::Unsure`] where no attempt
    /// reached a server, never [`Unanswered::Unreached`], since an earlier attempt may have landed.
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

    /// Asks the server `call` names whether it is ready, once: nothing where it is.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], [`Unanswered::of_call`]'s: refused `unavailable` where its store or
    /// anchor does not answer it.
    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered>;

    /// Reads the health of the space `call` names, as its owner reads it.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], [`Unanswered::of_call`]'s.
    fn health(&self, call: &Call<'_>) -> Result<Health, Unanswered>;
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
    /// The program's composition, where the program gave it one: what migrates a store and
    /// copies one.
    server: OnceLock<&'static dyn Composition>,
    /// The credential the profile's command printed in this process, kept in its memory alone.
    fetched: Fetched,
    /// Standard input, where the program gave the world one, until a leaf reads it.
    input: Mutex<Option<Box<dyn std::io::Read + Send>>>,
    /// The program's release, as its host states it: the first one given stands.
    release: OnceLock<&'static str>,
    /// The drafts a leaf made and has not yet linked or removed, which the leaf's time limit
    /// removes before the program prints that it ended the leaf, and exits.
    drafts: Mutex<Vec<PathBuf>>,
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
            input: Mutex::new(None),
            release: OnceLock::new(),
            drafts: Mutex::new(Vec::new()),
        }))
    }

    /// Returns the same world, whose standard input is `input`: the program's is the process's,
    /// and a world a test or the tree made has none unless it gives one.
    #[must_use]
    pub fn reading(self, input: impl std::io::Read + Send + 'static) -> Self {
        *self.0.input.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(input));
        self
    }

    /// Holds that `path` is a draft a leaf is writing, which the leaf's time limit removes where
    /// the leaf has not removed it or let it go by then ([`World::drafted`]).
    pub(crate) fn drafting(&self, path: &Path) {
        self.drafts().push(path.to_owned());
    }

    /// Holds that the draft at `path` is no longer the leaf's to remove: linked, or removed.
    pub(crate) fn drafted(&self, path: &Path) {
        self.drafts().retain(|held| held != path);
    }

    /// Removes each draft a leaf made and has not let go: what a leaf ended at its time limit
    /// leaves, since the program then exits without the leaf.
    pub(crate) fn unfinished(&self) {
        for path in self.drafts().drain(..) {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Returns the drafts a leaf made, under their lock.
    fn drafts(&self) -> std::sync::MutexGuard<'_, Vec<PathBuf>> {
        self.0.drafts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns standard input as text, read whole: none where the world has none, a leaf read it
    /// before, it holds more than `most` bytes, or what it holds is no text.
    pub(crate) fn input(&self, most: usize) -> Option<String> {
        let input = self
            .0
            .input
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        let mut text = String::new();
        let bound = u64::try_from(most).ok()?.saturating_add(1);
        input.take(bound).read_to_string(&mut text).ok()?;
        (text.len() <= most).then_some(text)
    }

    /// Returns the same world, holding `server`, the program's composition, which migrates a
    /// store and copies one: the first one given stands.
    #[must_use]
    pub fn serving(self, server: &'static dyn Composition) -> Self {
        let _first = self.0.server.set(server);
        self
    }

    /// Returns the same world, holding `release`, the program's release as its host states it:
    /// the first one given stands.
    ///
    /// # Examples
    ///
    /// ```
    /// let world = munus_cli::World::none().releasing("0.1.0");
    /// assert_eq!(world.release(), Some("0.1.0"));
    /// ```
    #[must_use]
    pub fn releasing(self, release: &'static str) -> Self {
        let _first = self.0.release.set(release);
        self
    }

    /// Returns the program's release, where its host gave the world one: none in a world a test or
    /// the tree made that gives none.
    #[must_use]
    pub fn release(&self) -> Option<&'static str> {
        self.0.release.get().copied()
    }

    /// Returns the program's composition, where the program gave the world one: none in a world a
    /// test or the tree made.
    #[must_use]
    pub fn server(&self) -> Option<&'static dyn Composition> {
        self.0.server.get().copied()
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

#[cfg(test)]
mod tests;
