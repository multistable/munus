// SPDX-License-Identifier: Apache-2.0
//! The client's tests, each against a scripted server on the loopback address that answers fixed
//! values of the wire: each route and its typed answer, with what every call states; each class of
//! failure, and who can clear a refusal; what a call is made as; the retries, the literal retry
//! of an act left unsure, and a wait held, answered and dropped; the verdict on an act, over all its attempts; the receipt the
//! plane makes of an act whatever it carries; the literal retry as a value that a later client
//! sends; a call past the bound on a body, withheld; and a server written `https`, called over
//! TLS, trusted or not. The address at which nothing listens,
//! which the tests of a refused connection call, holds its port while they do; the address that
//! answers no attempt to connect keeps its listener's queue full while they call it.

#[cfg(test)]
mod answers;
#[cfg(test)]
mod bound;
#[cfg(test)]
mod connect;
#[cfg(test)]
mod failures;
#[cfg(test)]
mod given;
#[cfg(test)]
mod made_as;
#[cfg(test)]
mod nobody;
#[cfg(test)]
mod receipts;
#[cfg(test)]
mod retries;
#[cfg(test)]
mod retry;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod secured;
#[cfg(test)]
mod verdict;
