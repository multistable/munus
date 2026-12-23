// SPDX-License-Identifier: Apache-2.0
//! What a client withholds: a call it sends nothing of, and why; and what a header cannot carry,
//! which a client is refused at its making for.

use std::fmt;

use super::{LONGEST_TOKEN, LONGEST_WAIT};

/// Why the client withheld a call, and sent nothing.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use munus_client::{Class, Client, Withheld};
/// use wire::{MadeAs, Read, Text, Thing};
///
/// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("ana")?)?;
/// let read = Read::new(MadeAs::Owner, Thing::Task(Text::new("t1")?));
/// let failure = client.wait(&Text::new("dev")?, &read, Client::LONGEST_WAIT + 1).unwrap_err();
/// assert_eq!(failure.class(), &Class::Withheld(Withheld::TooLong));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A release may add a member, so a match ends in a wildcard arm under every member it names:
///
/// ```
/// use munus_client::Withheld;
///
/// fn said(withheld: &Withheld) -> &'static str {
///     match withheld {
///         Withheld::AnotherServer | Withheld::AnotherPrincipal => "another's retry",
///         Withheld::TooLong | Withheld::TooLarge => "too long",
///         Withheld::Unreadable { .. } => "unreadable",
///         Withheld::InClear => "in clear",
///         _ => "another",
///     }
/// }
/// assert_eq!(said(&Withheld::InClear), "in clear");
/// ```
///
/// Without that arm, the match does not compile:
///
/// ```compile_fail,E0004
/// # use munus_client::Withheld; fn said(withheld: &Withheld) {
/// match withheld { Withheld::AnotherServer | Withheld::AnotherPrincipal | Withheld::TooLong | Withheld::TooLarge | Withheld::Unreadable { .. } | Withheld::InClear => {} }
/// # }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Withheld {
    /// The retry is of an act sent to another server than the client's, where it would be another act.
    AnotherServer,
    /// The retry is of an act made by another principal than the client's, under whom its id would name another act (§9, clause 3).
    AnotherPrincipal,
    /// The wait is longer than [`Client::LONGEST_WAIT`](crate::Client::LONGEST_WAIT).
    TooLong,
    /// The call's body is longer than the wire's [`BODY_BOUND`](wire::BODY_BOUND): a server refuses it, and past twice the bound its refusal may reach the client as a reset.
    TooLarge,
    /// No server could read the act, as one that holds a whole number past ±9007199254740991.
    Unreadable {
        /// What the wire's reader said of the act.
        said: String,
    },
    /// The server is written `http`, and its host has no address on this machine or a private
    /// network: the call would carry its token in clear across the internet, so nothing was sent,
    /// and no connection was made.
    InClear,
}

impl fmt::Display for Withheld {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnotherServer => formatter.write_str(
                "the act was first sent to another server than the client's, so only a client of that server sends it again",
            ),
            Self::AnotherPrincipal => formatter.write_str(
                "the act was first made by another principal than the client's, so only a client of that principal sends it again",
            ),
            Self::TooLong => write!(
                formatter,
                "a wait is at most {LONGEST_WAIT} seconds, and is made again once it answers that nothing has ended"
            ),
            Self::TooLarge => write!(
                formatter,
                "the call's body is longer than the {} bytes a server takes; a long content is sent as where its reader can fetch it",
                wire::BODY_BOUND
            ),
            Self::Unreadable { said } => write!(formatter, "no server could read the act: {said}"),
            Self::InClear => formatter.write_str(
                "the server is written `http://`, and its host has no address on this machine or a private network, so its token would cross the internet in clear: write it `https://`",
            ),
        }
    }
}

/// What a header cannot carry, which a client is refused at its making for.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use munus_client::{Client, Unsendable};
/// use wire::Text;
///
/// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
/// let made = Client::new(server, "dev_01\n23", &Text::new("ana")?);
/// assert_eq!(made.unwrap_err(), Unsendable::Token);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A release may add a member, so a match ends in a wildcard arm under every member it names:
///
/// ```
/// use munus_client::Unsendable;
///
/// fn said(unsendable: &Unsendable) -> &'static str {
///     match unsendable {
///         Unsendable::Token | Unsendable::LongToken => "token",
///         Unsendable::Principal => "principal",
///         _ => "another",
///     }
/// }
/// assert_eq!(said(&Unsendable::Principal), "principal");
/// ```
///
/// Without that arm, the match does not compile:
///
/// ```compile_fail,E0004
/// # use munus_client::Unsendable; fn said(unsendable: &Unsendable) {
/// match unsendable { Unsendable::Token | Unsendable::LongToken | Unsendable::Principal => {} }
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsendable {
    /// The token holds a character that a header cannot carry, a control character.
    Token,
    /// The token is longer than [`Client::LONGEST_TOKEN`](crate::Client::LONGEST_TOKEN) bytes,
    /// which a server would answer 431 without reading the call.
    LongToken,
    /// The principal holds a character that a header cannot carry, a control character.
    Principal,
}

impl fmt::Display for Unsendable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Token => formatter
                .write_str("The token holds a control character, which a header cannot carry."),
            Self::LongToken => write!(
                formatter,
                "The token is longer than the {LONGEST_TOKEN} bytes a call carries."
            ),
            Self::Principal => formatter
                .write_str("The principal holds a control character, which a header cannot carry."),
        }
    }
}

impl std::error::Error for Unsendable {}
