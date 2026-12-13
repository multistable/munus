// SPDX-License-Identifier: Apache-2.0
//! The kernel: the specification's nouns, and how the kernel is asked and what it asks back.
//!
//! [`shape`] gives each word of the specification's table of words (§12) its one type, the
//! positions of an act, a task, a hold, a turn and a hand as closed sums, and the form in
//! which every decider is written: the questions it asks, the table of answers it is given,
//! and the verdict it returns.
//!
//! A clause lives in the folder of the section that states it: [`ledger`] (§1), [`parties`]
//! (§2), [`seats`] (§3), [`saying`] (§4), [`time`] (§5), [`rules`] (§6) and [`acts`] (§7). A decider lives in the folder of
//! its part of §8: [`admit`] (§8.1), [`react`] (§8.2), [`project`] (§8.3) and [`doors`] (§8.4). `shape` imports no other folder,
//! and no section's folder imports a decider's (`MAP-009`). The kernel is built in part: a
//! check that a decider meets and has not built stops it as not built, and never passes.
//!
//! The crate has no dependency, takes no clock, does nothing asynchronous, and builds with no
//! `std`, for a target that has none.
// No `std`: the tests alone, which run on the machine, take its prelude.
#![cfg_attr(not(test), no_std)]
// A position names every field it holds wherever it is taken apart, so that a field added
// later stops the build until each transition says what becomes of it. The lint's case that
// must fail is among the tests of `tools/xtask`.
#![deny(clippy::rest_pattern_accessible_field)]

extern crate alloc;

pub mod acts;
pub mod admit;
pub mod doors;
pub mod ledger;
pub mod parties;
pub mod project;
pub mod react;
pub mod rules;
pub mod saying;
pub mod seats;
pub mod shape;
pub mod time;
