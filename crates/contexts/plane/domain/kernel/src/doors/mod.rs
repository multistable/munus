// SPDX-License-Identifier: Apache-2.0
//! The door (§8.4): the deciders of what comes to the plane from a registration's door.
//!
//! A door and a card are signals, each heard from the registration's own registrant ([`open`]);
//! a door's reply to a hand is the runtime's `take` or the plane's `end`, or nothing where it
//! counts for nothing ([`reply`]). What the courier records at a door, the hands and their
//! run-outs, is the courier's (`react`'s `doors`).
//!
//! What a door's hands are, and when a key is tried again, are §8.4's clauses, in `seats::door`.

pub mod open;
pub mod reply;
