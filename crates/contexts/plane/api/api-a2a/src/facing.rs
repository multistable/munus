// SPDX-License-Identifier: Apache-2.0
//! What stands around the edge, each value its host's to choose ([`Facing`]), and what the edge tells
//! its host ([`Told`]).

use machine::Failed;
use wire::{Reason, Text};

use crate::caller::Callers;

/// What stands around the edge: values alone, each its host's to choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facing {
    /// The one space served.
    pub space: Text,
    /// What every agent's URL begins with, with no `/` at its end: what a client calls it by.
    pub base: String,
    /// The hosts a call may name, and the address the edge may listen on.
    pub hosts: Hosts,
    /// The seat each principal acts as.
    pub callers: Callers,
    /// Who may read a card.
    pub cards: Cards,
    /// The address, `<role>/<key>`, whose card the host's own root gives, where it gives one.
    pub root: Option<Text>,
    /// The issuers of the tokens a call may carry, which a card names; none where none is named.
    pub issuers: Vec<Issuer>,
    /// What declares the role a caller acts under, as a caller refused its seat is told.
    pub declares: Declares,
}

/// What a caller refused its seat is told declares the role: where the plane lets a start declare
/// one, the caller's own take did, and it is refused nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declares {
    /// The settings' `charter.roles` alone, as in production.
    Charter,
    /// The settings' `charter.roles`, or the owner's `munus rule` of the role, as in development.
    CharterOrRule,
}

/// The hosts a call may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hosts {
    /// This machine's loopback address alone, as `127.0.0.1` or `localhost`, so that a web page
    /// whose own name was rebound to this machine is not served; and the edge listens there alone.
    Loopback,
    /// Any.
    Any,
}

/// Who may read a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cards {
    /// Anyone, with no credential.
    Anyone,
    /// Whoever the identity seam lets in.
    LetIn,
}

/// An issuer whose tokens a call may carry, as a card names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its `iss`.
    pub issuer: String,
    /// The audience it issues them for.
    pub audience: String,
}

/// What the edge tells its host of a call, which no answer says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told<'a> {
    /// The machine took the call to no answer.
    Failed(&'a Failed),
    /// The call's principal, this one, has no seat to act as.
    Unseated(&'a Text),
    /// The call's principal, the first, could not take its seat, the second, for the reason given:
    /// its role is not declared, or does not admit it.
    Untaken(&'a Text, &'a Text, Reason),
}
