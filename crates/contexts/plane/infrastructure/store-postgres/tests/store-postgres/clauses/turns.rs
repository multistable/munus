// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of the turns on a real Postgres, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `turns::run`, so that
//! each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::ledger::turns::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("turns.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("turns{}", place.unwrap())
}

/// The turns a step and a pull keep read back by their own key, by a task each fetched in the order
/// of the revisions their pulls saw, and by the registration of those open, each space apart; a
/// refused step keeps none, and a pull moves no head (§4.6).
///
/// Scenario: the storage suite's clause `the_turns_steps_and_pulls_keep_read_back_by_each_key`, of
/// its group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_turns_steps_and_pulls_keep_read_back_by_each_key() {
    let factory = Schemas::named(word(Clause::TheTurnsStepsAndPullsKeepReadBackByEachKey));

    let ran = runtime().block_on(turns::run(
        Clause::TheTurnsStepsAndPullsKeepReadBackByEachKey,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A turn a step names twice is kept at its last, each task it fetched twice at its first place
/// (§4.6).
///
/// Scenario: the storage suite's clause `a_turn_named_twice_in_one_step_is_kept_at_its_last`, of its
/// group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_turn_named_twice_in_one_step_is_kept_at_its_last() {
    let factory = Schemas::named(word(Clause::ATurnNamedTwiceInOneStepIsKeptAtItsLast));

    let ran = runtime().block_on(turns::run(
        Clause::ATurnNamedTwiceInOneStepIsKeptAtItsLast,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A pull's turn is kept only where the turn under its key is still the one read, or none was read
/// and none stands; a turn a step or another pull moved since is not written (§1.3, §4.6).
///
/// Scenario: the storage suite's clause `a_pull_keeps_its_turn_only_over_the_turn_it_read`, of its
/// group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_pull_keeps_its_turn_only_over_the_turn_it_read() {
    let factory = Schemas::named(word(Clause::APullKeepsItsTurnOnlyOverTheTurnItRead));

    let ran = runtime().block_on(turns::run(
        Clause::APullKeepsItsTurnOnlyOverTheTurnItRead,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step or a pull whose turn names an incarnation or a revision not below 2^63 is refused whole
/// as `too_large`, before a moved head, and so is a read by such a key.
///
/// Scenario: the storage suite's clause
/// `a_number_past_a_store_s_integer_in_a_turn_is_refused_whole`, of its group of the turns, run
/// alone by its member through `turns::run` on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_number_past_a_store_s_integer_in_a_turn_is_refused_whole() {
    let factory = Schemas::named(word(Clause::ANumberPastAStoreSIntegerInATurnIsRefusedWhole));

    let ran = runtime().block_on(turns::run(
        Clause::ANumberPastAStoreSIntegerInATurnIsRefusedWhole,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The turns read back alike after an export and an import, by each key, and a pull after it keeps
/// over what was imported.
///
/// Scenario: the storage suite's clause `an_export_and_an_import_keep_the_turns`, of its group of
/// the turns, run alone by its member through `turns::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_and_an_import_keep_the_turns() {
    let factory = Schemas::named(word(Clause::AnExportAndAnImportKeepTheTurns));

    let ran = runtime().block_on(turns::run(
        Clause::AnExportAndAnImportKeepTheTurns,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A restore puts back the turns as the backup held them, and nothing a step or a pull kept after
/// it.
///
/// Scenario: the storage suite's clause `a_restore_keeps_the_turns_as_its_backup_held_them`, of its
/// group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_keeps_the_turns_as_its_backup_held_them() {
    let factory = Schemas::named(word(Clause::ARestoreKeepsTheTurnsAsItsBackupHeldThem));

    let ran = runtime().block_on(turns::run(
        Clause::ARestoreKeepsTheTurnsAsItsBackupHeldThem,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step's turn lands only where the turn under its key is still the one read, or none stands
/// where none was read, and a moved head is found first (§4.6, §10).
///
/// Scenario: the storage suite's clause `a_step_s_turn_lands_only_over_the_turn_it_read`, of its
/// group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_step_s_turn_lands_only_over_the_turn_it_read() {
    let factory = Schemas::named(word(Clause::AStepSTurnLandsOnlyOverTheTurnItRead));

    let ran = runtime().block_on(turns::run(
        Clause::AStepSTurnLandsOnlyOverTheTurnItRead,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A signal's last value is kept over the value read only while it stands, and a step resting on a
/// value by its bytes lands only while it stands (§1.3).
///
/// Scenario: the storage suite's clause `a_value_is_kept_and_rested_on_only_as_it_was_read`, of its
/// group of the turns, run alone by its member through `turns::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_value_is_kept_and_rested_on_only_as_it_was_read() {
    let factory = Schemas::named(word(Clause::AValueIsKeptAndRestedOnOnlyAsItWasRead));

    let ran = runtime().block_on(turns::run(
        Clause::AValueIsKeptAndRestedOnOnlyAsItWasRead,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A value kept over the value read that states a due time is kept, and moves its fact's due time,
/// only where no step moved the fact after the place it was decided at; else nothing is written
/// (§1.3, §3.2).
///
/// Scenario: the storage suite's clause
/// `a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved`, of its group of the
/// turns, run alone by its member through `turns::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved() {
    let factory = Schemas::named(word(
        Clause::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved,
    ));

    let ran = runtime().block_on(turns::run(
        Clause::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Several values kept at once are each kept over the value read, or not, as one kept alone is, whatever
/// becomes of the rest (§1.3).
///
/// Scenario: the storage suite's clause `several_values_kept_at_once_each_stand_apart`, of its group of
/// the turns, run alone by its member through `turns::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn several_values_kept_at_once_each_stand_apart() {
    let factory = Schemas::named(word(Clause::SeveralValuesKeptAtOnceEachStandApart));

    let ran = runtime().block_on(turns::run(
        Clause::SeveralValuesKeptAtOnceEachStandApart,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
