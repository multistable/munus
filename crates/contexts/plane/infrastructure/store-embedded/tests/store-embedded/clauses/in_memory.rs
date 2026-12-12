// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of a step on the store in memory, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `ledger::run`, so that
//! each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::ledger::{self, Clause};

use super::word;
use crate::factory::{Places, drive};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("in_memory.rs");

/// Each space has one ledger, and nothing is ordered across two (§1.1; §9, clause 1).
///
/// Scenario: the storage suite's clause `spaces_are_ordered_apart`, of its group of a step, run
/// alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn spaces_are_ordered_apart() {
    let factory = Places::named(word(Clause::SpacesAreOrderedApart));

    let ran = drive(ledger::run(Clause::SpacesAreOrderedApart, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Each entry takes the next revision, from 1, and an entry that leaves a gap or repeats a revision
/// is refused (§1.1).
///
/// Scenario: the storage suite's clause `revisions_are_contiguous_from_one`, of its group of a
/// step, run alone by its member through `ledger::run` on places that are each a database in memory
/// whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn revisions_are_contiguous_from_one() {
    let factory = Places::named(word(Clause::RevisionsAreContiguousFromOne));

    let ran = drive(ledger::run(Clause::RevisionsAreContiguousFromOne, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step lands whole or not at all: a refused step writes none of its entries or facts and takes
/// no revision (§9, clauses 2 and 9).
///
/// Scenario: the storage suite's clause `a_step_lands_whole_or_not_at_all`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_step_lands_whole_or_not_at_all() {
    let factory = Places::named(word(Clause::AStepLandsWholeOrNotAtAll));

    let ran = drive(ledger::run(Clause::AStepLandsWholeOrNotAtAll, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A commit lands only on the head it expects, and gives the head as it is now where it moved.
///
/// Scenario: the storage suite's clause `a_commit_on_a_moved_head_is_refused`, of its group of a
/// step, run alone by its member through `ledger::run` on places that are each a database in memory
/// whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_commit_on_a_moved_head_is_refused() {
    let factory = Places::named(word(Clause::ACommitOnAMovedHeadIsRefused));

    let ran = drive(ledger::run(Clause::ACommitOnAMovedHeadIsRefused, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step of an era not the store's is refused, the one after it and the one before.
///
/// Scenario: the storage suite's clause `a_step_of_another_era_is_refused`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_step_of_another_era_is_refused() {
    let factory = Places::named(word(Clause::AStepOfAnotherEraIsRefused));

    let ran = drive(ledger::run(Clause::AStepOfAnotherEraIsRefused, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A commit checks the era, then the head, then the step: no entry, an entry out of order, a time
/// behind, an id recorded, each check over the whole step.
///
/// Scenario: the storage suite's clause `the_commit_checks_in_the_port_s_order`, of its group of a
/// step, run alone by its member through `ledger::run` on places that are each a database in memory
/// whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_commit_checks_in_the_port_s_order() {
    let factory = Places::named(word(Clause::TheCommitChecksInThePortSOrder));

    let ran = drive(ledger::run(
        Clause::TheCommitChecksInThePortSOrder,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Of writers that race on one head exactly one lands, and each other is told where the head moved
/// (§9, clause 2).
///
/// Scenario: the storage suite's clause `racing_connections_one_lands`, of its group of a step, run
/// alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn racing_connections_one_lands() {
    let factory = Places::named(word(Clause::RacingConnectionsOneLands));

    let ran = drive(ledger::run(Clause::RacingConnectionsOneLands, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Writers that retry on a moved head land each step once, at contiguous revisions (§9, clause 2).
///
/// Scenario: the storage suite's clause `retrying_writers_are_serialised`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn retrying_writers_are_serialised() {
    let factory = Places::named(word(Clause::RetryingWritersAreSerialised));

    let ran = drive(ledger::run(Clause::RetryingWritersAreSerialised, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// No reader sees part of a step: its facts and its entries appear with the head at its end (§9,
/// clause 2).
///
/// Scenario: the storage suite's clause `no_reader_sees_part_of_a_step`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn no_reader_sees_part_of_a_step() {
    let factory = Places::named(word(Clause::NoReaderSeesPartOfAStep));

    let ran = drive(ledger::run(Clause::NoReaderSeesPartOfAStep, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Every read is at one revision: all it finds is of the head it gives.
///
/// Scenario: the storage suite's clause `a_reader_sees_one_revision_throughout`, of its group of a
/// step, run alone by its member through `ledger::run` on places that are each a database in memory
/// whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_reader_sees_one_revision_throughout() {
    let factory = Places::named(word(Clause::AReaderSeesOneRevisionThroughout));

    let ran = drive(ledger::run(
        Clause::AReaderSeesOneRevisionThroughout,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The store's time never runs back, and neither does an entry's time or its pair of generation and
/// revision (§1.1; P8, §11).
///
/// Scenario: the storage suite's clause `time_and_pairs_never_run_back`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn time_and_pairs_never_run_back() {
    let factory = Places::named(word(Clause::TimeAndPairsNeverRunBack));

    let ran = drive(ledger::run(Clause::TimeAndPairsNeverRunBack, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An author holds an id once, another author may hold it too, and a writer whose commit went
/// unanswered finds by the id what was recorded (§9, clause 3; P7, §11).
///
/// Scenario: the storage suite's clause `an_id_is_held_once_per_author`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_id_is_held_once_per_author() {
    let factory = Places::named(word(Clause::AnIdIsHeldOncePerAuthor));

    let ran = drive(ledger::run(Clause::AnIdIsHeldOncePerAuthor, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A step that makes a fact under an id that already names a fact of its space is refused,
/// writing nothing, one that moves the fact lands, and another space makes one under the same id
/// (§1.1; §9, clause 3).
///
/// Scenario: the storage suite's clause `a_fact_is_made_once_per_space`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_fact_is_made_once_per_space() {
    let factory = Places::named(word(Clause::AFactIsMadeOncePerSpace));

    let ran = drive(ledger::run(Clause::AFactIsMadeOncePerSpace, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An entry never changes, whatever is committed after it (§1.1).
///
/// Scenario: the storage suite's clause `an_entry_never_changes`, of its group of a step, run alone
/// by its member through `ledger::run` on places that are each a database in memory whose clock
/// runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_entry_never_changes() {
    let factory = Places::named(word(Clause::AnEntryNeverChanges));

    let ran = drive(ledger::run(Clause::AnEntryNeverChanges, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What the plane wrote of an entry or a fact reads back byte for byte, on every handle (§9, clause
/// 10).
///
/// Scenario: the storage suite's clause `entries_read_back_byte_for_byte`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn entries_read_back_byte_for_byte() {
    let factory = Places::named(word(Clause::EntriesReadBackByteForByte));

    let ran = drive(ledger::run(Clause::EntriesReadBackByteForByte, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An entry's content is kept apart, and the entry reads whole without it.
///
/// Scenario: the storage suite's clause `an_entry_reads_whole_without_its_content`, of its group of
/// a step, run alone by its member through `ledger::run` on places that are each a database in
/// memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_entry_reads_whole_without_its_content() {
    let factory = Places::named(word(Clause::AnEntryReadsWholeWithoutItsContent));

    let ran = drive(ledger::run(
        Clause::AnEntryReadsWholeWithoutItsContent,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Each entry reads back as committed, with its link to the entry before it, so a chain written
/// whole reads back whole.
///
/// Scenario: the storage suite's clause `the_chain_reads_back_whole`, of its group of a step, run
/// alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_chain_reads_back_whole() {
    let factory = Places::named(word(Clause::TheChainReadsBackWhole));

    let ran = drive(ledger::run(Clause::TheChainReadsBackWhole, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A commit acknowledged outlives the handle that made it, while its place stands (§9, clause 2).
///
/// Scenario: the storage suite's clause `acknowledged_commits_outlive_their_connection`, of its
/// group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn acknowledged_commits_outlive_their_connection() {
    let factory = Places::named(word(Clause::AcknowledgedCommitsOutliveTheirConnection));

    let ran = drive(ledger::run(
        Clause::AcknowledgedCommitsOutliveTheirConnection,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The store ends no fact by itself, one whose due time has passed included (§9, clause 10).
///
/// Scenario: the storage suite's clause `the_store_ends_no_fact_by_itself`, of its group of a step,
/// run alone by its member through `ledger::run` on places that are each a database in memory whose
/// clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_store_ends_no_fact_by_itself() {
    let factory = Places::named(word(Clause::TheStoreEndsNoFactByItself));

    let ran = drive(ledger::run(Clause::TheStoreEndsNoFactByItself, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A read by id answers a fact at its last state, or every entry under the id, and nothing for an
/// id under which nothing is written.
///
/// Scenario: the storage suite's clause `a_read_by_id_answers_the_fact_or_the_entries_under_it`, of
/// its group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_id_answers_the_fact_or_the_entries_under_it() {
    let factory = Places::named(word(Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt));

    let ran = drive(ledger::run(
        Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A read by party answers each fact whose envelope names the party, once.
///
/// Scenario: the storage suite's clause `a_read_by_party_answers_the_facts_that_name_it`, of its
/// group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_party_answers_the_facts_that_name_it() {
    let factory = Places::named(word(Clause::AReadByPartyAnswersTheFactsThatNameIt));

    let ran = drive(ledger::run(
        Clause::AReadByPartyAnswersTheFactsThatNameIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A read by the start of an id answers each fact whose id begins with it, once, in the order of
/// their ids.
///
/// Scenario: the storage suite's clause `a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it`, of its
/// group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it() {
    let factory = Places::named(word(
        Clause::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt,
    ));

    let ran = drive(ledger::run(
        Clause::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A read by region answers each fact one of whose regions overlaps it, as the kernel's `overlaps`
/// says, for every pair of a fixed set of seats, prefixes, intervals and every seat of a role, and
/// after each fact moves.
///
/// Scenario: the storage suite's clause `a_read_by_region_answers_the_facts_whose_regions_overlap`,
/// of its group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_region_answers_the_facts_whose_regions_overlap() {
    let factory = Places::named(word(
        Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap,
    ));

    let ran = drive(ledger::run(
        Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// An amount a step adds to one group of a measure reads back in the sum over every window that
/// holds the step's time and in none that does not, and not by another group or another measure
/// (§1.4).
///
/// Scenario: the storage suite's clause `an_amount_reads_back_in_every_window_that_holds_its_step`,
/// of its group of a step, run alone by its member through `ledger::run` on places that are each a
/// database in memory whose clock runs back on every read.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_amount_reads_back_in_every_window_that_holds_its_step() {
    let factory = Places::named(word(Clause::AnAmountReadsBackInEveryWindowThatHoldsItsStep));

    let ran = drive(ledger::run(
        Clause::AnAmountReadsBackInEveryWindowThatHoldsItsStep,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
