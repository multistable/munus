// SPDX-License-Identifier: Apache-2.0
//! State (§1): the fold of a space's verdicts and signals, and how a measure and a budget move.
//!
//! A verdict holds everything that was decided: the entries, each fact at its new value, what
//! is served to each head, what each measure over a window gains and each budget's new numbers.
//! So [`apply`] takes no clock, no answer and no rule to look up, and returns no error: a
//! verdict that was decided always applies, as a replay applies outcomes and never decides
//! again (§9, clause 10). A signal is kept beside the ledger and takes no revision
//! ([`signal::kept`]); what a signal's decider decided, a `Heard`, is folded by [`heard`] as a
//! verdict is, the signal kept and whatever followed on its way; what the courier's decider
//! decided, a `Reacted`, by [`reacted`]. The state is a value: the kernel keeps nothing between calls, and whoever
//! holds a state passes it.
//!
//! [`order`] says where each entry stands in the order; [`measure`] holds the measures and
//! their law; [`meter`] the meters and who records a cost; [`budget`] what each step moves of a
//! budget's numbers up the tree of tasks, and [`budget::tree`] the same numbers from scratch;
//! [`keys`] the keys each fact is found by.

pub mod budget;
pub mod keys;
pub mod measure;
pub mod meter;
pub mod order;
pub mod signal;
pub mod state;

pub use state::{State, apply, heard, reacted, replied};
