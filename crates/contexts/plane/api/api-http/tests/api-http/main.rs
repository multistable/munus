// SPDX-License-Identifier: Apache-2.0
//! The HTTP API's tests, each against a server on the loopback address over a scripted machine,
//! which answers fixed values of the wire through `Speak`, called with the standard library's
//! sockets byte for byte: each route and its answer; who calls, its host, its token and its
//! principal; the identity seam, the principal it names and its refusals, and production's hosts; each problem, its status against its line's; the bounds on a caller; a stop, now or after a drain, and
//! readiness; and a wait, its length, its caller leaving, and the waits' share of the connections; and the held
//! clock's route; and the operator's read of a space's health, and of its metrics; and a
//! body that holds a field the server does not know.

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod callers;
#[cfg(test)]
mod clock;
#[cfg(test)]
mod health;
#[cfg(test)]
mod known;
#[cfg(test)]
mod metrics;
#[cfg(test)]
mod problems;
#[cfg(test)]
mod ready;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod seam;
#[cfg(test)]
mod served;
#[cfg(test)]
mod stopped;
#[cfg(test)]
mod waits;
