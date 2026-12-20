// SPDX-License-Identifier: Apache-2.0
//! Waiting, and time (§5): a gated act, its pass and its expiry, and how a fact ends by the clock.
//!
//! [`deadline`] holds when a task's deadline comes, in each of its positions, and what the task
//! is once it has expired; [`acts`] holds what each act records first of what fell due on the
//! facts it names (§8.1, step 4), in the order §8.2 gives, and that it reads every other fact, as
//! a signal and a read do, as it stands; [`together`] holds what an act records where two things
//! fall due on its way: a hold's end that gives back the task it names, then that task's expiry,
//! and an expiry that passes the budget above. [`gated`] holds a send that a rule gates, when it
//! expires and which clause gates it; [`approval`] who may approve a gated act and what an approval
//! records where the act expired; [`pass`] the act read again at its pass, its author's own send,
//! and what a pass meets that is not built; [`seen`] who reads a gated act and the draw it holds.
//! [`react`] holds the courier's pass (§8.2), which records what fell due with no act; [`noted`]
//! that a task notes what it reads as after every step, an act's or a pass's, that changes that.
//! [`waits`] is their world of answers.

mod acts;
mod approval;
mod deadline;
mod gated;
mod noted;
mod pass;
pub(crate) mod react;
pub(crate) mod seen;
mod together;
pub(crate) mod waits;
