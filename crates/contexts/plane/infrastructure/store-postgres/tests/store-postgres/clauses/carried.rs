// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of what a step carries on a real Postgres, a test of
//! its own, named as its clause, that runs it alone by its member through the suite's
//! `carried::run`, so that each is timed alone. That every member has its test here, in that one
//! form, is held by `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::ledger::carried::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("carried.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("carried{}", place.unwrap())
}

/// What the steps of a space serve to a seat's head reads back, every item in the order served, at
/// the head read, and a refused step serves nothing (§4.6).
///
/// Scenario: the storage suite's clause `what_a_step_serves_reads_back_in_order_at_each_seat`, of
/// its group of what a step carries, run alone by its member through `carried::run` on places that
/// are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_a_step_serves_reads_back_in_order_at_each_seat() {
    let factory = Schemas::named(word(Clause::WhatAStepServesReadsBackInOrderAtEachSeat));

    let ran = runtime().block_on(carried::run(
        Clause::WhatAStepServesReadsBackInOrderAtEachSeat,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The last work under a hold reads back, its step moves the hold's due time to the work's and is
/// the hold's last move, and a refused step keeps no work (§3.2).
///
/// Scenario: the storage suite's clause
/// `the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time`, of its group of what a step
/// carries, run alone by its member through `carried::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time() {
    let factory = Schemas::named(word(
        Clause::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime,
    ));

    let ran = runtime().block_on(carried::run(
        Clause::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The facts ever keyed at exactly a region are counted each once, whatever they are keyed by
/// later, and a region inside another counts apart (§3.3, rule 3).
///
/// Scenario: the storage suite's clause `the_facts_ever_keyed_at_a_region_are_counted_each_once`,
/// of its group of what a step carries, run alone by its member through `carried::run` on places
/// that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_facts_ever_keyed_at_a_region_are_counted_each_once() {
    let factory = Schemas::named(word(Clause::TheFactsEverKeyedAtARegionAreCountedEachOnce));

    let ran = runtime().block_on(carried::run(
        Clause::TheFactsEverKeyedAtARegionAreCountedEachOnce,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step whose work names a time not below 2^63 is refused whole as `too_large`, before a moved
/// head, and keeps nothing, and so is a read by an interval past it.
///
/// Scenario: the storage suite's clause
/// `a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole`, of its group of what
/// a step carries, run alone by its member through `carried::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole() {
    let factory = Schemas::named(word(
        Clause::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole,
    ));

    let ran = runtime().block_on(carried::run(
        Clause::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What steps served, the work under each hold and the holds begun at each region read back alike
/// after an export and an import.
///
/// Scenario: the storage suite's clause `an_export_and_an_import_keep_what_steps_carried`, of its
/// group of what a step carries, run alone by its member through `carried::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_and_an_import_keep_what_steps_carried() {
    let factory = Schemas::named(word(Clause::AnExportAndAnImportKeepWhatStepsCarried));

    let ran = runtime().block_on(carried::run(
        Clause::AnExportAndAnImportKeepWhatStepsCarried,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A restore puts back what steps served, the work under each hold and the holds begun at each
/// region as the backup held them, and nothing after it.
///
/// Scenario: the storage suite's clause `a_restore_keeps_what_steps_carried_up_to_its_backup`, of
/// its group of what a step carries, run alone by its member through `carried::run` on places that
/// are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_keeps_what_steps_carried_up_to_its_backup() {
    let factory = Schemas::named(word(Clause::ARestoreKeepsWhatStepsCarriedUpToItsBackup));

    let ran = runtime().block_on(carried::run(
        Clause::ARestoreKeepsWhatStepsCarriedUpToItsBackup,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The entries one step holds under one author and id land as one act's, read back by the id in
/// their order, and no later step adds to them (§9, clause 3; P7, §11).
///
/// Scenario: the storage suite's clause
/// `one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one`, of its group
/// of what a step carries, run alone by its member through `carried::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one() {
    let factory = Schemas::named(word(
        Clause::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne,
    ));

    let ran = runtime().block_on(carried::run(
        Clause::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The content kept apart with an entry reads back by its place, byte for byte, at the head read; a
/// place that holds no entry, or one of another generation, reads none, in each space apart; and a
/// place past 2^63 is refused as `too_large` (§1.2).
///
/// Scenario: the storage suite's clause `the_content_kept_with_an_entry_reads_back_by_its_place`,
/// of its group of what a step carries, run alone by its member through `carried::run` on places
/// that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_content_kept_with_an_entry_reads_back_by_its_place() {
    let factory = Schemas::named(word(Clause::TheContentKeptWithAnEntryReadsBackByItsPlace));

    let ran = runtime().block_on(carried::run(
        Clause::TheContentKeptWithAnEntryReadsBackByItsPlace,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
