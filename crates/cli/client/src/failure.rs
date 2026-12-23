// SPDX-License-Identifier: Apache-2.0
//! What a call answers when no typed answer came: one failure, of one class, and for an act left unsure its literal retry.
//!
//! The class is what an exit class is made from: a refusal carries the
//! problem the server answered, whose code sets one; the others are the
//! client's own. An act that its answers leave unsure, as the crate's table
//! says, hands back its literal retry, so that its author can send it again
//! under its id (§9, clause 3).

use std::fmt;

use wire::{Answers, Open, Problem};

use crate::retry::Retry;

mod withheld;

pub use withheld::{Unsendable, Withheld};

/// The longest a wait is, in seconds, which [`Client::LONGEST_WAIT`](crate::Client::LONGEST_WAIT) gives.
pub(crate) const LONGEST_WAIT: u16 = 300;

/// The longest token, in bytes, which [`Client::LONGEST_TOKEN`](crate::Client::LONGEST_TOKEN) gives.
pub(crate) const LONGEST_TOKEN: usize = 8 * 1024;

/// What a call answers when no typed answer came: its class, and for an act left unsure its literal retry.
///
/// # Examples
///
/// ```no_run
/// use std::net::SocketAddr;
/// use munus_client::{Class, Client};
/// use wire::{Act, ActName, MadeAs, Text};
///
/// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("ana")?)?;
/// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
/// if let Err(failure) = client.act(&Text::new("dev")?, &act) {
///     if let Some(retry) = failure.retry() {
///         client.again(retry)?;
///     }
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    class: Class,
    retry: Option<Box<Retry>>,
    landed: bool,
}

impl Failure {
    /// Returns the failure of a call that hands back no retry: a signal, a read or a wait, each
    /// made again as it was, or an act that the server decided; no attempt of it may have landed
    /// until [`Failure::maybe_landed`] says one may.
    pub(crate) const fn of(class: Class) -> Self {
        Self {
            class,
            retry: None,
            landed: false,
        }
    }

    /// Returns the failure of the act that `retry` holds, left unsure, which hands that retry
    /// back; no attempt of it may have landed until [`Failure::maybe_landed`] says one may.
    pub(crate) fn unsure(class: Class, retry: &Retry) -> Self {
        Self {
            class,
            retry: Some(Box::new(retry.clone())),
            landed: false,
        }
    }

    /// Returns the same failure, of a call an attempt of which may have landed.
    pub(crate) const fn maybe_landed(mut self) -> Self {
        self.landed = true;
        self
    }

    /// Says whether an attempt of the call may have landed, over every attempt made of it and not
    /// the last alone: one whose whole answer never came, or whose answer said the server could
    /// not finish, may have; one that made no connection, was never sent, or was answered with
    /// the server's decision may not. A retry that [`Client::again`](crate::Client::again) sends
    /// may have landed before, so its call always may have.
    ///
    /// Where none may have, no attempt reached a server. Where one may have, the call's last
    /// attempt says nothing of whether a server answers: an attempt after a lost answer may find
    /// no connection, its address refused, silent or out of reach, though the act landed.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::Client;
    /// use wire::{Act, ActName, MadeAs, Text};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
    /// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
    /// assert!(!failure.may_have_landed());
    /// let again = client.again(failure.retry().unwrap()).unwrap_err();
    /// assert!(again.may_have_landed());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn may_have_landed(&self) -> bool {
        self.landed
    }

    /// Returns the class of the failure, which an exit class is made from.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::{Class, Client, Transport};
    /// use wire::{MadeAs, Read, Text, Thing};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// let read = Read::new(MadeAs::Owner, Thing::Task(Text::new("t1")?));
    /// let failure = client.read(&Text::new("dev")?, &read).unwrap_err();
    /// assert_eq!(failure.class(), &Class::Transport(Transport::Refused));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn class(&self) -> &Class {
        &self.class
    }

    /// Returns the literal retry of an act left unsure, and nothing for an act the server decided or a call that is not an act: the crate's table says which is which.
    ///
    /// The retry holds the act whole, the message's content among it, and is as
    /// private as the message: see [`Retry`].
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::Client;
    /// use wire::{Act, ActName, MadeAs, Text};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
    /// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
    /// let retry = failure.retry().unwrap();
    /// assert_eq!(retry.id().as_str(), "a1");
    /// assert_eq!(retry.body(), serde_json::to_string(&act)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn retry(&self) -> Option<&Retry> {
        self.retry.as_deref()
    }

    /// Returns who can clear a refusal, as the problem the server answered gives it: the member
    /// its line carried, a later one kept as its text, and where it carried none, its reason's own;
    /// nothing for a reason this version does not know whose line carried none, nor for a failure
    /// that is no refusal.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::{Answers, Open, MadeAs, Read, Text, Thing};
    ///
    /// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("ana")?)?;
    /// let read = Read::new(MadeAs::Owner, Thing::Task(Text::new("t1")?));
    /// if let Err(failure) = client.read(&Text::new("dev")?, &read) {
    ///     if failure.answers() == Some(&Open::Known(Answers::Operator)) {
    ///         eprintln!("tell the person who runs munus: {failure}");
    ///     }
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn answers(&self) -> Option<&Open<Answers>> {
        match &self.class {
            Class::Refused(problem) => problem.refusal().answers(),
            Class::Unauthenticated
            | Class::Transport(_)
            | Class::NotTheShape { .. }
            | Class::Withheld(_) => None,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.class {
            Class::Refused(problem) => write!(
                formatter,
                "The server refused the call, `{}`: {}",
                problem.refusal().code().name(),
                problem.refusal().message()
            ),
            Class::Unauthenticated => {
                formatter.write_str("The server did not take the call's token.")
            }
            Class::Transport(transport) => formatter.write_str(transport.says()),
            Class::NotTheShape { status, said } => write!(
                formatter,
                "The answer, of status {status}, is not the call's shape: {said}."
            ),
            Class::Withheld(withheld) => write!(formatter, "The client sent nothing: {withheld}."),
        }
    }
}

impl std::error::Error for Failure {}

/// The class of a failure: refused, unauthenticated, transport, an answer that is not the call's shape, or withheld by the client.
///
/// # Examples
///
/// A release may add a member, so a match ends in a wildcard arm under every member it names:
///
/// ```
/// use munus_client::{Class, Transport};
///
/// fn said(class: &Class) -> &'static str {
///     match class {
///         Class::Refused(_) => "refused",
///         Class::Unauthenticated => "unauthenticated",
///         Class::Transport(_) => "transport",
///         Class::NotTheShape { .. } => "not the shape",
///         Class::Withheld(_) => "withheld",
///         _ => "another",
///     }
/// }
/// assert_eq!(said(&Class::Transport(Transport::Late)), "transport");
/// ```
///
/// Without that arm, the match does not compile:
///
/// ```compile_fail,E0004
/// # use munus_client::Class; fn said(class: &Class) {
/// match class { Class::Refused(_) | Class::Unauthenticated | Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_) => {} }
/// # }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Class {
    /// The server refused the call, in the problem it answered: its code, reason, details, fix and the rule that refused.
    Refused(Box<Problem>),
    /// The server did not take the call's token, and said nothing more.
    Unauthenticated,
    /// No whole answer came, for the reason it names.
    Transport(Transport),
    /// An answer came that is neither the call's shape nor a problem of its own status; for an act, a receipt of another act among them.
    NotTheShape {
        /// The status of the answer.
        status: u16,
        /// What the reader said of the answer.
        said: String,
    },
    /// The client withheld the call, for the reason it names, and sent nothing.
    Withheld(Withheld),
}

/// Why no whole answer came.
///
/// # Examples
///
/// A release may add a member, so a match ends in a wildcard arm under every member it names:
///
/// ```
/// use munus_client::Transport;
///
/// fn said(transport: &Transport) -> &'static str {
///     match transport {
///         Transport::Unreached | Transport::Refused | Transport::Nowhere | Transport::Unconnected => "unreached",
///         Transport::Unsent | Transport::Dropped | Transport::Late => "unanswered",
///         Transport::Untrusted { .. } => "untrusted",
///         _ => "another",
///     }
/// }
/// assert_eq!(said(&Transport::Nowhere), "unreached");
/// ```
///
/// Without that arm, the match does not compile:
///
/// ```compile_fail,E0004
/// # use munus_client::Transport; fn said(transport: &Transport) {
/// match transport { Transport::Unsent | Transport::Unreached | Transport::Refused | Transport::Nowhere | Transport::Unconnected | Transport::Dropped | Transport::Late | Transport::Untrusted { .. } => {} }
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Transport {
    /// The call was not sent: its request could not be made, or the client could not start.
    Unsent,
    /// No connection was made to the server, for another cause than those below: a name server
    /// asked to be asked again, or the attempt to connect failed otherwise.
    Unreached,
    /// The server's address refused the connection: nothing listens there now, as while a server
    /// is stopped, or before one that is being started again listens.
    Refused,
    /// No connection can be made to the server's host, which is never tried again: its name has no
    /// address, or no route leads to any address it has.
    Nowhere,
    /// No connection was made within the time to connect: nothing answered the attempt, as at an
    /// address that drops what it is sent, which cannot be told from a slow one.
    Unconnected,
    /// The connection closed before the whole answer came.
    Dropped,
    /// The whole answer did not come within the call's time.
    Late,
    /// The server, called over `https`, is not trusted, for the cause it names, and is never
    /// tried again: nothing was sent. A platform whose trust cannot be made, as one whose roots
    /// cannot be read, ends so too, with the cause [`Distrust::Certificate`].
    Untrusted {
        /// Why it is not trusted.
        cause: Distrust,
    },
}

/// Why a server called over `https` is not trusted.
///
/// # Examples
///
/// A release may add a member, so a match ends in a wildcard arm under every member it names:
///
/// ```
/// use munus_client::Distrust;
///
/// fn said(cause: &Distrust) -> &'static str {
///     match cause {
///         Distrust::Certificate => "certificate",
///         Distrust::Handshake => "handshake",
///         _ => "another",
///     }
/// }
/// assert_eq!(said(&Distrust::Handshake), "handshake");
/// ```
///
/// Without that arm, the match does not compile:
///
/// ```compile_fail,E0004
/// # use munus_client::Distrust; fn said(cause: &Distrust) {
/// match cause { Distrust::Certificate | Distrust::Handshake => {} }
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Distrust {
    /// Its certificate is not one the client's trust holds for its host, or no certificate can be
    /// checked: the platform's trust could not be made.
    Certificate,
    /// The handshake failed otherwise, as where the server speaks no TLS.
    Handshake,
}

impl Transport {
    /// Returns what happened, in one sentence.
    const fn says(self) -> &'static str {
        match self {
            Self::Unsent => {
                "The call was not sent: its request could not be made, or the client could not start."
            }
            Self::Unreached => "No connection was made to the server.",
            Self::Refused => "The server's address refused the connection: nothing listens there.",
            Self::Nowhere => {
                "The server's host cannot be reached: its name has no address, or no route leads to any it has."
            }
            Self::Unconnected => "No connection was made to the server within the time to connect.",
            Self::Dropped => "The connection closed before the whole answer came.",
            Self::Late => "The whole answer did not come within the call's time.",
            Self::Untrusted {
                cause: Distrust::Certificate,
            } => "The server's certificate is not one this client trusts for its host.",
            Self::Untrusted {
                cause: Distrust::Handshake,
            } => "The server answered no TLS handshake this client takes.",
        }
    }
}
