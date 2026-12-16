// SPDX-License-Identifier: Apache-2.0
//! The clauses of the order a ledger keeps: one ledger for each space, revisions contiguous
//! from one, a step whole or not at all, the head and the era a commit rests on, and the order
//! in which a commit checks them.

use store::{By, Era, Error, Keys, Ledger};

use super::Clause;
use crate::calls::{commit, entries_read_back, found, found_at, head_is, opened, steps, unwritten};
use crate::fixture::{
    EMPTY, at, author, entry, fact, head_after, id, ids, next, party, space, step, workload,
};
use crate::{Broken, Factory, Ran, judge};

/// Holds that each space has one ledger, and nothing is ordered across two (§1.1; §9,
/// clause 1).
///
/// A step on one space lands on the head read before another space's step landed, each space
/// counts its own revisions, and its facts and ids are its own: the same author's id lands in
/// two spaces, and a read by an entry's or a fact's id in one space finds nothing written under
/// it in the other. The installation's ledger is a space to a store, so any two spaces hold it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn spaces_are_ordered_apart<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::SpacesAreOrderedApart;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            steps(&store, &a, era, 1, 1).await?;
            head_is(&store, &b, EMPTY).await?;
            steps(&store, &a, era, 2, 2).await?;
            judge::landed(&commit(&store, workload(&b, era, 1)).await, head_after(1))?;
            head_is(&store, &a, head_after(2)).await?;
            head_is(&store, &b, head_after(1)).await?;
            found(
                &store,
                &a,
                By::Party(party()),
                &[("steps", b"2"), ("size", b"3")],
            )
            .await?;
            found(
                &store,
                &b,
                By::Party(party()),
                &[("steps", b"1"), ("size", b"2")],
            )
            .await?;
            let own = vec![entry(next(head_after(1)), 1, &author("p"), "own", b"own")];
            let facts = vec![fact("own", b"own", Keys::default())];
            let landed = commit(&store, step(&b, era, head_after(1), own, facts)).await;
            judge::landed(&landed, next(head_after(1)))?;
            found(&store, &b, By::Entries(vec![id("own")]), &[("own", b"own")]).await?;
            found(&store, &b, By::Facts(vec![id("own")]), &[("own", b"own")]).await?;
            found(&store, &a, By::Entries(vec![id("own")]), &[]).await?;
            found(&store, &a, By::Facts(vec![id("own")]), &[]).await?;
            unwritten(&store, &b, &ids(2)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that each entry takes the next revision, from 1, and that an entry that leaves a gap or
/// repeats a revision is refused (§1.1).
///
/// Forty steps of one to four entries land at contiguous revisions, each read back by its id;
/// an entry two past the head, one at the head, two of one step at one revision, and one of the
/// next generation at the head's revision or the one before it are each refused as not next,
/// and leave nothing. One of the next generation at the next revision then lands.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn revisions_are_contiguous_from_one<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 40;
    let clause = Clause::RevisionsAreContiguousFromOne;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let last = steps(&store, &s, era, 1, STEPS).await?;
            head_is(&store, &s, last).await?;
            let (p, r) = (author("p"), last.revision.0);
            let refused = [
                vec![entry(at(1, r + 2), STEPS, &p, "gap", b"gap")],
                vec![entry(last, STEPS, &p, "repeat", b"repeat")],
                vec![
                    entry(next(last), STEPS, &p, "one", b"one"),
                    entry(next(last), STEPS, &p, "two", b"two"),
                ],
                vec![entry(at(2, r), STEPS, &p, "same", b"same")],
                vec![entry(at(2, r - 1), STEPS, &p, "earlier", b"earlier")],
            ];
            for entries in refused {
                let answer = commit(&store, step(&s, era, last, entries, Vec::new())).await;
                judge::refused(&answer, Error::NotNext)?;
            }
            head_is(&store, &s, last).await?;
            let named = ["gap", "repeat", "one", "two", "same", "earlier"];
            unwritten(&store, &s, &named).await?;
            entries_read_back(&store, &s, era, 1, STEPS).await?;
            let later = vec![entry(at(2, r + 1), STEPS, &p, "later", b"later")];
            let answer = commit(&store, step(&s, era, last, later, Vec::new())).await;
            judge::landed(&answer, at(2, r + 1))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step lands whole or not at all: a refused step writes none of its entries or
/// facts and takes no revision (§9, clauses 2 and 9).
///
/// The steps carry what they add to a measure and the seat whose head they advance, which no
/// call reads back; they are held by what can be read. A step whose last entry repeats an id of
/// its author is refused, its other entries and its facts are not written, and the same step
/// with a new id then lands at the revisions it named; a step with no entry is refused.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_lands_whole_or_not_at_all<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AStepLandsWholeOrNotAtAll;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            steps(&store, &s, era, 1, 1).await?;
            let mut failing = workload(&s, era, 2);
            if let Some(last) = failing.entries.last_mut() {
                last.id = id("s1e0");
                last.author = author("a1");
            }
            judge::refused(&commit(&store, failing).await, Error::IdRecorded)?;
            let first = [("steps", b"1".as_slice()), ("size", b"2")];
            found_at(&store, &s, By::Party(party()), &first, head_after(1)).await?;
            unwritten(&store, &s, &ids(2)).await?;
            steps(&store, &s, era, 2, 2).await?;
            let empty = step(
                &s,
                era,
                head_after(2),
                Vec::new(),
                workload(&s, era, 3).facts,
            );
            judge::refused(&commit(&store, empty).await, Error::EmptyStep)?;
            let second = [("steps", b"2".as_slice()), ("size", b"3")];
            found_at(&store, &s, By::Party(party()), &second, head_after(2)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit lands only on the head it expects, and gives the head as it is now where
/// it moved.
///
/// After one step, a step on the empty head, one on the head of another generation and one on a
/// revision behind are each told the head moved, with the head as it is, and write nothing: not
/// their entries, not their facts. The step on the head as it is then lands.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_commit_on_a_moved_head_is_refused<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::ACommitOnAMovedHeadIsRefused;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let now = steps(&store, &s, era, 1, 1).await?;
            let behind = at(1, now.revision.0 - 1);
            let first = [("steps", b"1".as_slice()), ("size", b"2")];
            for expected in [EMPTY, at(2, now.revision.0), behind] {
                let mut stale = workload(&s, era, 2);
                stale.expected = expected;
                judge::moved_head(&commit(&store, stale).await, now)?;
                found_at(&store, &s, By::Party(party()), &first, now).await?;
            }
            unwritten(&store, &s, &ids(2)).await?;
            steps(&store, &s, era, 2, 2).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step of an era that is not the store's is refused, and writes nothing.
///
/// The era is the one a read gives; a step of the era after it, and of the era before it
/// wherever the store's era is past 0, is refused as of a stale era, writing neither its entries
/// nor its facts, and the same step of the store's era lands. A store's era moves only by a
/// restore or an import, so the operator's group moves it and tries the era before on every
/// store.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_of_another_era_is_refused<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AStepOfAnotherEraIsRefused;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let earlier = era.0.checked_sub(1).map(Era);
            let others = [Some(Era(era.0.wrapping_add(1))), earlier];
            for other in others.into_iter().flatten() {
                let answer = commit(&store, workload(&s, other, 1)).await;
                judge::refused(&answer, Error::StaleEra)?;
                unwritten(&store, &s, &ids(1)).await?;
                found_at(&store, &s, By::Party(party()), &[], EMPTY).await?;
            }
            steps(&store, &s, era, 1, 1).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit checks the era, then the head, then the step: no entry, an entry out of
/// order, a time behind, an id recorded, each over the whole step.
///
/// Each step breaks two of these at once, and the answer is the one checked first: a stale era
/// on a moved head; a moved head with no entry; a gap with a time behind; a time behind with an
/// id recorded; an id recorded in a step's first entry with its second out of order, which is
/// out of order, since each check runs over the whole step before the next; and last an id
/// recorded alone, after a step with no entry alone. Nothing is written by any.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_commit_checks_in_the_port_s_order<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TheCommitChecksInThePortSOrder;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let p = author("p");
            let first = step(
                &s,
                era,
                EMPTY,
                vec![entry(at(1, 1), 5, &p, "x", b"x")],
                Vec::new(),
            );
            let now = at(1, 1);
            judge::landed(&commit(&store, first).await, now)?;
            let stale = Era(era.0.wrapping_add(1));
            let y = entry(at(1, 2), 5, &p, "y", b"y");
            let stale_and_moved = step(&s, stale, EMPTY, vec![y], Vec::new());
            judge::refused(&commit(&store, stale_and_moved).await, Error::StaleEra)?;
            let moved_and_empty = step(&s, era, EMPTY, Vec::new(), Vec::new());
            judge::moved_head(&commit(&store, moved_and_empty).await, now)?;
            let empty = step(&s, era, now, Vec::new(), Vec::new());
            judge::refused(&commit(&store, empty).await, Error::EmptyStep)?;
            let ordered = [
                (vec![entry(at(1, 3), 1, &p, "y", b"y")], Error::NotNext),
                (vec![entry(at(1, 2), 1, &p, "x", b"x")], Error::TimeBehind),
                (
                    vec![
                        entry(at(1, 2), 5, &p, "x", b"x"),
                        entry(at(1, 4), 5, &p, "y", b"y"),
                    ],
                    Error::NotNext,
                ),
                (vec![entry(at(1, 2), 5, &p, "x", b"x")], Error::IdRecorded),
            ];
            for (breaking, error) in ordered {
                let answer = commit(&store, step(&s, era, now, breaking, Vec::new())).await;
                judge::refused(&answer, error)?;
            }
            unwritten(&store, &s, &["y"]).await?;
            head_is(&store, &s, now).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
