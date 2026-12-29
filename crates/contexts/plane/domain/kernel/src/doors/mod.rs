// SPDX-License-Identifier: Apache-2.0
//! The door (§8.4): the deciders of what comes to the plane from a registration's door.
//!
//! A door and a card are signals, each heard from the registration's own registrant ([`open`]);
//! a door's reply to a hand is the runtime's `take` or the plane's `end` while the task still
//! waits for that door (`waits`), and else the plane's `hand` that states it, or nothing where it
//! counts for nothing ([`reply`]); an act that takes a task handed there ends its hand as the reply
//! `taken` would ([`taken`]); and an act that takes a task waiting at a key out of its key's queue
//! makes what waits there due again, as one that leaves a task waiting (`returned`) makes it due at
//! the door there ([`queue`]). A door whose registration ends hands nothing more, and what
//! waits under it falls due otherwise ([`released`]). A door's `ok` to a wake's call ends every wake
//! the call was for ([`woke`]). What the courier records at a door, the hands and their run-outs and the wakes it
//! calls, is the courier's (`react`'s `doors` and `wakes`).
//!
//! What a door's hands are, and when a key is tried again, are §8.4's clauses, in `seats::door`.

pub mod open;
pub(crate) mod place;
pub mod queue;
pub mod released;
pub mod reply;
mod returned;
pub mod taken;
pub(crate) mod waits;
pub mod woke;
