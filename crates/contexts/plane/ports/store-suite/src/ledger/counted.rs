// SPDX-License-Identifier: Apache-2.0
//! The clauses of a measure over live facts (§1.4): what a fact states it counts in, the ids
//! counted once, a fact left out, the window, and all of it across the operator's calls.
//!
//! They are a group of their own, run by [`every`] and called by name, so that a store that has
//! not built the read yet is not run on them by its call of the step's group. Which facts count,
//! and in what, a store is told: these clauses hold that it keeps it, and nothing of the rule.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `stated` | what a fact states, one id stated twice, the ids counted once, and a fact left out |
//! | `window` | the window, and a number past what a store's integer holds |
//! | `across` | what counts, across an export and an import, and across a restore |

mod across;
mod stated;
mod window;

pub use across::{
    a_restore_keeps_what_counted_at_its_backup, an_export_and_an_import_keep_what_counts,
};
pub use stated::{
    a_fact_counts_in_each_group_it_states_until_its_next_step,
    a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later,
    an_id_counts_once_and_a_fact_is_left_out_by_its_own_id,
};
pub use window::{
    a_number_past_a_store_s_integer_in_what_counts_is_refused_whole,
    a_window_holds_what_began_to_count_inside_it,
};

use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Name, Space, Time, Window};
use kernel::shape::parties::Party;
use store::{Counted, Counts, Era, Fact, Keys, Ledger, Operator, Step};

use crate::factory::answered;
use crate::fixture::{at, author, entry, fact, id, seat, step};
use crate::{Broken, Factory, Ran, Run};

/// Names each clause of a measure over live facts, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::ledger::counted::Clause;
///
/// assert_eq!(
///     Clause::AnExportAndAnImportKeepWhatCounts.name(),
///     "an_export_and_an_import_keep_what_counts"
/// );
/// assert_eq!(Clause::ALL.len(), 7);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`a_fact_counts_in_each_group_it_states_until_its_next_step`].
    AFactCountsInEachGroupItStatesUntilItsNextStep,
    /// [`a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later`].
    AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater,
    /// [`an_id_counts_once_and_a_fact_is_left_out_by_its_own_id`].
    AnIdCountsOnceAndAFactIsLeftOutByItsOwnId,
    /// [`a_window_holds_what_began_to_count_inside_it`].
    AWindowHoldsWhatBeganToCountInsideIt,
    /// [`a_number_past_a_store_s_integer_in_what_counts_is_refused_whole`].
    ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole,
    /// [`an_export_and_an_import_keep_what_counts`].
    AnExportAndAnImportKeepWhatCounts,
    /// [`a_restore_keeps_what_counted_at_its_backup`].
    ARestoreKeepsWhatCountedAtItsBackup,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::AFactCountsInEachGroupItStatesUntilItsNextStep,
        Self::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater,
        Self::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId,
        Self::AWindowHoldsWhatBeganToCountInsideIt,
        Self::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole,
        Self::AnExportAndAnImportKeepWhatCounts,
        Self::ARestoreKeepsWhatCountedAtItsBackup,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AFactCountsInEachGroupItStatesUntilItsNextStep => {
                "a_fact_counts_in_each_group_it_states_until_its_next_step"
            }
            Self::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater => {
                "a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later"
            }
            Self::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId => {
                "an_id_counts_once_and_a_fact_is_left_out_by_its_own_id"
            }
            Self::AWindowHoldsWhatBeganToCountInsideIt => {
                "a_window_holds_what_began_to_count_inside_it"
            }
            Self::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole => {
                "a_number_past_a_store_s_integer_in_what_counts_is_refused_whole"
            }
            Self::AnExportAndAnImportKeepWhatCounts => "an_export_and_an_import_keep_what_counts",
            Self::ARestoreKeepsWhatCountedAtItsBackup => {
                "a_restore_keeps_what_counted_at_its_backup"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::AFactCountsInEachGroupItStatesUntilItsNextStep => {
                "what a fact's last step states it counts in is what it counts in, in each \
                 group, each measure and each space apart, and a refused step changes nothing \
                 of it (§1.4)"
            }
            Self::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater => {
                "a fact that states one id twice in one group counts it from the later of the two \
                 times it states, whichever it states first (§1.4)"
            }
            Self::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId => {
                "an id counts once whatever facts count it, until the last of them stops, and a \
                 fact left out leaves the others that count the same id (§1.4, §6.7)"
            }
            Self::AWindowHoldsWhatBeganToCountInsideIt => {
                "a fact counts where the window given holds, at the time read, when it began to \
                 count, and always where none is given (§1.4)"
            }
            Self::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole => {
                "a step whose fact began to count at a time not below 2^63 is refused whole as \
                 `too_large`, before a moved head, and so is a read at such a time or in such a \
                 window"
            }
            Self::AnExportAndAnImportKeepWhatCounts => {
                "what each fact counts in reads back alike after an export and an import, and a \
                 step after it moves it"
            }
            Self::ARestoreKeepsWhatCountedAtItsBackup => {
                "a restore puts back what each fact counted in as the backup held it, and \
                 nothing after it"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of a measure over live facts on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    // jscpd:ignore-end
    match clause {
        Clause::AFactCountsInEachGroupItStatesUntilItsNextStep => {
            a_fact_counts_in_each_group_it_states_until_its_next_step(factory).await
        }
        Clause::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater => {
            a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later(factory).await
        }
        Clause::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId => {
            an_id_counts_once_and_a_fact_is_left_out_by_its_own_id(factory).await
        }
        Clause::AWindowHoldsWhatBeganToCountInsideIt => {
            a_window_holds_what_began_to_count_inside_it(factory).await
        }
        Clause::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole => {
            a_number_past_a_store_s_integer_in_what_counts_is_refused_whole(factory).await
        }
        Clause::AnExportAndAnImportKeepWhatCounts => {
            an_export_and_an_import_keep_what_counts(factory).await
        }
        Clause::ARestoreKeepsWhatCountedAtItsBackup => {
            a_restore_keeps_what_counted_at_its_backup(factory).await
        }
    }
}

/// Runs every clause of a measure over live facts, in the order of [`Clause::ALL`], on the stores
/// the factory makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Operator,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns the measure of the given name.
fn measure(name: &str) -> Measure {
    Measure {
        name: Name(name.to_owned()),
    }
}

/// Returns the group of the seat at a point.
fn of(point: &str) -> Vec<Grouped> {
    vec![Grouped::Party(Party::Seat(seat(point)))]
}

/// Returns what a fact counts in: a measure, the group of a seat, the id counted once and since
/// when.
fn counts(name: &str, point: &str, once: &str, since: u64) -> Counts {
    Counts {
        measure: measure(name),
        group: of(point),
        once: id(once),
        since: Time(since),
    }
}

/// Returns a fact that counts in what is given.
fn counting(name: &str, each: Vec<Counts>) -> Fact {
    let keys = Keys {
        counts: each,
        ..Keys::default()
    };
    fact(name, name.as_bytes(), keys)
}

/// Returns a step of one entry on a head, writing the facts given.
fn writing(s: &Space, era: Era, on: Bookmark, name: &str, facts: Vec<Fact>) -> Step {
    let made = vec![entry(
        at(1, on.revision.0 + 1),
        1,
        &author("p"),
        name,
        name.as_bytes(),
    )];
    step(s, era, on, made, facts)
}

/// Names one read of a group: the measure, the point of its seat, the window, the time, and the
/// fact left out.
type Asked<'a> = (&'a str, &'a str, Option<Window>, u64, Option<&'a str>);

/// Returns what one read of a group counted, or what the store answered in place of it.
async fn counted<L: Ledger>(
    store: &L,
    space: &Space,
    (name, point, window, now, without): Asked<'_>,
) -> Result<Counted, String> {
    let without: Option<Id> = without.map(id);
    let group = (&measure(name), of(point));
    let read = store.counted(
        space,
        (group.0, &group.1),
        window,
        Time(now),
        without.as_ref(),
    );
    answered("counted", read.await)
}
