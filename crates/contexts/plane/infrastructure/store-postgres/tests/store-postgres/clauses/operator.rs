// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of the operator on a real Postgres, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `operator::run`, so
//! that each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::operator::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("operator.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("operator{}", place.unwrap())
}

/// A restore puts back what the backup holds, each space at the head the backup gave, its ids with
/// it, and begins the era it is given (§9, clause 4).
///
/// Scenario: the storage suite's clause
/// `a_restore_puts_back_what_a_backup_holds_and_begins_its_era`, of its group of the operator, run
/// alone by its member through `operator::run` on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_puts_back_what_a_backup_holds_and_begins_its_era() {
    let factory = Schemas::named(word(
        Clause::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A backup taken beside a writer is of each space at one revision, the head it gives.
///
/// Scenario: the storage suite's clause `a_backup_is_at_one_revision_beside_a_writer`, of its group
/// of the operator, run alone by its member through `operator::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_backup_is_at_one_revision_beside_a_writer() {
    let factory = Schemas::named(word(Clause::ABackupIsAtOneRevisionBesideAWriter));

    let ran = runtime().block_on(operator::run(
        Clause::ABackupIsAtOneRevisionBesideAWriter,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// After a restore a step of the old era is refused, the revision goes on past every revision
/// issued before it, and time and the pair never run back (§1.1; P8, §11).
///
/// Scenario: the storage suite's clause
/// `after_a_restore_the_order_and_the_time_go_on_and_never_back`, of its group of the operator, run
/// alone by its member through `operator::run` on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn after_a_restore_the_order_and_the_time_go_on_and_never_back() {
    let factory = Schemas::named(word(
        Clause::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A restore of an era not after the store's is refused, and puts nothing back.
///
/// Scenario: the storage suite's clause
/// `a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back`, of its group of
/// the operator, run alone by its member through `operator::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back() {
    let factory = Schemas::named(word(
        Clause::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What a sink or a supply answers stops a backup or a restore, bytes that are no backup are
/// unreadable, and a restore that fails puts nothing back.
///
/// Scenario: the storage suite's clause
/// `what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore`, of its group of the operator,
/// run alone by its member through `operator::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore() {
    let factory = Schemas::named(word(
        Clause::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An export and an import keep revisions, generations, heads, ids, times, keys and content, and
/// the import begins the era it is given.
///
/// Scenario: the storage suite's clause
/// `an_export_and_an_import_keep_revisions_generations_heads_and_ids`, of its group of the
/// operator, run alone by its member through `operator::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_and_an_import_keep_revisions_generations_heads_and_ids() {
    let factory = Schemas::named(word(
        Clause::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// After an import a step of any era but the one it began is refused, the era before it included.
///
/// Scenario: the storage suite's clause `after_an_import_a_step_of_any_other_era_is_refused`, of
/// its group of the operator, run alone by its member through `operator::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn after_an_import_a_step_of_any_other_era_is_refused() {
    let factory = Schemas::named(word(Clause::AfterAnImportAStepOfAnyOtherEraIsRefused));

    let ran = runtime().block_on(operator::run(
        Clause::AfterAnImportAStepOfAnyOtherEraIsRefused,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An import is refused into a store that holds a ledger, at an era not after its own, or from
/// bytes that are no export, and a failed import leaves no ledger.
///
/// Scenario: the storage suite's clause `an_import_into_a_ledger_or_at_a_stale_era_is_refused`, of
/// its group of the operator, run alone by its member through `operator::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_import_into_a_ledger_or_at_a_stale_era_is_refused() {
    let factory = Schemas::named(word(Clause::AnImportIntoALedgerOrAtAStaleEraIsRefused));

    let ran = runtime().block_on(operator::run(
        Clause::AnImportIntoALedgerOrAtAStaleEraIsRefused,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An export taken beside a writer imports as a ledger that was: each space whole at the head the
/// export gives.
///
/// Scenario: the storage suite's clause `an_export_beside_a_writer_is_whole_at_the_heads_it_gives`,
/// of its group of the operator, run alone by its member through `operator::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_beside_a_writer_is_whole_at_the_heads_it_gives() {
    let factory = Schemas::named(word(Clause::AnExportBesideAWriterIsWholeAtTheHeadsItGives));

    let ran = runtime().block_on(operator::run(
        Clause::AnExportBesideAWriterIsWholeAtTheHeadsItGives,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A restore puts back a signal's last value, the last time the plane could admit and a follower's
/// cursor as the backup held them, and never takes a count of refusals back (§9, clauses 3 and 4).
///
/// Scenario: the storage suite's clause
/// `a_restore_puts_back_what_takes_no_revision_but_never_a_count`, of its group of the operator,
/// run alone by its member through `operator::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_puts_back_what_takes_no_revision_but_never_a_count() {
    let factory = Schemas::named(word(
        Clause::ARestorePutsBackWhatTakesNoRevisionButNeverACount,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ARestorePutsBackWhatTakesNoRevisionButNeverACount,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An export and an import carry a signal's last value, the last time the plane could admit and a
/// follower's cursor, and never take a count of refusals back.
///
/// Scenario: the storage suite's clause
/// `an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back`, of its group
/// of the operator, run alone by its member through `operator::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back() {
    let factory = Schemas::named(word(
        Clause::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// After a restore each fact falls due as the backup holds it, and a signal decided at a place the
/// restore lost moves no due time.
///
/// Scenario: the storage suite's clause
/// `a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time`, of its group of the operator,
/// run alone by its member through `operator::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time() {
    let factory = Schemas::named(word(
        Clause::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A place lost after its backup and restored into a new one goes on at the next generation past
/// the highest revision issued, which the plane keeps in its anchor (§1.1).
///
/// Scenario: the storage suite's clause
/// `a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued`, of its group of
/// the operator, run alone by its member through `operator::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued() {
    let factory = Schemas::named(word(
        Clause::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A backup read without its restore gives the heads the backup gave and the store's time when it
/// was taken, reads alike however its bytes are cut, refuses bytes that are no backup, and changes
/// nothing in the store.
///
/// Scenario: the storage suite's clause
/// `a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds`, of its group of the
/// operator, run alone by its member through `operator::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds() {
    let factory = Schemas::named(word(
        Clause::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Each count a backup's read gives is the highest id the plane made of its kind in its space,
/// never how many such ids there are (§9, clause 3).
///
/// Scenario: the storage suite's clause `each_count_is_the_highest_made_id_of_its_kind`, of its
/// group of the operator, run alone by its member through `operator::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn each_count_is_the_highest_made_id_of_its_kind() {
    let factory = Schemas::named(word(Clause::EachCountIsTheHighestMadeIdOfItsKind));

    let ran = runtime().block_on(operator::run(
        Clause::EachCountIsTheHighestMadeIdOfItsKind,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The entries a space holds past a revision are counted as a restore of a backup at that head
/// would lose them: every entry past it, all of them past revision 0, and none in a space that
/// holds none.
///
/// Scenario: the storage suite's clause
/// `the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them`, of its group of
/// the operator, run alone by its member through `operator::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them() {
    let factory = Schemas::named(word(
        Clause::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem,
    ));

    let ran = runtime().block_on(operator::run(
        Clause::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
