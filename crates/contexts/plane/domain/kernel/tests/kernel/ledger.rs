// SPDX-License-Identifier: Apache-2.0
//! The ledger (§1): each property and law as a plain function over a state, apart from the cases
//! generated from a seed that hold it, so that a walk of the kernel and the model can call the
//! same functions; and the tests that hold each over its cases.
//!
//! [`properties`] holds P8, P10's half that the ledger owns, P19, the law of the tree of
//! budgets, clause 7 and each measure's law. [`seeded`] draws cases from a seed, with no
//! dependency. [`budgets`] moves a space's budgets only by the ledger's own functions. [`heard`]
//! folds what a signal's decider decided, as a verdict is folded. [`keys`] holds the keys each
//! fact is found by.

mod budget;
mod budgets;
mod examples;
mod heard;
mod ids;
mod keys;
mod measure;
mod meter;
mod order;
pub mod properties;
pub mod seeded;
mod signal;
