// SPDX-License-Identifier: Apache-2.0
//! The embedded store's tests, in memory and on a file: each clause of the storage suite's group
//! of a step, a test of its own, and its other groups, called by name; how a store is opened and
//! what it lacks; a file written before moved forward; the store's time; what it answers to what
//! it has not built; and what it keeps beside a step that the suite does not ask. Each drives the
//! store's futures on threads of its own, with no runtime. The kill harness, and the opener a store
//! with no journal is opened by, are the crate's own tests under `src/`.

#[cfg(test)]
mod calls;
#[cfg(test)]
mod clauses;
#[cfg(test)]
mod factory;
#[cfg(test)]
mod file;
#[cfg(test)]
mod files;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod forward;
#[cfg(test)]
mod groups;
#[cfg(test)]
mod kept;
#[cfg(test)]
mod memory;
