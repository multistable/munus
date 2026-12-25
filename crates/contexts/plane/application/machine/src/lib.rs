// SPDX-License-Identifier: Apache-2.0
//! The machine admits an act and makes a read through a store, deciding nothing but `chartered`.
//!
//! The kernel decides; the store keeps; the machine asks the one and writes to the other. A
//! [`Machine`] serves one space, given as a value ([`Setting`]): its owner and the lines of §6.7
//! that stand in it, at their defaults where the space is as the machine makes one
//! ([`Setting::new`]), whose first generation [`Machine::make`] gives the anchor.
//! [`Machine::admit`] converses with the kernel's `Admit` over the store's
//! reads, all at one head, and commits its verdict as one step, or counts its refusal
//! (§8.1); [`Machine::react`] converses with `React` the same way, as the courier, and commits
//! what it records (§8.2); [`courier::pass`] is one call of the courier's loop, one pass over each
//! space the store's due list names, read on past each space it passed, and [`courier::run`] the
//! loop itself, at each nudge of any space, at the earliest due time and at least every
//! [`follow::EVERY`]; [`Machine::signal`] converses with a
//! signal's decider, keeps what it heard beside the ledger and commits what followed on its way
//! (§1.3), a pull's turn and a heartbeat's time among them (§3.2, §4.6), and a door's and a
//! card's values (§8.4); [`Machine::reply`] converses with the kernel's decider of a door's reply
//! to a hand and commits what it records, with the hands at the door (§8.4), and
//! [`Machine::ring`] rings a hand's bell through the door's port and takes the reply so;
//! [`Machine::woke`] converses with the kernel's decider of a door's `ok` to a wake's call and
//! commits what it records, and [`Machine::call`] makes a wake's call through the same port and
//! takes an `ok` so (§8.4, rule 7);
//! [`Machine::read`]
//! converses with `Project` and commits nothing (§8.3), and [`Machine::content`] and
//! [`Machine::read_shown`] read the same way what a message says, for a reader the projection shows
//! it at the grade of content, a pull's shown tasks each with its message; [`Machine::wait`] holds such a read open
//! until what it names has ended or its deadline passes, and [`follow::follow`] wakes the waits as
//! the space's ledger is committed, at each nudge of the host's seam, [`follow::Nudge`], and at
//! least every [`follow::EVERY`]; [`follow::tell`] tells a host's log what lands, from the same
//! feed ([`Landed`]).
//! [`Machine::act`] admits an act as the wire carries it, read as the kernel's ([`speak::made`]),
//! and answers it in the wire's words ([`Acted`]); [`Machine::heard`] hears a signal so
//! ([`Heard`]), and [`Machine::viewed`] and [`Machine::waited`] read and wait so.
//! `chartered` is its refusal of a `rule` that the host's settings own, a role's or, as
//! `limit_chartered`, a line's ([`Machine::chartering`], [`Machine::limiting`]).
//! A question it has not built stops the act as not built, and writes nothing. [`spell`] holds how
//! it spells what the store holds, an entry and a fact, as bytes.
//!
//! The identity seam's port is the machine's to give the edge, which imports the application
//! alone: [`Identity`], what a call presents to it ([`Presented`]) and what it answers
//! ([`Identified`], [`Unidentified`], [`Check`]), and development's adapter ([`Development`]). The
//! host chooses the adapter, and the edge asks it before any call reaches the machine, which takes
//! the principal it names.

mod admit;
mod answer;
mod converse;
pub mod courier;
pub mod follow;
mod machine;
mod project;
mod react;
mod reply;
mod ring;
mod signal;
pub mod speak;
pub mod spell;
#[cfg(test)]
mod tests;
pub mod wait;

pub use identity::{
    Check, Development, Identified, Identifying, Identity, Presented, Unidentified,
};
pub use machine::{
    Admission, BLOCK, Case, Failed, Machine, Pass, Refused, Refuses, Setting, Standing, Worded,
};
pub use project::{Shown, Told};
pub use react::Found;
pub use ring::{Called, Rung, Unreplied};
pub use speak::{
    Acted, Awaited, Health, Heard, Landed, Metrics, Naming, SentTask, Speak, TaskEnded,
    TaskWithMessages, TasksSent,
};
pub use wait::Waited;
