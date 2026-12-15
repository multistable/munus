// SPDX-License-Identifier: Apache-2.0
//! The kit runs journeys of an agent fleet's use through a driver, under faults, and keeps the score.
//!
//! Each journey is mapped to the invariants it holds, and the scoreboard says what came.
//!
//! A [`journey`] is a short scenario with its expected outcome, written as code over the
//! [`Driver`] trait, which speaks the kit's own words and no type of the plane: one driver
//! reaches an implementation in process, another through a running program, another an
//! incumbent. An [`invariant`] is a property a journey holds, named in the kit's own words and
//! mapped to the specification's §11; [`invariant::FIRST_RUNG`] is the one list of those the
//! first rung must hold. [`scoreboard::DECLARED`] is the one list of the steps at which a run
//! through a running munus may come to not built, each with its reason. The [`scoreboard`] folds
//! the runs and the floors read from their files
//! into the line a person reads and the JSON an agent reads; what was not counted says so, and
//! is never a zero.

pub mod driver;
pub mod floor;
pub mod invariant;
pub mod journey;
pub mod scoreboard;

pub use driver::{
    Address, Agent, Answer, Completion, Driver, Ending, Fault, Refusal, Remark, Remarks, Said,
    Sent, Shown, Task,
};
pub use invariant::Invariant;
pub use journey::{Came, Journey};
pub use scoreboard::{Run, Scoreboard};
