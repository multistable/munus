// SPDX-License-Identifier: Apache-2.0
//! The edge's tests, over a scripted machine on the loopback address: an agent's card, and who may
//! read it; who calls, and as which seat; a task in each state it may be in, its history, its
//! artifact and what is hidden of it; a message sent, and the caller's seat taken for it; a task canceled; both bindings, held to one result; what is refused, and how;
//! and A2A's own types, held to what munus writes by them.

#[cfg(test)]
mod bindings;
#[cfg(test)]
mod callers;
#[cfg(test)]
mod cancels;
#[cfg(test)]
mod cards;
#[cfg(test)]
mod edge;
#[cfg(test)]
mod hidden;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod sends;
#[cfg(test)]
mod tasks;
#[cfg(test)]
mod types;
