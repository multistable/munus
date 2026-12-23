// SPDX-License-Identifier: Apache-2.0
//! The clauses of the operator, which is no act: a backup at one revision, a restore that begins
//! an era and puts back what the backup holds, and an export and an import that keep revisions,
//! generations, heads and ids (§9, clause 4; §1.1).
//!
//! The bytes are the suite's own, kept in memory (`bytes`), and given back cut otherwise than
//! they were written, as well as as written. An import goes into a new place of the factory. The
//! clauses of a backup and a restore are not run on a store that lacks a backup; those of an
//! export and an import are run on every store, so that every store's era moves and a step of the
//! era before it is tried.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `restore` | a restore, a backup beside a writer, the order and time across a restore, a stale era, what the sink or the supply answers |
//! | `export` | an export and an import, the era after an import, an import refused, an export beside a writer |
//! | `kept` | what takes no revision across a restore and across an export and an import, a signal decided at a place a restore lost |
//! | `anchored` | a lost place restored into a new one, past the anchor's highest revision issued |
//! | `read` | a backup read without its restore, the counts of made ids it brings, and the entries a restore would lose |
//!
//! What a store holds, as the clauses read it, includes the sum of the workload's measure and,
//! from `covered`, a read by overlap of each kind of region.

pub(crate) mod bytes;
mod copies;

use bytes::Kept;
use copies::{Taken, taken_beside_a_writer};
pub(crate) use copies::{backup, export, import, restore};
mod anchored;
mod covered;
mod export;
mod kept;
mod read;
mod restore;

pub use anchored::a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued;
pub use export::{
    after_an_import_a_step_of_any_other_era_is_refused,
    an_export_and_an_import_keep_revisions_generations_heads_and_ids,
    an_export_beside_a_writer_is_whole_at_the_heads_it_gives,
    an_import_into_a_ledger_or_at_a_stale_era_is_refused,
};
pub use kept::{
    a_restore_puts_back_what_takes_no_revision_but_never_a_count,
    a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time,
    an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back,
};
pub use read::{
    a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds,
    each_count_is_the_highest_made_id_of_its_kind,
    the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them,
};
pub use restore::{
    a_backup_is_at_one_revision_beside_a_writer,
    a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back,
    a_restore_puts_back_what_a_backup_holds_and_begins_its_era,
    after_a_restore_the_order_and_the_time_go_on_and_never_back,
    what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore,
};

use kernel::shape::ledger::{Space, Time, Window};
use store::{Beside, By, Capability, Courier, Era, Followers, Ledger, Operator, Store};

use crate::calls::{fed_whole, head, opened, read, steps};
use crate::factory::{answered, fresh};
use crate::fixture::{grouped, measure, party, space};
use crate::judge::Held;
use crate::{Broken, Factory, Ran, Run};

/// Names each clause of the operator, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::operator::Clause;
///
/// assert_eq!(Clause::ALL.len(), 16);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`a_restore_puts_back_what_a_backup_holds_and_begins_its_era`].
    ARestorePutsBackWhatABackupHoldsAndBeginsItsEra,
    /// [`a_backup_is_at_one_revision_beside_a_writer`].
    ABackupIsAtOneRevisionBesideAWriter,
    /// [`after_a_restore_the_order_and_the_time_go_on_and_never_back`].
    AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack,
    /// [`a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back`].
    ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack,
    /// [`what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore`].
    WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore,
    /// [`an_export_and_an_import_keep_revisions_generations_heads_and_ids`].
    AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds,
    /// [`after_an_import_a_step_of_any_other_era_is_refused`].
    AfterAnImportAStepOfAnyOtherEraIsRefused,
    /// [`an_import_into_a_ledger_or_at_a_stale_era_is_refused`].
    AnImportIntoALedgerOrAtAStaleEraIsRefused,
    /// [`an_export_beside_a_writer_is_whole_at_the_heads_it_gives`].
    AnExportBesideAWriterIsWholeAtTheHeadsItGives,
    /// [`a_restore_puts_back_what_takes_no_revision_but_never_a_count`].
    ARestorePutsBackWhatTakesNoRevisionButNeverACount,
    /// [`an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back`].
    AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack,
    /// [`a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time`].
    ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime,
    /// [`a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued`].
    ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued,
    /// [`a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds`].
    ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds,
    /// [`each_count_is_the_highest_made_id_of_its_kind`].
    EachCountIsTheHighestMadeIdOfItsKind,
    /// [`the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them`].
    TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra,
        Self::ABackupIsAtOneRevisionBesideAWriter,
        Self::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack,
        Self::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack,
        Self::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore,
        Self::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds,
        Self::AfterAnImportAStepOfAnyOtherEraIsRefused,
        Self::AnImportIntoALedgerOrAtAStaleEraIsRefused,
        Self::AnExportBesideAWriterIsWholeAtTheHeadsItGives,
        Self::ARestorePutsBackWhatTakesNoRevisionButNeverACount,
        Self::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack,
        Self::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime,
        Self::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued,
        Self::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds,
        Self::EachCountIsTheHighestMadeIdOfItsKind,
        Self::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra => {
                "a_restore_puts_back_what_a_backup_holds_and_begins_its_era"
            }
            Self::ABackupIsAtOneRevisionBesideAWriter => {
                "a_backup_is_at_one_revision_beside_a_writer"
            }
            Self::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack => {
                "after_a_restore_the_order_and_the_time_go_on_and_never_back"
            }
            Self::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack => {
                "a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back"
            }
            Self::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore => {
                "what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore"
            }
            Self::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds => {
                "an_export_and_an_import_keep_revisions_generations_heads_and_ids"
            }
            Self::AfterAnImportAStepOfAnyOtherEraIsRefused => {
                "after_an_import_a_step_of_any_other_era_is_refused"
            }
            Self::AnImportIntoALedgerOrAtAStaleEraIsRefused => {
                "an_import_into_a_ledger_or_at_a_stale_era_is_refused"
            }
            Self::AnExportBesideAWriterIsWholeAtTheHeadsItGives => {
                "an_export_beside_a_writer_is_whole_at_the_heads_it_gives"
            }
            Self::ARestorePutsBackWhatTakesNoRevisionButNeverACount => {
                "a_restore_puts_back_what_takes_no_revision_but_never_a_count"
            }
            Self::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack => {
                "an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back"
            }
            Self::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime => {
                "a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time"
            }
            Self::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued => {
                "a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued"
            }
            Self::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds => {
                "a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds"
            }
            Self::EachCountIsTheHighestMadeIdOfItsKind => {
                "each_count_is_the_highest_made_id_of_its_kind"
            }
            Self::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem => {
                "the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra => {
                "a restore puts back what the backup holds, each space at the head the backup \
                 gave, its ids with it, and begins the era it is given (§9, clause 4)"
            }
            Self::ABackupIsAtOneRevisionBesideAWriter => {
                "a backup taken beside a writer is of each space at one revision, the head it \
                 gives"
            }
            Self::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack => {
                "after a restore a step of the old era is refused, the revision goes on past \
                 every revision issued before it, and time and the pair never run back (§1.1; \
                 P8, §11)"
            }
            Self::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack => {
                "a restore of an era not after the store's is refused, and puts nothing back"
            }
            Self::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore => {
                "what a sink or a supply answers stops a backup or a restore, bytes that are no \
                 backup are unreadable, and a restore that fails puts nothing back"
            }
            Self::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds => {
                "an export and an import keep revisions, generations, heads, ids, times, keys \
                 and content, and the import begins the era it is given"
            }
            Self::AfterAnImportAStepOfAnyOtherEraIsRefused => {
                "after an import a step of any era but the one it began is refused, the era \
                 before it included"
            }
            Self::AnImportIntoALedgerOrAtAStaleEraIsRefused => {
                "an import is refused into a store that holds a ledger, at an era not after its \
                 own, or from bytes that are no export, and a failed import leaves no ledger"
            }
            Self::AnExportBesideAWriterIsWholeAtTheHeadsItGives => {
                "an export taken beside a writer imports as a ledger that was: each space whole \
                 at the head the export gives"
            }
            Self::ARestorePutsBackWhatTakesNoRevisionButNeverACount => {
                "a restore puts back a signal's last value, the last time the plane could admit \
                 and a follower's cursor as the backup held them, and never takes a count of \
                 refusals back (§9, clauses 3 and 4)"
            }
            Self::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack => {
                "an export and an import carry a signal's last value, the last time the plane \
                 could admit and a follower's cursor, and never take a count of refusals back"
            }
            Self::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime => {
                "after a restore each fact falls due as the backup holds it, and a signal decided \
                 at a place the restore lost moves no due time"
            }
            Self::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued => {
                "a place lost after its backup and restored into a new one goes on at the next \
                 generation past the highest revision issued, which the plane keeps in its anchor \
                 (§1.1)"
            }
            Self::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds => {
                "a backup read without its restore gives the heads the backup gave and the store's \
                 time when it was taken, reads alike however its bytes are cut, refuses bytes \
                 that are no backup, and changes nothing in the store"
            }
            Self::EachCountIsTheHighestMadeIdOfItsKind => {
                "each count a backup's read gives is the highest id the plane made of its kind in its \
                 space, never how many such ids there are (§9, clause 3)"
            }
            Self::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem => {
                "the entries a space holds past a revision are counted as a restore of a backup at \
                 that head would lose them: every entry past it, all of them past revision 0, and \
                 none in a space that holds none"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of the operator on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
// jscpd:ignore-end
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Followers + Courier + Operator,
{
    match clause {
        Clause::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra => {
            a_restore_puts_back_what_a_backup_holds_and_begins_its_era(factory).await
        }
        Clause::ABackupIsAtOneRevisionBesideAWriter => {
            a_backup_is_at_one_revision_beside_a_writer(factory).await
        }
        Clause::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack => {
            after_a_restore_the_order_and_the_time_go_on_and_never_back(factory).await
        }
        Clause::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack => {
            a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back(factory)
                .await
        }
        Clause::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore => {
            what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore(factory).await
        }
        Clause::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds => {
            an_export_and_an_import_keep_revisions_generations_heads_and_ids(factory).await
        }
        Clause::AfterAnImportAStepOfAnyOtherEraIsRefused => {
            after_an_import_a_step_of_any_other_era_is_refused(factory).await
        }
        Clause::AnImportIntoALedgerOrAtAStaleEraIsRefused => {
            an_import_into_a_ledger_or_at_a_stale_era_is_refused(factory).await
        }
        Clause::AnExportBesideAWriterIsWholeAtTheHeadsItGives => {
            an_export_beside_a_writer_is_whole_at_the_heads_it_gives(factory).await
        }
        Clause::ARestorePutsBackWhatTakesNoRevisionButNeverACount => {
            a_restore_puts_back_what_takes_no_revision_but_never_a_count(factory).await
        }
        Clause::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack => {
            an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back(
                factory,
            )
            .await
        }
        Clause::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime => {
            a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time(factory).await
        }
        Clause::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued => {
            a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued(factory)
                .await
        }
        Clause::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds => {
            a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds(factory).await
        }
        Clause::EachCountIsTheHighestMadeIdOfItsKind => {
            each_count_is_the_highest_made_id_of_its_kind(factory).await
        }
        Clause::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem => {
            the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them(factory)
                .await
        }
    }
}

/// Runs every clause of the operator, in the order of [`Clause::ALL`], on the stores the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside + Followers + Courier + Operator,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns the era after the one given.
pub(crate) const fn after(era: Era) -> Era {
    Era(era.0.wrapping_add(1))
}

/// Returns what a store holds, with another era.
fn at_era(held: &Held, era: Era) -> Held {
    Held {
        era,
        spaces: held.spaces.clone(),
    }
}

/// Returns a new place and a handle on it, with the space `a` and the store's era; or none where
/// the store lacks a backup, which is asked before any call of the port.
pub(crate) async fn backed<F: Factory>(
    factory: &F,
) -> Result<Option<(F::Place, F::Opened, Space, Era)>, String>
where
    F::Opened: Ledger,
{
    let (place, store) = fresh(factory).await?;
    if store.lacks().contains(&Capability::Backup) {
        return Ok(None);
    }
    let home = space("a");
    let era = head(&store, &home).await?.era;
    Ok(Some((place, store, home, era)))
}

/// The time `holding` sums the workload's measure at, after every entry a clause writes.
const SUMMED_AT: Time = Time(1_000);

/// Returns what a store holds of the spaces named, as its reads give it: its era, and each
/// space's head, whole feed, the facts a read by the workload's party finds, by their ids, and
/// the sum of what the workload appended to its measure, over a window that holds every step.
async fn holding<S: Ledger + Followers>(store: &S, names: &[&str]) -> Result<Held, String> {
    let mut held = Held {
        era: head(store, &space("a")).await?.era,
        spaces: Vec::new(),
    };
    let ever = Window::Fixed {
        from: Time(0),
        to: SUMMED_AT,
    };
    for name in names {
        let s = space(name);
        let at = head(store, &s).await?.head;
        let fed = fed_whole(store, &s, 100).await?;
        let mut facts = read(store, &s, By::Party(party())).await?.rows;
        facts.sort_by(|one, other| one.id.cmp(&other.id));
        let summed = store.sum(&s, &measure(), &grouped(), ever, SUMMED_AT).await;
        let sum = answered("sum", summed)?.sum();
        held.spaces.push((s, at, fed, facts, sum));
    }
    Ok(held)
}

/// Returns a new place holding workload steps 1 to `last` in `a`, a handle on it, and the
/// store's era; or none where the store lacks a backup.
async fn backed_after<F: Factory>(
    factory: &F,
    last: u64,
) -> Result<Option<(F::Place, F::Opened, Space, Era)>, String>
where
    F::Opened: Ledger,
{
    let Some((place, store, a, era)) = backed(factory).await? else {
        return Ok(None);
    };
    steps(&store, &a, era, 1, last).await?;
    Ok(Some((place, store, a, era)))
}

/// Returns a new place holding workload steps 1 and 2 in `a`, a handle on it, the store's era,
/// and its export.
async fn exported<F: Factory>(
    factory: &F,
) -> Result<(F::Place, F::Opened, Space, Era, Kept), String>
where
    F::Opened: Ledger + Operator,
{
    let (place, from, a, era) = opened(factory).await?;
    steps(&from, &a, era, 1, 2).await?;
    let mut kept = Kept::default();
    export(&from, &mut kept).await?;
    Ok((place, from, a, era, kept))
}
