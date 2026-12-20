// SPDX-License-Identifier: Apache-2.0
//! The edge's tests, over a scripted machine on the loopback address: an agent's card, and who may
//! read it; who calls, and as which seat; a task in each state it may be in, its history, its
//! artifact and what is hidden of it; a message sent; one a rule of the owner's gates; the caller's seat taken for it; the share of held calls; a task canceled; both bindings, held to one result; what is refused, and how;
//! A2A's streams, a task's status after each step that changed it, once; and A2A's own types, held
//! to what munus writes by them.

// The wire's rules for its released schemas name the wire by its published name, which this crate
// imports as `wire`.
extern crate wire as munus_wire;

#[cfg(test)]
mod bindings;
#[cfg(test)]
mod callers;
#[cfg(test)]
mod cancels;
#[cfg(test)]
mod cards;
#[cfg(test)]
#[path = "../../../../../../wire/tests/wire/compat.rs"]
mod compat;
mod conforms;
#[cfg(test)]
mod edge;
#[cfg(test)]
mod gated;
#[cfg(test)]
mod held;
#[cfg(test)]
mod hidden;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod seats;
#[cfg(test)]
mod sends;
#[cfg(test)]
mod streams;
#[cfg(test)]
mod tasks;
#[cfg(test)]
mod types;
