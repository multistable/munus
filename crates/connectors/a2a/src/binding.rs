// SPDX-License-Identifier: Apache-2.0
//! The two bindings of A2A this client speaks, which a card offers and an answer is read by.

/// The binding an interface is called in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// JSON-RPC 2.0, every call a `POST` to the interface's URL (§9).
    JsonRpc,
    /// HTTP+JSON, each operation at a path of its own under the interface's URL (§11).
    Rest,
}
