// SPDX-License-Identifier: Apache-2.0
//! The harness that ends a process in the middle of a commit: durability, an acknowledged step
//! surviving the end of the process that wrote it (§9, clause 2).
//!
//! A store's tests give the harness, through [`Ends`], a way to start a child process on a place
//! and to end it with a signal it cannot catch; the child runs [`child`] on a handle it opens
//! there, and says each [`Word`] as a line, which the store's tests read back through
//! [`Word::parse`]. The harness waits for the child to begin a step, ends it after a counted
//! spin, and then checks the place: the store's own check of its data, every acknowledged step
//! there, nothing half-written, the whole feed as committed. How many kills, how long the spin,
//! and how many kills must fall inside a step are a [`Harness`], set by each store from what it
//! measures.
//!
//! Two cases must fail on every store that keeps what it commits, so that what the harness reads
//! after a kill is known to find a fault where a kill falls inside it: a child that says a step
//! was acknowledged before it commits it ([`Acknowledges::BeforeTheCommit`]), and the store
//! opened with its journal switched off, which is the store's own setting. Each child holds
//! itself inside its fault until it is ended, and is ended there, so each case breaks at its
//! first kill on any machine; neither says where the drawn kills of a run that must hold land in
//! a step. A store that lacks durability is not run on it.

mod ending;

use std::convert::Infallible;

pub use crate::said::{Acknowledges, Word};

use kernel::shape::ledger::Space;
use store::{By, Error, Ledger};

use crate::calls::{commit, read};
use crate::fixture::{carrying, head_after, party, space, workload as plain};
use crate::{Broken, Factory, Ran, Run, judge};

/// How many steps a child commits at most before it ends by itself, which is then broken.
const LONGEST: u64 = 1_000_000;

/// The step, counted from the child's opening, that a child acknowledging before the commit
/// acknowledges and never commits, after the steps before it committed and acknowledged as a
/// store must.
const EARLY: u64 = 4;

/// Names what each step of a child commits, which a store's kill tests state for the child and for
/// the harness alike: a store that builds the reads of what a step carries says so here, and is
/// never asked, so that one that stops answering them breaks its run and does not fall back.
///
/// # Examples
///
/// ```
/// use munus_store_suite::kills::Workload;
///
/// assert_ne!(Workload::Plain, Workload::Carrying);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workload {
    /// Its entries, its facts and what it adds to a measure, and nothing it carries beside them.
    Plain,
    /// The same, and one item served to a seat's head, work under one hold, and one new fact keyed
    /// at one region that counts in one group, each read back after every kill.
    Carrying,
}

/// Holds the numbers of one run of the harness, which each store sets from what it measures, and
/// the workload its children commit.
///
/// # Examples
///
/// ```
/// use munus_store_suite::kills::{Harness, Workload};
///
/// let workload = Workload::Plain;
/// let harness = Harness { kills: 100, per_place: 50, spins: 20_000, inside: 50, seed: 7, workload };
/// assert_eq!(harness.kills, 100);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harness {
    /// How many times a child is ended.
    pub kills: u64,
    /// How many kills each new place takes before the next.
    pub per_place: u64,
    /// The most spins between a child beginning a step and its end; each kill spins a number
    /// drawn up to it.
    pub spins: u64,
    /// The least number of kills that must fall inside a step, after its child began it and
    /// before it was acknowledged; refused at 0. Half the kills is what the aim of the store's
    /// own first harness gave.
    pub inside: u64,
    /// The seed of the draws: which step a kill waits for, and how long it spins.
    pub seed: u64,
    /// What each step of a child commits, and so what is read after each kill.
    pub workload: Workload,
}

/// Holds how the kills of a run fell, as far as the run went: how many were made, how many fell
/// inside a step, how many spun from the child's start, and after how many the store held a step
/// that landed and was never acknowledged. A store sets its harness's `inside` from it.
///
/// # Examples
///
/// ```
/// use munus_store_suite::kills::Tally;
///
/// assert_eq!(Tally::default().kills, 0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// How many kills were made and checked.
    pub kills: u64,
    /// How many fell inside a step, after its child began it and before it was acknowledged.
    pub inside: u64,
    /// How many spun from the child's start, without waiting for a word.
    pub at_start: u64,
    /// After how many the store held a step that landed and was never acknowledged.
    pub landed_unacknowledged: u64,
    /// After how many what the steps carried was read and judged: every kill of a run of
    /// [`Workload::Carrying`], and none of one of [`Workload::Plain`].
    pub carried: u64,
}

/// Holds what a child said after it was told to end, and whether the signal ended it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// Each word it said that was not yet read, in order; what is no word is left out.
    pub said: Vec<Word>,
    /// Whether the signal ended it, and not its own end.
    pub killed: bool,
}

/// Names a child process the harness started, which says words and can be ended.
pub trait Child {
    /// Returns the next word the child says, or none once its output has ended.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when what it says cannot be read.
    fn said(&mut self) -> impl Future<Output = Result<Option<Word>, Error>> + Send;

    /// Spins `spins` times, ends the process with a signal it cannot catch, reads the rest of
    /// what it said, and waits for it and, where a server outlives it, for the server to end what
    /// it sent, so that nothing of it lands once this returns.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the process cannot be ended or waited for.
    fn end(self, spins: u64) -> impl Future<Output = Result<Ended, Error>> + Send;
}

/// Names how a store's tests start a child process on a place and check what the place holds,
/// beside the [`Factory`] that opens handles on it.
pub trait Ends: Factory {
    /// A child process started on a place.
    type Child: Child + Send;

    /// Starts a child process that opens a handle on the store at `place` and runs [`child`] on
    /// it, saying each word as a line.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the process cannot be started.
    fn start(
        &self,
        place: &Self::Place,
        acknowledges: Acknowledges,
    ) -> impl Future<Output = Result<Self::Child, Error>> + Send;

    /// Runs the store's own check that what it holds at `place` is whole, such as a database's
    /// check of its pages; a store with nothing more to check answers that it is.
    ///
    /// # Errors
    ///
    /// [`Error::Unreadable`] when what it holds is not whole.
    fn sound(&self, place: &Self::Place) -> impl Future<Output = Result<(), Error>> + Send;
}

/// Commits steps of `workload` in the space `a` from the one after the store's last, saying each
/// word as `say` writes it, until the process is ended; returns only where the child stopped, having
/// said why, or after more steps than any run commits.
///
/// Each step is acknowledged after its commit answered. A child that acknowledges before the
/// commit does so for its first three steps too; the fourth it acknowledges and never commits,
/// says that it holds there, and waits, committing nothing more, until it is ended.
///
/// # Errors
///
/// What the store answered in place of a read or a landed commit, in words, after the child
/// said that it stopped.
pub async fn child<L: Ledger>(
    store: &L,
    workload: Workload,
    acknowledges: Acknowledges,
    mut say: impl FnMut(Word),
) -> Result<(), String> {
    let stopped = |why: String, say: &mut dyn FnMut(Word)| {
        say(Word::Stopped(why.clone()));
        why
    };
    let s = space("a");
    let (opened, era) = match opening(store, &s).await {
        Ok(opened) => opened,
        Err(why) => return Err(stopped(why, &mut say)),
    };
    say(Word::Opened(opened));
    for k in opened + 1..=opened + LONGEST {
        let step = match workload {
            Workload::Plain => plain(&s, era, k),
            Workload::Carrying => carrying(&s, era, k),
        };
        say(Word::Begun(k));
        if acknowledges == Acknowledges::BeforeTheCommit && k == opened + EARLY {
            say(Word::Acknowledged(k));
            say(Word::Held(k));
            // It waits to be ended: nothing wakes a future that never resolves.
            match std::future::pending::<Infallible>().await {}
        }
        if let Err(why) = judge::landed(&commit(store, step).await, head_after(k)) {
            return Err(stopped(why, &mut say));
        }
        say(Word::Acknowledged(k));
    }
    Ok(())
}

/// Returns the workload step the store holds whole in `s`, and its era.
async fn opening<L: Ledger>(store: &L, s: &Space) -> Result<(u64, store::Era), String> {
    let found = read(store, s, By::Party(party())).await?;
    Ok((judge::step_whole(&found)?, found.era))
}

/// Names the one clause of the harness, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::kills::Clause;
///
/// assert_eq!(Clause::ALL.len(), 1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`acknowledged_steps_outlive_the_end_of_their_process`].
    AcknowledgedStepsOutliveTheEndOfTheirProcess,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[Self::AcknowledgedStepsOutliveTheEndOfTheirProcess];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AcknowledgedStepsOutliveTheEndOfTheirProcess => {
                "acknowledged_steps_outlive_the_end_of_their_process"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::AcknowledgedStepsOutliveTheEndOfTheirProcess => {
                "a process ended in the middle of a commit leaves every acknowledged step and \
                 nothing half-written, and the store's own check passes (§9, clause 2)"
            }
        }
    }
}

/// Holds that a process ended in the middle of a commit leaves every acknowledged step and
/// nothing half-written, and the store's own check passes (§9, clause 2).
///
/// A child is started on a place and ended, as many times as the harness says, a new place
/// taking over after each run of kills on one: most kills wait for the child to begin a step
/// drawn from its first forty and spin a drawn count; one in eight spins from its start, so that
/// it may fall while the store opens and recovers. A child that says it holds itself inside a
/// step is ended there; one that acknowledges before the commit is ended, at every kill, once it
/// has acknowledged the step it never commits and said that it holds there, and a word in place
/// of that, or the end of its output, is broken. After each kill the child must have been
/// ended by the signal, said its words in order and not stopped; the store's own check passes;
/// on a new handle the store holds a whole workload step, no fewer than the last acknowledged or
/// the last that landed and no more than the last begun, its whole feed as committed, its last
/// entries by their ids and nothing of the step after; and, for a carrying workload, exactly what
/// the steps up to that one carried: an item served for each, in order, the work of the last, and
/// a hold begun at the region for each. Enough kills must fall inside a step. It
/// is not run on a store that lacks durability, and a harness that asks no kill inside a step is
/// broken.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn acknowledged_steps_outlive_the_end_of_their_process<F: Ends>(
    factory: &F,
    harness: &Harness,
    acknowledges: Acknowledges,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + store::Followers,
{
    tallied(factory, harness, acknowledges).await.0
}

/// Runs the harness's one clause, as [`acknowledged_steps_outlive_the_end_of_their_process`]
/// does, and returns with how it went the tally of how its kills fell.
pub async fn tallied<F: Ends>(
    factory: &F,
    harness: &Harness,
    acknowledges: Acknowledges,
) -> (Result<Ran, Broken>, Tally)
where
    F::Opened: Ledger + store::Followers,
{
    let clause = Clause::AcknowledgedStepsOutliveTheEndOfTheirProcess;
    let mut tally = Tally::default();
    let found = ending::ended(factory, harness, acknowledges, &mut tally).await;
    (
        crate::ran::judged(clause.name(), clause.holds(), found),
        tally,
    )
}

/// Runs the harness's one clause on the stores the factory makes, with children that say a step
/// is acknowledged as `acknowledges` says: [`Acknowledges::AfterTheCommit`] for the run that must
/// hold, [`Acknowledges::BeforeTheCommit`] for the case that must fail.
pub async fn every<F: Ends>(factory: &F, harness: &Harness, acknowledges: Acknowledges) -> Run
where
    F::Opened: Ledger + store::Followers,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        let held = match clause {
            Clause::AcknowledgedStepsOutliveTheEndOfTheirProcess => {
                acknowledged_steps_outlive_the_end_of_their_process(factory, harness, acknowledges)
                    .await
            }
        };
        ran.push(clause.name(), held);
    }
    ran
}
