// SPDX-License-Identifier: Apache-2.0
//! An HTTP listener that holds every caller to the bounds its user gives it.
//!
//! It is the accept loop, the reading of a call's body, and the stop with its drain. What answers a
//! call is its user's ([`Answers`]), as is each bound ([`Bounds`]), so it names no route, no status
//! and no header of its user's.

mod accept;
mod body;
mod bounds;
mod head;
mod held;
mod race;
mod stall;

pub use accept::{Answers, Phase, Phases, Stop, run};
pub use body::{Came, Cut, read_off, whole};
pub use bounds::Bounds;
pub use head::{decoded, named, names, values};
pub use held::{Held, Holding, PAUSE, Unheld, share};
pub use race::{Raced, raced};
