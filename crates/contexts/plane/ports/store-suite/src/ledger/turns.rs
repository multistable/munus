// SPDX-License-Identifier: Apache-2.0
//! The clauses of the turns (§4.6, §10): what a step and a pull keep of a turn, its reads by each
//! of its three keys, the pull's keep over the turn it read, the bound on a turn's numbers, and all
//! of it across the operator's calls; and what rests on what was read beside the ledger, a step's
//! turn over the turn it read, and a signal's value kept and rested on by its bytes.
//!
//! They are a group of their own, run by [`every`] and called by name, so that a store that has
//! not built the turns yet is not run on them by its call of the step's group. What a turn is
//! found by, a store is told: these clauses hold that it keeps it, and nothing of the rule.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `kept` | what steps and pulls keep, read by each key; a turn named twice; a pull over the turn it read; the bound |
//! | `across` | the turns across an export and an import, and across a restore |
//! | `over` | a step's turn over the turn it read; a signal's value kept and rested on as read, and one stating a due time kept only where its fact has not moved; several kept at once |

mod across;
mod kept;
mod over;

pub use across::{
    a_restore_keeps_the_turns_as_its_backup_held_them, an_export_and_an_import_keep_the_turns,
};
pub use kept::{
    a_number_past_a_store_s_integer_in_a_turn_is_refused_whole,
    a_pull_keeps_its_turn_only_over_the_turn_it_read,
    a_turn_named_twice_in_one_step_is_kept_at_its_last,
    the_turns_steps_and_pulls_keep_read_back_by_each_key,
};
pub use over::{
    a_step_s_turn_lands_only_over_the_turn_it_read,
    a_value_is_kept_and_rested_on_only_as_it_was_read,
    a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved,
    several_values_kept_at_once_each_stand_apart,
};

use kernel::shape::ledger::{Generation, Id, Name, Revision, Space};
use store::{Beside, Fetched, Keep, Ledger, Operator, Turn, TurnBy, TurnOver, Turns};

use crate::factory::answered;
use crate::{Broken, Factory, Ran, Run};

/// Names each clause of the turns, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::ledger::turns::Clause;
///
/// assert_eq!(
///     Clause::AnExportAndAnImportKeepTheTurns.name(),
///     "an_export_and_an_import_keep_the_turns"
/// );
/// assert_eq!(Clause::ALL.len(), 10);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`the_turns_steps_and_pulls_keep_read_back_by_each_key`].
    TheTurnsStepsAndPullsKeepReadBackByEachKey,
    /// [`a_turn_named_twice_in_one_step_is_kept_at_its_last`].
    ATurnNamedTwiceInOneStepIsKeptAtItsLast,
    /// [`a_pull_keeps_its_turn_only_over_the_turn_it_read`].
    APullKeepsItsTurnOnlyOverTheTurnItRead,
    /// [`a_number_past_a_store_s_integer_in_a_turn_is_refused_whole`].
    ANumberPastAStoreSIntegerInATurnIsRefusedWhole,
    /// [`an_export_and_an_import_keep_the_turns`].
    AnExportAndAnImportKeepTheTurns,
    /// [`a_restore_keeps_the_turns_as_its_backup_held_them`].
    ARestoreKeepsTheTurnsAsItsBackupHeldThem,
    /// [`a_step_s_turn_lands_only_over_the_turn_it_read`].
    AStepSTurnLandsOnlyOverTheTurnItRead,
    /// [`a_value_is_kept_and_rested_on_only_as_it_was_read`].
    AValueIsKeptAndRestedOnOnlyAsItWasRead,
    /// [`a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved`].
    AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved,
    /// [`several_values_kept_at_once_each_stand_apart`].
    SeveralValuesKeptAtOnceEachStandApart,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::TheTurnsStepsAndPullsKeepReadBackByEachKey,
        Self::ATurnNamedTwiceInOneStepIsKeptAtItsLast,
        Self::APullKeepsItsTurnOnlyOverTheTurnItRead,
        Self::ANumberPastAStoreSIntegerInATurnIsRefusedWhole,
        Self::AnExportAndAnImportKeepTheTurns,
        Self::ARestoreKeepsTheTurnsAsItsBackupHeldThem,
        Self::AStepSTurnLandsOnlyOverTheTurnItRead,
        Self::AValueIsKeptAndRestedOnOnlyAsItWasRead,
        Self::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved,
        Self::SeveralValuesKeptAtOnceEachStandApart,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TheTurnsStepsAndPullsKeepReadBackByEachKey => {
                "the_turns_steps_and_pulls_keep_read_back_by_each_key"
            }
            Self::ATurnNamedTwiceInOneStepIsKeptAtItsLast => {
                "a_turn_named_twice_in_one_step_is_kept_at_its_last"
            }
            Self::APullKeepsItsTurnOnlyOverTheTurnItRead => {
                "a_pull_keeps_its_turn_only_over_the_turn_it_read"
            }
            Self::ANumberPastAStoreSIntegerInATurnIsRefusedWhole => {
                "a_number_past_a_store_s_integer_in_a_turn_is_refused_whole"
            }
            Self::AnExportAndAnImportKeepTheTurns => "an_export_and_an_import_keep_the_turns",
            Self::ARestoreKeepsTheTurnsAsItsBackupHeldThem => {
                "a_restore_keeps_the_turns_as_its_backup_held_them"
            }
            Self::AStepSTurnLandsOnlyOverTheTurnItRead => {
                "a_step_s_turn_lands_only_over_the_turn_it_read"
            }
            Self::AValueIsKeptAndRestedOnOnlyAsItWasRead => {
                "a_value_is_kept_and_rested_on_only_as_it_was_read"
            }
            Self::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved => {
                "a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved"
            }
            Self::SeveralValuesKeptAtOnceEachStandApart => {
                "several_values_kept_at_once_each_stand_apart"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::TheTurnsStepsAndPullsKeepReadBackByEachKey => {
                "the turns a step and a pull keep read back by their own key, by a task each \
                 fetched in the order of the revisions their pulls saw, and by the registration \
                 of those open, each space apart; a refused step keeps none, and a pull moves no \
                 head (§4.6)"
            }
            Self::ATurnNamedTwiceInOneStepIsKeptAtItsLast => {
                "a turn a step names twice is kept at its last, each task it fetched twice at its \
                 first place (§4.6)"
            }
            Self::APullKeepsItsTurnOnlyOverTheTurnItRead => {
                "a pull's turn is kept only where the turn under its key is still the one read, \
                 or none was read and none stands; a turn a step or another pull moved since is \
                 not written (§1.3, §4.6)"
            }
            Self::ANumberPastAStoreSIntegerInATurnIsRefusedWhole => {
                "a step or a pull whose turn names an incarnation or a revision not below 2^63 is \
                 refused whole as `too_large`, before a moved head, and so is a read by such a key"
            }
            Self::AnExportAndAnImportKeepTheTurns => {
                "the turns read back alike after an export and an import, by each key, and a pull \
                 after it keeps over what was imported"
            }
            Self::ARestoreKeepsTheTurnsAsItsBackupHeldThem => {
                "a restore puts back the turns as the backup held them, and nothing a step or a \
                 pull kept after it"
            }
            Self::AStepSTurnLandsOnlyOverTheTurnItRead => {
                "a step's turn lands only where the turn under its key is still the one read, or \
                 none stands where none was read, and a moved head is found first (§4.6, §10)"
            }
            Self::AValueIsKeptAndRestedOnOnlyAsItWasRead => {
                "a signal's last value is kept over the value read only while it stands, and a \
                 step resting on a value by its bytes lands only while it stands (§1.3)"
            }
            Self::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved => {
                "a value kept over the value read that states a due time is kept, and moves its \
                 fact's due time, only where no step moved the fact after the place it was decided \
                 at; else nothing is written (§1.3, §3.2)"
            }
            Self::SeveralValuesKeptAtOnceEachStandApart => {
                "several values kept at once are each kept over the value read, or not, as one \
                 kept alone is, whatever becomes of the rest (§1.3)"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of the turns on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Operator,
{
    // jscpd:ignore-end
    match clause {
        Clause::TheTurnsStepsAndPullsKeepReadBackByEachKey => {
            the_turns_steps_and_pulls_keep_read_back_by_each_key(factory).await
        }
        Clause::ATurnNamedTwiceInOneStepIsKeptAtItsLast => {
            a_turn_named_twice_in_one_step_is_kept_at_its_last(factory).await
        }
        Clause::APullKeepsItsTurnOnlyOverTheTurnItRead => {
            a_pull_keeps_its_turn_only_over_the_turn_it_read(factory).await
        }
        Clause::ANumberPastAStoreSIntegerInATurnIsRefusedWhole => {
            a_number_past_a_store_s_integer_in_a_turn_is_refused_whole(factory).await
        }
        Clause::AnExportAndAnImportKeepTheTurns => {
            an_export_and_an_import_keep_the_turns(factory).await
        }
        Clause::ARestoreKeepsTheTurnsAsItsBackupHeldThem => {
            a_restore_keeps_the_turns_as_its_backup_held_them(factory).await
        }
        Clause::AStepSTurnLandsOnlyOverTheTurnItRead => {
            a_step_s_turn_lands_only_over_the_turn_it_read(factory).await
        }
        Clause::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved => {
            a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved(factory).await
        }
        Clause::SeveralValuesKeptAtOnceEachStandApart => {
            several_values_kept_at_once_each_stand_apart(factory).await
        }
        Clause::AValueIsKeptAndRestedOnOnlyAsItWasRead => {
            a_value_is_kept_and_rested_on_only_as_it_was_read(factory).await
        }
    }
}

// jscpd:ignore-start: every group runs each of its clauses into one run in the same words
/// Runs every clause of the turns, in the order of [`Clause::ALL`], on the stores the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside + Operator,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}
// jscpd:ignore-end

/// Returns a turn of the registration `registration` at the incarnation 1, named `name`, open,
/// which fetched each task of `fetched` at its revision, and whose bytes are `written`.
fn turn((registration, name): (&str, &str), fetched: &[(&str, u64)], written: &str) -> Turn {
    Turn {
        registration: Id(registration.to_owned()),
        incarnation: Generation(1),
        name: Name(name.to_owned()),
        open: true,
        fetched: fetched
            .iter()
            .map(|(task, revision)| Fetched {
                task: Id((*task).to_owned()),
                revision: Revision(*revision),
            })
            .collect(),
        written: written.as_bytes().to_vec(),
    }
}

/// Returns `turn` as it is once it has ended: not open.
fn ended(turn: Turn) -> Turn {
    Turn {
        open: false,
        ..turn
    }
}

/// Returns `turn` as a step writes it, over the turn `read` stood under its key, or none.
fn written_over(turn: Turn, read: Option<&Turn>) -> TurnOver {
    TurnOver {
        turn,
        read: read.map(|read| read.written.clone()),
    }
}

/// Returns the key of the turn `name` of `registration` at the incarnation 1.
fn key(registration: &str, name: &str) -> TurnBy {
    TurnBy::Key(
        Id(registration.to_owned()),
        Generation(1),
        Name(name.to_owned()),
    )
}

/// Returns what a read of the turns gave, or what the store answered in place of it.
async fn read<L: Ledger>(store: &L, space: &Space, by: TurnBy) -> Result<Turns, String> {
    answered("turns", store.turns(space, by).await)
}

/// Returns what a pull's keep of `kept` over `read` gave, or what the store answered in place of
/// it.
async fn pulled<B: Beside>(
    store: &B,
    space: &Space,
    kept: &Turn,
    read: Option<&Turn>,
) -> Result<Keep, String> {
    let read = read.map(|turn| turn.written.as_slice());
    answered("pull", store.pull(space, kept.clone(), read).await)
}
