// SPDX-License-Identifier: Apache-2.0
//! An HTTP/1.1 listener that holds every caller to the bounds its user gives it: the accept loop,
//! the reading of a call's body, the stop and its drain. What answers a call is its user's
//! ([`Answers`]), as is each bound ([`Bounds`]), so it names no route, no status and no header of
//! its user's.

mod accept;
mod body;
mod bounds;
mod head;
mod race;

pub use accept::{Answers, Phase, Phases, Stop, run};
pub use body::{Came, Cut, read_off, whole};
pub use bounds::Bounds;
pub use head::{decoded, named, names};
pub use race::{Raced, raced};
