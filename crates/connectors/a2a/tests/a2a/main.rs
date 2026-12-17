// SPDX-License-Identifier: Apache-2.0
//! The client of an A2A agent's tests, against agents on the loopback address that the tests
//! script: the card read and the interface and credential it names, and each operation's bytes
//! over JSON-RPC and HTTP+JSON, against the specification's text, with what each answer is read as.

#[cfg(test)]
mod answers;
#[cfg(test)]
mod calls;
#[cfg(test)]
mod card;
#[cfg(test)]
mod front;
#[cfg(test)]
mod scripted;
