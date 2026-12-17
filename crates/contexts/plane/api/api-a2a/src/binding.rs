// SPDX-License-Identifier: Apache-2.0
//! A2A's two HTTP bindings, as the edge serves them: JSON-RPC 2.0 ([`jsonrpc`]) and HTTP+JSON
//! ([`rest`]), each the reading of a call and the writing of its answer.

pub(crate) mod jsonrpc;
pub(crate) mod rest;
