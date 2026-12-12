// SPDX-License-Identifier: Apache-2.0
//! The clauses of a step: the reads by id, by party and by overlap of regions, the read of one
//! group of a measure over a window, the store's time and the one conditional commit (§1.1; §1.4;
//! §9, clauses 1, 2, 3 and 10).
//!
//! Each clause opens a place of its own. Those that need several writers at once are not run
//! on a store that lacks them; durability, an acknowledged step surviving the end of its
//! process, is held by the harness that ends the process, and no clause here needs it. A step of the workload carries what it
//! adds to a measure, and the clauses hold that by what can be read: such a step lands or is
//! refused whole, by its entries, its facts and the head, and what it adds is read back by the
//! read of one group over a window. What a step serves
//! to a seat's head, the work under a hold it is and the holds begun at a region are held by the
//! group of their own, [`carried`], which a store runs by name once it builds their reads.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `order` | the unit, the revisions, the whole step, the moved head, the era, the order of the checks |
//! | `writers` | writers that race and retry, and readers beside a writer |
//! | `ids` | time and the pair, the id, the fact made once, the entry that never changes |
//! | `kept` | bytes, content apart, the chain, a commit past its handle, no end by itself |
//! | `reads` | the reads by id, by party and by overlap of regions |
//! | `sums` | the read of one group of a measure over a window |
//! | [`carried`] | what a step carries beside its entries and facts, and the reads that give it back: a group of its own |
//! | [`counted`] | a measure over live facts: a group of its own |
//! | [`turns`] | the turns a step and a pull keep, and their reads by each key: a group of its own |

pub mod carried;
pub mod counted;
mod ids;
mod kept;
mod order;
mod reads;
mod sums;
pub mod turns;
mod writers;

pub use ids::{
    a_fact_is_made_once_per_space, an_entry_never_changes, an_id_is_held_once_per_author,
    time_and_pairs_never_run_back,
};
pub use kept::{
    acknowledged_commits_outlive_their_connection, an_entry_reads_whole_without_its_content,
    entries_read_back_byte_for_byte, the_chain_reads_back_whole, the_store_ends_no_fact_by_itself,
};
pub use order::{
    a_commit_on_a_moved_head_is_refused, a_step_lands_whole_or_not_at_all,
    a_step_of_another_era_is_refused, revisions_are_contiguous_from_one, spaces_are_ordered_apart,
    the_commit_checks_in_the_port_s_order,
};
pub use reads::{
    a_read_by_id_answers_the_fact_or_the_entries_under_it,
    a_read_by_party_answers_the_facts_that_name_it,
    a_read_by_region_answers_the_facts_whose_regions_overlap,
    a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it,
};
pub use sums::an_amount_reads_back_in_every_window_that_holds_its_step;
pub use writers::{
    a_reader_sees_one_revision_throughout, no_reader_sees_part_of_a_step,
    racing_connections_one_lands, retrying_writers_are_serialised,
};

use store::Ledger;

use crate::{Broken, Factory, Ran, Run};

/// Names each clause of a step, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::ledger::Clause;
///
/// assert_eq!(Clause::SpacesAreOrderedApart.name(), "spaces_are_ordered_apart");
/// assert_eq!(Clause::ALL.len(), 24);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`spaces_are_ordered_apart`].
    SpacesAreOrderedApart,
    /// [`revisions_are_contiguous_from_one`].
    RevisionsAreContiguousFromOne,
    /// [`a_step_lands_whole_or_not_at_all`].
    AStepLandsWholeOrNotAtAll,
    /// [`a_commit_on_a_moved_head_is_refused`].
    ACommitOnAMovedHeadIsRefused,
    /// [`a_step_of_another_era_is_refused`].
    AStepOfAnotherEraIsRefused,
    /// [`the_commit_checks_in_the_port_s_order`].
    TheCommitChecksInThePortSOrder,
    /// [`racing_connections_one_lands`].
    RacingConnectionsOneLands,
    /// [`retrying_writers_are_serialised`].
    RetryingWritersAreSerialised,
    /// [`no_reader_sees_part_of_a_step`].
    NoReaderSeesPartOfAStep,
    /// [`a_reader_sees_one_revision_throughout`].
    AReaderSeesOneRevisionThroughout,
    /// [`time_and_pairs_never_run_back`].
    TimeAndPairsNeverRunBack,
    /// [`an_id_is_held_once_per_author`].
    AnIdIsHeldOncePerAuthor,
    /// [`a_fact_is_made_once_per_space`].
    AFactIsMadeOncePerSpace,
    /// [`an_entry_never_changes`].
    AnEntryNeverChanges,
    /// [`entries_read_back_byte_for_byte`].
    EntriesReadBackByteForByte,
    /// [`an_entry_reads_whole_without_its_content`].
    AnEntryReadsWholeWithoutItsContent,
    /// [`the_chain_reads_back_whole`].
    TheChainReadsBackWhole,
    /// [`acknowledged_commits_outlive_their_connection`].
    AcknowledgedCommitsOutliveTheirConnection,
    /// [`the_store_ends_no_fact_by_itself`].
    TheStoreEndsNoFactByItself,
    /// [`a_read_by_id_answers_the_fact_or_the_entries_under_it`].
    AReadByIdAnswersTheFactOrTheEntriesUnderIt,
    /// [`a_read_by_party_answers_the_facts_that_name_it`].
    AReadByPartyAnswersTheFactsThatNameIt,
    /// [`a_read_by_region_answers_the_facts_whose_regions_overlap`].
    AReadByRegionAnswersTheFactsWhoseRegionsOverlap,
    /// [`a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it`].
    AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt,
    /// [`an_amount_reads_back_in_every_window_that_holds_its_step`].
    AnAmountReadsBackInEveryWindowThatHoldsItsStep,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::SpacesAreOrderedApart,
        Self::RevisionsAreContiguousFromOne,
        Self::AStepLandsWholeOrNotAtAll,
        Self::ACommitOnAMovedHeadIsRefused,
        Self::AStepOfAnotherEraIsRefused,
        Self::TheCommitChecksInThePortSOrder,
        Self::RacingConnectionsOneLands,
        Self::RetryingWritersAreSerialised,
        Self::NoReaderSeesPartOfAStep,
        Self::AReaderSeesOneRevisionThroughout,
        Self::TimeAndPairsNeverRunBack,
        Self::AnIdIsHeldOncePerAuthor,
        Self::AFactIsMadeOncePerSpace,
        Self::AnEntryNeverChanges,
        Self::EntriesReadBackByteForByte,
        Self::AnEntryReadsWholeWithoutItsContent,
        Self::TheChainReadsBackWhole,
        Self::AcknowledgedCommitsOutliveTheirConnection,
        Self::TheStoreEndsNoFactByItself,
        Self::AReadByIdAnswersTheFactOrTheEntriesUnderIt,
        Self::AReadByPartyAnswersTheFactsThatNameIt,
        Self::AReadByRegionAnswersTheFactsWhoseRegionsOverlap,
        Self::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt,
        Self::AnAmountReadsBackInEveryWindowThatHoldsItsStep,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SpacesAreOrderedApart => "spaces_are_ordered_apart",
            Self::RevisionsAreContiguousFromOne => "revisions_are_contiguous_from_one",
            Self::AStepLandsWholeOrNotAtAll => "a_step_lands_whole_or_not_at_all",
            Self::ACommitOnAMovedHeadIsRefused => "a_commit_on_a_moved_head_is_refused",
            Self::AStepOfAnotherEraIsRefused => "a_step_of_another_era_is_refused",
            Self::TheCommitChecksInThePortSOrder => "the_commit_checks_in_the_port_s_order",
            Self::RacingConnectionsOneLands => "racing_connections_one_lands",
            Self::RetryingWritersAreSerialised => "retrying_writers_are_serialised",
            Self::NoReaderSeesPartOfAStep => "no_reader_sees_part_of_a_step",
            Self::AReaderSeesOneRevisionThroughout => "a_reader_sees_one_revision_throughout",
            Self::TimeAndPairsNeverRunBack => "time_and_pairs_never_run_back",
            Self::AnIdIsHeldOncePerAuthor => "an_id_is_held_once_per_author",
            Self::AFactIsMadeOncePerSpace => "a_fact_is_made_once_per_space",
            Self::AnEntryNeverChanges => "an_entry_never_changes",
            Self::EntriesReadBackByteForByte => "entries_read_back_byte_for_byte",
            Self::AnEntryReadsWholeWithoutItsContent => "an_entry_reads_whole_without_its_content",
            Self::TheChainReadsBackWhole => "the_chain_reads_back_whole",
            Self::AcknowledgedCommitsOutliveTheirConnection => {
                "acknowledged_commits_outlive_their_connection"
            }
            Self::TheStoreEndsNoFactByItself => "the_store_ends_no_fact_by_itself",
            Self::AReadByIdAnswersTheFactOrTheEntriesUnderIt => {
                "a_read_by_id_answers_the_fact_or_the_entries_under_it"
            }
            Self::AReadByPartyAnswersTheFactsThatNameIt => {
                "a_read_by_party_answers_the_facts_that_name_it"
            }
            Self::AReadByRegionAnswersTheFactsWhoseRegionsOverlap => {
                "a_read_by_region_answers_the_facts_whose_regions_overlap"
            }
            Self::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt => {
                "a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it"
            }
            Self::AnAmountReadsBackInEveryWindowThatHoldsItsStep => {
                "an_amount_reads_back_in_every_window_that_holds_its_step"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each clause of the group, each its whole sentence, so the sentences read as one list"
    )]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::SpacesAreOrderedApart => {
                "each space has one ledger, and nothing is ordered across two (§1.1; §9, clause 1)"
            }
            Self::RevisionsAreContiguousFromOne => {
                "each entry takes the next revision, from 1, and an entry that leaves a gap or \
                 repeats a revision is refused (§1.1)"
            }
            Self::AStepLandsWholeOrNotAtAll => {
                "a step lands whole or not at all: a refused step writes none of its entries or \
                 facts and takes no revision (§9, clauses 2 and 9)"
            }
            Self::ACommitOnAMovedHeadIsRefused => {
                "a commit lands only on the head it expects, and gives the head as it is now where \
                 it moved"
            }
            Self::AStepOfAnotherEraIsRefused => {
                "a step of an era not the store's is refused, the one after it and the one before"
            }
            Self::TheCommitChecksInThePortSOrder => {
                "a commit checks the era, then the head, then the step: no entry, an entry out of \
                 order, a time behind, an id recorded, each check over the whole step"
            }
            Self::RacingConnectionsOneLands => {
                "of writers that race on one head exactly one lands, and each other is told where \
                 the head moved (§9, clause 2)"
            }
            Self::RetryingWritersAreSerialised => {
                "writers that retry on a moved head land each step once, at contiguous revisions \
                 (§9, clause 2)"
            }
            Self::NoReaderSeesPartOfAStep => {
                "no reader sees part of a step: its facts and its entries appear with the head at \
                 its end (§9, clause 2)"
            }
            Self::AReaderSeesOneRevisionThroughout => {
                "every read is at one revision: all it finds is of the head it gives"
            }
            Self::TimeAndPairsNeverRunBack => {
                "the store's time never runs back, and neither does an entry's time or its pair of \
                 generation and revision (§1.1; P8, §11)"
            }
            Self::AnIdIsHeldOncePerAuthor => {
                "an author holds an id once, another author may hold it too, and a writer whose \
                 commit went unanswered finds by the id what was recorded (§9, clause 3; P7, §11)"
            }
            Self::AFactIsMadeOncePerSpace => {
                "a step that makes a fact under an id that already names a fact of its space is \
                 refused, writing nothing, one that moves the fact lands, and another space makes \
                 one under the same id (§1.1; §9, clause 3)"
            }
            Self::AnEntryNeverChanges => {
                "an entry never changes, whatever is committed after it (§1.1)"
            }
            Self::EntriesReadBackByteForByte => {
                "what the plane wrote of an entry or a fact reads back byte for byte, on every \
                 handle (§9, clause 10)"
            }
            Self::AnEntryReadsWholeWithoutItsContent => {
                "an entry's content is kept apart, and the entry reads whole without it"
            }
            Self::TheChainReadsBackWhole => {
                "each entry reads back as committed, with its link to the entry before it, so a \
                 chain written whole reads back whole"
            }
            Self::AcknowledgedCommitsOutliveTheirConnection => {
                "a commit acknowledged outlives the handle that made it, while its place stands \
                 (§9, clause 2)"
            }
            Self::TheStoreEndsNoFactByItself => {
                "the store ends no fact by itself, one whose due time has passed included (§9, \
                 clause 10)"
            }
            Self::AReadByIdAnswersTheFactOrTheEntriesUnderIt => {
                "a read by id answers a fact at its last state, or every entry under the id, and \
                 nothing for an id under which nothing is written"
            }
            Self::AReadByPartyAnswersTheFactsThatNameIt => {
                "a read by party answers each fact whose envelope names the party, once"
            }
            Self::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt => {
                "a read by the start of an id answers each fact whose id begins with it, once, in \
                 the order of their ids"
            }
            Self::AReadByRegionAnswersTheFactsWhoseRegionsOverlap => {
                "a read by region answers each fact one of whose regions overlaps it, as the \
                 kernel's `overlaps` says, for every pair of a fixed set of seats, prefixes, \
                 intervals and every seat of a role, and after each fact moves"
            }
            Self::AnAmountReadsBackInEveryWindowThatHoldsItsStep => {
                "an amount a step adds to one group of a measure reads back in the sum over every \
                 window that holds the step's time and in none that does not, and not by another \
                 group or another measure (§1.4)"
            }
        }
    }

    /// Returns how the clause went, from what its body found.
    pub(crate) fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of a step on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    match clause {
        Clause::SpacesAreOrderedApart => spaces_are_ordered_apart(factory).await,
        Clause::RevisionsAreContiguousFromOne => revisions_are_contiguous_from_one(factory).await,
        Clause::AStepLandsWholeOrNotAtAll => a_step_lands_whole_or_not_at_all(factory).await,
        Clause::ACommitOnAMovedHeadIsRefused => a_commit_on_a_moved_head_is_refused(factory).await,
        Clause::AStepOfAnotherEraIsRefused => a_step_of_another_era_is_refused(factory).await,
        Clause::TheCommitChecksInThePortSOrder => {
            the_commit_checks_in_the_port_s_order(factory).await
        }
        Clause::RacingConnectionsOneLands => racing_connections_one_lands(factory).await,
        Clause::RetryingWritersAreSerialised => retrying_writers_are_serialised(factory).await,
        Clause::NoReaderSeesPartOfAStep => no_reader_sees_part_of_a_step(factory).await,
        Clause::AReaderSeesOneRevisionThroughout => {
            a_reader_sees_one_revision_throughout(factory).await
        }
        Clause::TimeAndPairsNeverRunBack => time_and_pairs_never_run_back(factory).await,
        Clause::AnIdIsHeldOncePerAuthor => an_id_is_held_once_per_author(factory).await,
        Clause::AFactIsMadeOncePerSpace => a_fact_is_made_once_per_space(factory).await,
        Clause::AnEntryNeverChanges => an_entry_never_changes(factory).await,
        Clause::EntriesReadBackByteForByte => entries_read_back_byte_for_byte(factory).await,
        Clause::AnEntryReadsWholeWithoutItsContent => {
            an_entry_reads_whole_without_its_content(factory).await
        }
        Clause::TheChainReadsBackWhole => the_chain_reads_back_whole(factory).await,
        Clause::AcknowledgedCommitsOutliveTheirConnection => {
            acknowledged_commits_outlive_their_connection(factory).await
        }
        Clause::TheStoreEndsNoFactByItself => the_store_ends_no_fact_by_itself(factory).await,
        Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt => {
            a_read_by_id_answers_the_fact_or_the_entries_under_it(factory).await
        }
        Clause::AReadByPartyAnswersTheFactsThatNameIt => {
            a_read_by_party_answers_the_facts_that_name_it(factory).await
        }
        Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap => {
            a_read_by_region_answers_the_facts_whose_regions_overlap(factory).await
        }
        Clause::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt => {
            a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it(factory).await
        }
        Clause::AnAmountReadsBackInEveryWindowThatHoldsItsStep => {
            an_amount_reads_back_in_every_window_that_holds_its_step(factory).await
        }
    }
}

/// Runs every clause of a step, in the order of [`Clause::ALL`], on the stores the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}
