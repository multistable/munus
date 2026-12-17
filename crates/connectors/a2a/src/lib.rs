// SPDX-License-Identifier: Apache-2.0
//! The client of an A2A agent, as `munus front` calls the agent it fronts.
//!
//! It speaks A2A 1.0, and makes every call through `egress`, so that none goes round its defence
//! against a forged or moved address.
//!
//! [`card::read`] gets the agent's card at its URL (§8.2); [`card::interface`] chooses the first of
//! its interfaces in a binding this client speaks at `1.0`, and [`card::presented`] the headers its
//! credential goes in. An [`Agent`] then sends a message, to be answered at once
//! (`returnImmediately`, §3.1.1, §3.2.2), reads a task (§3.1.3) and cancels one (§3.1.5), each with
//! `A2A-Version: 1.0` (§3.6.1), over JSON-RPC (§9) or HTTP+JSON (§11). Its types are `a2a-lf`'s, as
//! the edge's are; its two bindings are its own, since the official client's `Transport` is one
//! function for each operation, and a transport of ours would be both bindings written here anyway,
//! with prost, tonic and a second HTTP client round `egress` beside them.

mod agent;
mod binding;
pub mod card;
mod failed;
pub mod front;

pub use a2a;
pub use agent::{Agent, Presenting};
pub use binding::Binding;
pub use card::{Bearer, Header, Interface, Unfit};
pub use failed::{Away, Credential, Failed, ForGood, Named, Place};
