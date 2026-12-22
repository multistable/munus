// SPDX-License-Identifier: Apache-2.0
//! The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
//!
//! A [`Client`] makes four calls on a space, one for each of its routes in the API's version 1,
//! and blocks until each is answered: an act, answered with a [`Receipt`]; a
//! signal, answered with what munus [`Signalled`]; a read, answered with what
//! is [`Seen`]; and a wait, a read that the server holds until what it names
//! has ended or its seconds have passed, answered [`Waited`]. In
//! development it moves a server's held clock too ([`Client::clock`]),
//! answered once the courier's loop has passed at the time moved to. The API's
//! version is its routes' (`/v1/`) alone. Every call states its token, and
//! the principal it is made by where the token does not name it: a development
//! token's, never an issuer's ([`Client::issued`]). It sends one of the wire's shapes
//! and nothing else: the client holds no rule of the plane, and no word but
//! the wire's.
//!
//! A client calls one [`Server`], named by its URL, `https://` or `http://`,
//! a host and a port. Over `https`, the server is trusted by the platform's
//! roots, or by a bundle the program gives ([`Client::trusting`]); `http` is
//! called only at an address of this machine or a private network, so that a
//! token never crosses the internet in clear. A call with no typed answer fails with one [`Failure`], whose
//! [`Class`] says which: refused, with the problem the server answered;
//! unauthenticated; [`Transport`], where no whole answer came; an answer that
//! is not the call's shape; or [`Withheld`], where the client sent nothing, as
//! for a call whose body is past the wire's [`BODY_BOUND`], which the server
//! would refuse.
//!
//! A release may add a member to a failure type: each enum the crate exports is
//! `#[non_exhaustive]`. So a match on one, in this workspace as anywhere, names every member and
//! ends in a wildcard arm standing alone, with `#[expect(clippy::match_same_arms, …)]` where it
//! repeats an arm: merged into another arm, a wildcard is not seen by Clippy's
//! `wildcard_enum_match_arm`, which the workspace denies and which names each match when a member
//! is added. The lint reads only a match whose arms name the type's own members: a member named
//! inside a pattern on another type, as `Class::Transport(Transport::Late)`, or in `matches!`, it
//! does not see, so such a type gets a match of its own. Add the member to each match it names.
//!
//! What an act or a read is made as is the caller's to state, and the
//! session's own seat where it states nothing ([`Client::made_as`]); the wire
//! itself stays explicit.
//!
//! # Whether an act was recorded
//!
//! [`Client::act`] sends an act never sent before, and [`Client::again`] one
//! that was: an act left unsure hands back its literal [`Retry`], and is sent
//! again only through `again`, by this process or by a later one that read the
//! retry back, never through `act` under the same id. The client keeps nothing
//! of a call once it has answered, so `act` cannot tell an id it was given
//! before, and takes the act as never sent: an answer that is not about its
//! id would call it not recorded, though an earlier attempt may have landed.
//! A retry holds the act whole, the message's content among it, so it is as
//! private as the message.
//!
//! An act carries the id its author made before it was first sent, so every
//! attempt sends the same bytes. Its call ends sure, where an answer says
//! whether the act was recorded, or unsure, where none does, and then hands
//! back the act's literal [`Retry`] (§9, clause 3). The verdict is over every
//! attempt, not the last alone: once one may have landed, only an answer about
//! the act's own id makes it sure, since the refusal of one attempt says
//! nothing of another.
//!
//! | What ended the call | An attempt before it may have landed | None before it may have |
//! |---|---|---|
//! | 200 with the act's receipt, which names its id and its digest | sure: recorded | sure: recorded |
//! | a problem of 400 to 499 whose reason is `id_conflict` | sure: not recorded, as another act holds its id | sure: not recorded |
//! | 401 | unsure | sure: not recorded |
//! | any other problem of 400 to 499, or of 501, a stop as not built | unsure | sure: not recorded |
//! | 431, whatever its body: a head past the server's bound, which no route read | unsure | sure: not recorded |
//! | a problem of 500 to 599 but 501, or of any status with the code `transient` | unsure | unsure: it may have landed |
//! | an answer that is not the shape: another status but 431, a body that is neither a receipt nor a problem, a problem that says another status than the answer's, or a receipt of another id or digest | unsure | unsure: it may have landed |
//! | no whole answer: the connection dropped, or the answer was late | unsure | unsure: it may have landed |
//! | no connection: refused, not made in time, a host that cannot be reached; or no request that could be sent | unsure | unsure, as no answer came, though nothing landed |
//! | a server over `https` not trusted: its certificate, or its handshake | unsure | sure: not recorded, as nothing was sent |
//! | a retry withheld from another server or principal | unsure, as it was | never read so |
//! | an act withheld, its body past [`BODY_BOUND`] | unsure, as it was | sure: not recorded, as nothing was sent |
//! | an act withheld, as no server could read it | never read so | sure: not recorded, as nothing was sent |
//! | a call withheld, as its server is written `http` and its host has no address of this machine or a private network | unsure, as it was | sure: not recorded, as nothing was sent and no connection made |
//!
//! A retry may have been sent before, by this process or by another that read
//! it, so the first column is always [`Client::again`]'s. Which column a call
//! ended in, [`Failure::may_have_landed`] says: a call that made no connection
//! in its first column may still have landed, so a caller says that no server
//! answers only in the second.
//!
//! [`Receipt`]: wire::Receipt
//! [`Signalled`]: wire::Signalled
//! [`Seen`]: wire::Seen
//! [`Waited`]: wire::Waited
//! [`BODY_BOUND`]: wire::BODY_BOUND

mod attempt;
mod client;
mod failure;
mod private;
mod retries;
mod retry;
mod server;
mod tls;
mod verdict;
mod waits;

pub use client::Client;
pub use failure::{Class, Distrust, Failure, Transport, Unsendable, Withheld};
pub use retries::Told;
pub use retry::Retry;
pub use server::{Server, Uncallable};
pub use tls::Untrustworthy;
