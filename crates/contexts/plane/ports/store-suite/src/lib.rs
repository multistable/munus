// SPDX-License-Identifier: Apache-2.0
//! The storage suite: a function for each clause of what a store must give, which each store's tests run, and the wrapper that injects faults at the port's edge.
//!
//! A store is admitted by the suite (`docs/store.md`). Each clause is an `async fn` that takes
//! a [`Factory`]: the store's tests hand the suite new places to keep a store in, handles opened
//! on them, and their own way to run work at once. The suite starts no thread and drives no
//! future: the store's tests drive each clause with whatever drives the store.
//!
//! Each group of the port that the suite holds is a module, with its clauses, its closed sum
//! (such as [`ledger::Clause`]), one function that runs a clause by its member, and one that
//! runs every clause of the group into a [`Run`]; and every group but the anchor's and
//! durability's is one member of [`Group`], which [`every_group`] runs by it:
//!
//! | Module | The group it holds | Its clauses |
//! |---|---|---|
//! | [`ledger`] | a step: the reads by id, by party and by overlap of regions, the read of one group of a measure over a window, the store's time and the one commit; and, as a group of its own, [`ledger::carried`], what a step serves to a seat's head, the work under a hold, the holds begun at a region and an entry's content; [`ledger::counted`], a measure over live facts; and [`ledger::turns`], the turns a step and a pull keep | the unit, the order, the whole step, the era, the id, writers and readers at once, what is kept, a measure over a window; what a step carries, what counts, the turns, their bounds, and what an export and a restore keep of each |
//! | [`beside`] | what takes no revision | a signal's last value, a refusal's count, the last time the plane could admit, the commit that rests on a signal, a number past what a store's integer holds |
//! | [`courier`] | the courier, and the read by due time | the time asked and not the store's clock, the earliest first across spaces and the limit, what steps move, a signal's due time, the read by due time |
//! | [`followers`] | followers | the feed in revision order, content byte for byte, a cursor too old, a follower beside a writer, a follower's cursor |
//! | [`operator`] | the operator | a restore and its era, a backup beside a writer, the order and time across a restore, a stale era, the sink and the supply, an export and an import, the era after an import, an import refused, an export beside a writer, what takes no revision across them, a signal decided at a place a restore lost |
//! | [`kills`] | durability | a process ended in the middle of a commit, many times |
//! | [`anchor`] | the anchor, beside the store | a new anchor, the rule's answers kept, what reads back on another handle, a number past what a store's integer holds |
//!
//! A clause never panics. It answers [`Ran::Held`], [`Ran::Lacked`] where the store lacks the
//! [`store::Capability`] it needs, which it asks before any call of the port, or a [`Broken`]
//! that says what the store answered against what was due. So one assertion over a [`Run`] shows
//! every clause that broke and every clause that was not run. A store lacking a backup is not run
//! on the backup's clauses, one lacking durability not on [`kills`], one lacking several writers
//! not on the three clauses of writers at once; no clause needs failover, which no call of the
//! port makes. A store's tests assert that no clause broke and which were not run, `broken()`
//! empty and `lacked()` as the store says, rather than the names that held, so that a clause
//! the suite gains fails a store only where the store does not hold it.
//!
//! Work beside a writer that does not move, a reader's next read or a copy that does not begin,
//! breaks its clause after [`Factory::patience`] looks; a call of the store that never returns
//! hangs the clause that makes it, so a store's tests run the suite under a limit of time.
//!
//! [`Faults`] wraps a store and injects a fault at one of two points of its next commit or keep, a
//! pull's turn or a signal's last value, a [`Point`]: before it, or after it and before its
//! answer. Every other call passes through.
//! [`kills`] holds durability through a child process that each store's tests start and end,
//! by [`kills::Ends`].
//!
//! [`census`] reads the text of a module of a store's tests that runs each clause of a group
//! alone, a test of its own so that each is timed alone, and says each member that has no test
//! there in the one form.
//!
//! What the suite does not hold yet: that an entry's time is not after the store's own; how a signal's due time
//! and a fact's combine for one thing, which is not settled; that no revision issued before a
//! restore is issued again, which is the plane's; a copy beside a writer that a store tears
//! inside a window shorter than a commit, since the clause makes a commit overlap the copy's
//! first chunk and not the store's reading before it, so each store holds its copies to one
//! revision by its own test; and a power cut and a failover, which no kill of a process shows.

pub mod anchor;
pub mod beside;
mod calls;
pub mod census;
pub mod courier;
mod factory;
mod faults;
mod fixture;
pub mod followers;
mod judge;
pub mod kills;
pub mod ledger;
pub mod operator;
mod ran;
mod said;

pub use factory::Factory;
pub use faults::{Faults, Point};
pub use ran::{Broken, Ran, Run};

use store::{Beside, Courier, Followers, Ledger, Operator};

/// A group of the suite that a store of the ledger's ports runs; the anchor's and durability's
/// run on other factories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// A step: [`ledger`].
    Ledger,
    /// What a step carries: [`ledger::carried`].
    Carried,
    /// A measure over live facts: [`ledger::counted`].
    Counted,
    /// The turns a step and a pull keep: [`ledger::turns`].
    Turns,
    /// What takes no revision: [`beside`].
    Beside,
    /// The courier: [`courier`].
    Courier,
    /// Followers: [`followers`].
    Followers,
    /// The operator: [`operator`].
    Operator,
}

impl Group {
    /// Every group, in the order the suite's table names them.
    pub const ALL: &'static [Self] = &[
        Self::Ledger,
        Self::Carried,
        Self::Counted,
        Self::Turns,
        Self::Beside,
        Self::Courier,
        Self::Followers,
        Self::Operator,
    ];
}

/// Runs every clause of `group` on the stores the factory makes, as the group's own `every` does.
pub async fn every_group<F: Factory>(group: Group, factory: &F) -> Run
where
    F::Opened: Ledger + Beside + Courier + Followers + Operator,
{
    match group {
        Group::Ledger => ledger::every(factory).await,
        Group::Carried => ledger::carried::every(factory).await,
        Group::Counted => ledger::counted::every(factory).await,
        Group::Turns => ledger::turns::every(factory).await,
        Group::Beside => beside::every(factory).await,
        Group::Courier => courier::every(factory).await,
        Group::Followers => followers::every(factory).await,
        Group::Operator => operator::every(factory).await,
    }
}
