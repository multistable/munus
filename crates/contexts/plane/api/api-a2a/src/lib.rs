// SPDX-License-Identifier: Apache-2.0
//! A2A 1.0 over a machine: an agent for each address, its card and its tasks, over both HTTP bindings.
//!
//! A driving adapter: it translates A2A to the machine's calls in the wire's words, and decides
//! nothing. A2A's own words stop here: no other crate names one.
//!
//! A [`Server`] is one value, made of what its host gives it: a listener; a machine that speaks the
//! wire ([`machine::Speak`]); the identity seam's adapter a call is let in by; and [`Facing`], what
//! stands around the edge, each value the host's to choose. Under `/a2a/<space>/<role>/<key>`, the
//! key one escaped segment, it serves the agent that address is:
//!
//! - `GET /.well-known/agent-card.json`: its card, made of what the runtime that serves the address
//!   says of itself ([`machine::Speak::carded`]), and of the address's name for what it leaves out,
//!   so that an address nobody described has a card like one nobody holds;
//! - `POST` on the agent's own URL: JSON-RPC 2.0;
//! - the paths of HTTP+JSON, `/tasks/<id>` among them;
//!
//! and, where the host names an address for it, that address's card at the root's own
//! `/.well-known/agent-card.json`.
//!
//! Of A2A's operations it serves `GetTask`. Each other is answered `UnsupportedOperationError`, and
//! each on push notifications `PushNotificationNotSupportedError`, so a client learns at once what
//! is not here.
//!
//! Every call is taken in one order: its host, where a call must name this machine; its path; for
//! a card, the seam, unless cards are for anyone; then the seam, and the seat its principal acts as;
//! its body; its version, `A2A-Version: 1.0`; its operation and what it names; then the machine.
//! What is refused before the body is read is refused as HTTP alone, on either binding; a JSON-RPC
//! call that was read is always answered 200, its error in its body, since a client of A2A reads no
//! error from another status.

mod address;
mod answer;
mod binding;
mod call;
mod caller;
mod card;
mod facing;
mod operation;
mod parts;
mod refused;
mod route;
mod server;
mod tables;
mod task;
mod version;

pub use caller::extension::schemas;
pub use caller::{Callers, Others};
pub use facing::{Cards, Declares, Facing, Hosts, Issuer, Told};
pub use listen::{Bounds, Stop};
pub use server::{BOUNDS, Server, Unserved};
pub use tables::{Unmarked, tables};
