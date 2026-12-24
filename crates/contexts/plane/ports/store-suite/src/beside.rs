// SPDX-License-Identifier: Apache-2.0
//! The clauses of what takes no revision: a signal's last value, a refusal's count and the
//! refusals read back by code, the last time the plane could admit anything for a space, and the
//! commit that rests on a signal (§1.3; §9, clause 7); and the bound on the numbers a step and a
//! signal name.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `signals` | a signal's last value, no revision for it, the commit that rests on one |
//! | `counts` | refusals counted and read, the last time the plane could admit, writers at once |
//! | `bound` | a number past what a store's integer holds, for a step and for a signal |
//!
//! How a signal's value moves a fact's due time is held by the courier's clauses, not here.

mod bound;
mod counts;
mod signals;

pub use bound::a_number_past_a_store_s_integer_is_refused_whole;
pub use counts::{
    a_refusal_is_counted_and_takes_no_revision,
    refusals_and_signals_from_writers_at_once_are_each_kept,
    the_last_time_the_plane_could_admit_is_kept_beside_the_ledger,
    the_refusals_of_a_space_are_read_back_by_code,
};
pub use signals::{
    a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged,
    a_signal_keeps_its_last_value, a_signal_takes_no_revision,
};

use kernel::shape::ledger::{Bookmark, Space, Time};
use store::{Beside, Era, Guard, Kept, Ledger, Step};

use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, next, step};
use crate::{Broken, Factory, Ran, Run, judge};

/// Names each clause of what takes no revision, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::beside::Clause;
///
/// assert_eq!(Clause::ASignalTakesNoRevision.name(), "a_signal_takes_no_revision");
/// assert_eq!(Clause::ALL.len(), 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`a_signal_keeps_its_last_value`].
    ASignalKeepsItsLastValue,
    /// [`a_signal_takes_no_revision`].
    ASignalTakesNoRevision,
    /// [`a_refusal_is_counted_and_takes_no_revision`].
    ARefusalIsCountedAndTakesNoRevision,
    /// [`a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged`].
    ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged,
    /// [`the_last_time_the_plane_could_admit_is_kept_beside_the_ledger`].
    TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger,
    /// [`refusals_and_signals_from_writers_at_once_are_each_kept`].
    RefusalsAndSignalsFromWritersAtOnceAreEachKept,
    /// [`a_number_past_a_store_s_integer_is_refused_whole`].
    ANumberPastAStoreSIntegerIsRefusedWhole,
    /// [`the_refusals_of_a_space_are_read_back_by_code`].
    TheRefusalsOfASpaceAreReadBackByCode,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::ASignalKeepsItsLastValue,
        Self::ASignalTakesNoRevision,
        Self::ARefusalIsCountedAndTakesNoRevision,
        Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged,
        Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger,
        Self::RefusalsAndSignalsFromWritersAtOnceAreEachKept,
        Self::ANumberPastAStoreSIntegerIsRefusedWhole,
        Self::TheRefusalsOfASpaceAreReadBackByCode,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ASignalKeepsItsLastValue => "a_signal_keeps_its_last_value",
            Self::ASignalTakesNoRevision => "a_signal_takes_no_revision",
            Self::ARefusalIsCountedAndTakesNoRevision => {
                "a_refusal_is_counted_and_takes_no_revision"
            }
            Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
                "a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged"
            }
            Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
                "the_last_time_the_plane_could_admit_is_kept_beside_the_ledger"
            }
            Self::RefusalsAndSignalsFromWritersAtOnceAreEachKept => {
                "refusals_and_signals_from_writers_at_once_are_each_kept"
            }
            Self::ANumberPastAStoreSIntegerIsRefusedWhole => {
                "a_number_past_a_store_s_integer_is_refused_whole"
            }
            Self::TheRefusalsOfASpaceAreReadBackByCode => {
                "the_refusals_of_a_space_are_read_back_by_code"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::ASignalKeepsItsLastValue => {
                "a signal's last value is kept in place of the one before, whatever its time, for \
                 each signal, each thing it names and each space (§1.3)"
            }
            Self::ASignalTakesNoRevision => "a signal takes no revision (§1.3; §9, clause 7)",
            Self::ARefusalIsCountedAndTakesNoRevision => {
                "a refusal is counted by its code, its rule and its author, the principal and the \
                 seat it named, and takes no revision (§9, clause 7)"
            }
            Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
                "a commit that rests on a signal lands only while the value it was read at is the \
                 last, and names each signal that changed, in the order of its guards (§1.3)"
            }
            Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
                "the last time the plane could admit anything for a space is kept in place of the \
                 one before, whatever its time, and takes no revision"
            }
            Self::RefusalsAndSignalsFromWritersAtOnceAreEachKept => {
                "refusals counted and signals kept by several writers at once are each kept, none \
                 lost and none counted twice"
            }
            Self::ANumberPastAStoreSIntegerIsRefusedWhole => {
                "a step or a signal that names a generation, a revision, a time or an era not \
                 below 2^63 is refused whole as `too_large`, before a stale era or a moved head, \
                 and writes nothing, and one just below it is kept"
            }
            Self::TheRefusalsOfASpaceAreReadBackByCode => {
                "the refusals a space counted are read back by code, each code's counts by every \
                 rule and author summed, in the order of the codes' bytes, and the read writes \
                 nothing (§9, clause 7)"
            }
        }
    }

    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of what takes no revision on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    match clause {
        Clause::ASignalKeepsItsLastValue => a_signal_keeps_its_last_value(factory).await,
        Clause::ASignalTakesNoRevision => a_signal_takes_no_revision(factory).await,
        Clause::ARefusalIsCountedAndTakesNoRevision => {
            a_refusal_is_counted_and_takes_no_revision(factory).await
        }
        Clause::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
            a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged(factory).await
        }
        Clause::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
            the_last_time_the_plane_could_admit_is_kept_beside_the_ledger(factory).await
        }
        Clause::RefusalsAndSignalsFromWritersAtOnceAreEachKept => {
            refusals_and_signals_from_writers_at_once_are_each_kept(factory).await
        }
        Clause::ANumberPastAStoreSIntegerIsRefusedWhole => {
            a_number_past_a_store_s_integer_is_refused_whole(factory).await
        }
        Clause::TheRefusalsOfASpaceAreReadBackByCode => {
            the_refusals_of_a_space_are_read_back_by_code(factory).await
        }
    }
}

/// Runs every clause of what takes no revision, in the order of [`Clause::ALL`], on the stores
/// the factory makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns a signal's value, which came at `at` and next falls due at `due`.
fn value(at: u64, said: &str, due: Option<u64>) -> Kept {
    Kept {
        at: Time(at),
        value: said.as_bytes().to_vec(),
        due: due.map(Time),
    }
}

/// Returns a step of one entry on a head, resting on the signals given.
fn resting(s: &Space, era: Era, on: Bookmark, name: &str, signals: Vec<Guard>) -> Step {
    let made = vec![entry(next(on), 1, &author("p"), name, name.as_bytes())];
    let mut one = step(s, era, on, made, Vec::new());
    one.signals = signals;
    one
}

/// Returns a new place and a handle on it, with the space `a` and the store's era, after one
/// step has landed there at revision 1.
async fn begun<F: Factory>(factory: &F) -> Result<(F::Place, F::Opened, Space, Era), String>
where
    F::Opened: Ledger,
{
    let (place, store, home, era) = opened(factory).await?;
    let first = resting(&home, era, EMPTY, "one", Vec::new());
    judge::landed(&commit(&store, first).await, at(1, 1))?;
    Ok((place, store, home, era))
}
