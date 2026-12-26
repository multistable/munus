// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): each law and property as a plain function over regions, seats or a
//! state, apart from the cases that hold it, so that a walk of the kernel can call the same
//! functions; and the tests that hold each.
//!
//! [`laws`] holds the laws of regions, and [`properties`] P1, P10's last sentence and P14 over a
//! state and the acts that made it; [`walk`] walks a space of one role by the kernel's own
//! admission, answering each question from the state as a store would. [`region`] holds the one
//! function that says whether two regions overlap to its table of known answers and to the laws;
//! [`held`] the properties on walks drawn from a seed, and the two takes of a last place searched
//! in both orders; [`token`] P10 at a resource. [`taking`] a take beyond a free place, and
//! which register declares its role; and [`fallen`] what falls due on its way; [`covered`]
//! what a registration of a region holds up to; [`due`] when a hold next falls due by the clock;
//! [`ended`] a release and a revoke of a hold; [`beat`] the decider of a heartbeat; [`work`] a send
//! in the capacity of a binding, which is work under it; [`worked`] when a lease's silence
//! began, and what the plane keeps of work; and [`offer`] an offer of a seat by `assign`, and the
//! take it makes eligible.

mod beat;
mod covered;
mod due;
mod ended;
mod fallen;
mod held;
pub mod laws;
mod offer;
pub mod properties;
mod region;
pub mod taking;
mod token;
pub mod walk;
mod work;
mod worked;
