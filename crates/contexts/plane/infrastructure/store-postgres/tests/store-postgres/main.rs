// SPDX-License-Identifier: Apache-2.0
//! The store on Postgres's tests, on a real Postgres that `MUNUS_TEST_POSTGRES_URL` names: each
//! clause of the storage suite's groups, a test of its own, but the kill harness's, which the
//! crate's unit tests run; how a store is opened and refused, and one written before moved
//! forward; a server that hangs, behind a relay of the tests' own; and what the suite cannot see: the clock that runs back, a commit beside the era's
//! move and beside a keep, a call dropped before it ends, what a step keeps that no call reads
//! back, a write that rests on a turn or a value beside another writer of it, a backup's bytes,
//! and what a restore does beside a writer and on its failure; a connection a server or a pooler
//! ends, through a relay of the tests' own; and TLS, against servers of the tests' own in front of
//! that Postgres, through one of which a step's clauses run in every run, and the whole suite where
//! `MUNUS_TEST_POSTGRES_TLS` is set. Each test makes schemas of its own and drives them on a Tokio
//! runtime.

#[cfg(test)]
mod beside;
#[cfg(test)]
mod carried;
#[cfg(test)]
mod clauses;
#[cfg(test)]
mod factory;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod forward;
#[cfg(test)]
mod hung;
#[cfg(test)]
mod migrating;
#[cfg(test)]
mod opening;
#[cfg(test)]
mod operating;
#[cfg(test)]
mod relay;
#[cfg(test)]
mod reopened;
#[cfg(test)]
mod tls;
#[cfg(test)]
mod writers;
