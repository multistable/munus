// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of what counts on a real Postgres, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `counted::run`, so
//! that each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::ledger::counted::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("counted.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("counted{}", place.unwrap())
}

/// What a fact's last step states it counts in is what it counts in, in each group, each measure
/// and each space apart, and a refused step changes nothing of it (§1.4).
///
/// Scenario: the storage suite's clause
/// `a_fact_counts_in_each_group_it_states_until_its_next_step`, of its group of what counts, run
/// alone by its member through `counted::run` on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_fact_counts_in_each_group_it_states_until_its_next_step() {
    let factory = Schemas::named(word(Clause::AFactCountsInEachGroupItStatesUntilItsNextStep));

    let ran = runtime().block_on(counted::run(
        Clause::AFactCountsInEachGroupItStatesUntilItsNextStep,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A fact that states one id twice in one group counts it from the later of the two times it
/// states, whichever it states first (§1.4).
///
/// Scenario: the storage suite's clause
/// `a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later`, of its group of what
/// counts, run alone by its member through `counted::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later() {
    let factory = Schemas::named(word(
        Clause::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater,
    ));

    let ran = runtime().block_on(counted::run(
        Clause::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An id counts once whatever facts count it, until the last of them stops, and a fact left out
/// leaves the others that count the same id (§1.4, §6.7).
///
/// Scenario: the storage suite's clause `an_id_counts_once_and_a_fact_is_left_out_by_its_own_id`,
/// of its group of what counts, run alone by its member through `counted::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_id_counts_once_and_a_fact_is_left_out_by_its_own_id() {
    let factory = Schemas::named(word(Clause::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId));

    let ran = runtime().block_on(counted::run(
        Clause::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A fact counts where the window given holds, at the time read, when it began to count, and always
/// where none is given (§1.4).
///
/// Scenario: the storage suite's clause `a_window_holds_what_began_to_count_inside_it`, of its
/// group of what counts, run alone by its member through `counted::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_window_holds_what_began_to_count_inside_it() {
    let factory = Schemas::named(word(Clause::AWindowHoldsWhatBeganToCountInsideIt));

    let ran = runtime().block_on(counted::run(
        Clause::AWindowHoldsWhatBeganToCountInsideIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step whose fact began to count at a time not below 2^63 is refused whole as `too_large`,
/// before a moved head, and so is a read at such a time or in such a window.
///
/// Scenario: the storage suite's clause
/// `a_number_past_a_store_s_integer_in_what_counts_is_refused_whole`, of its group of what counts,
/// run alone by its member through `counted::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_number_past_a_store_s_integer_in_what_counts_is_refused_whole() {
    let factory = Schemas::named(word(
        Clause::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole,
    ));

    let ran = runtime().block_on(counted::run(
        Clause::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What each fact counts in reads back alike after an export and an import, and a step after it
/// moves it.
///
/// Scenario: the storage suite's clause `an_export_and_an_import_keep_what_counts`, of its group of
/// what counts, run alone by its member through `counted::run` on places that are each a schema of
/// a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_export_and_an_import_keep_what_counts() {
    let factory = Schemas::named(word(Clause::AnExportAndAnImportKeepWhatCounts));

    let ran = runtime().block_on(counted::run(
        Clause::AnExportAndAnImportKeepWhatCounts,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A restore puts back what each fact counted in as the backup held it, and nothing after it.
///
/// Scenario: the storage suite's clause `a_restore_keeps_what_counted_at_its_backup`, of its group
/// of what counts, run alone by its member through `counted::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_restore_keeps_what_counted_at_its_backup() {
    let factory = Schemas::named(word(Clause::ARestoreKeepsWhatCountedAtItsBackup));

    let ran = runtime().block_on(counted::run(
        Clause::ARestoreKeepsWhatCountedAtItsBackup,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
