// SPDX-License-Identifier: Apache-2.0
//! The client of an A2A agent, as `munus front` calls the agent it fronts.
//!
//! It speaks A2A 1.0, and makes every call through `egress`, so that none goes round its defence
//! against a forged or moved address.
//!
//! [`card::read`] gets the agent's card at its URL (§8.2); [`card::interface`] chooses the first of
//! its interfaces in a binding this client speaks at `1.0`, and [`card::credential`] the header its
//! credential goes in. An [`Agent`] then sends a message, to be answered at once
//! (`returnImmediately`, §3.1.1, §3.2.2), reads a task (§3.1.3) and cancels one (§3.1.5), each with
//! `A2A-Version: 1.0` (§3.6.1), over JSON-RPC (§9) or HTTP+JSON (§11). Its types are `a2a-lf`'s, as
//! the edge's are; its two bindings are its own, since the official client's `Transport` is one
//! function for each operation, and a transport of ours would be both bindings written here anyway,
//! with prost, tonic and a second HTTP client round `egress` beside them.

mod agent;
pub mod card;
pub mod front;

pub use a2a;
pub use agent::{Agent, Presenting};
pub use card::{Bearer, Binding, Interface, Unfit};

/// Why a call to an agent came to no answer of its operation's shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// `egress` came to no answer: refused before the call, unreached, cut by its time or its cap
    /// on size, or broken.
    Unreached(egress::Unanswered),
    /// The agent answered another status than 200: its status, and what its body says.
    Refused {
        /// The status.
        status: u16,
        /// The body, as text.
        said: String,
    },
    /// The agent answered a JSON-RPC error: its code and its message.
    Rejected {
        /// The error's code.
        code: i64,
        /// The error's message.
        message: String,
    },
    /// The answer is not the shape its operation answers: what the reader said of it.
    NotTheShape(String),
    /// The agent's credential could not be read from its file, so no call was made.
    Uncredentialed,
}
