// SPDX-License-Identifier: Apache-2.0
//! The clauses of what never goes back or changes: the store's time, an entry's time and its
//! pair of generation and revision, an author's id, the fact an id names, and an entry once
//! written.

use kernel::shape::ledger::{Bookmark, Space};
use kernel::shape::parties::Author;
use store::{By, Era, Error, Fact, Keys, Ledger, Step};

use super::Clause;
use crate::calls::{
    Clock, commit, entries_read_back, found, found_at, head_is, opened, steps, unwritten,
};
use crate::factory::again;
use crate::fixture::{
    EMPTY, at, at_seat, author, entry, fact, head_after, id, in_capacity, made, next, owner, space,
    step,
};
use crate::{Broken, Factory, Faults, Point, Ran, judge};

/// Returns a step of one entry, at `at`, on the head `on`.
fn single(
    s: &Space,
    era: Era,
    on: Bookmark,
    at: Bookmark,
    time: u64,
    who: &Author,
    name: &str,
) -> Step {
    step(
        s,
        era,
        on,
        vec![entry(at, time, who, name, name.as_bytes())],
        Vec::new(),
    )
}

/// Holds that the store's time never runs back, and neither does an entry's time or its pair of
/// generation and revision (§1.1; P8, §11).
///
/// The store's time is read on two handles in turn, before the first commit and after each, and
/// none is before the one read before it. An entry at the time of the one before lands; one
/// before it is refused, alone or after another in its own step, and so is one before the last
/// entry of a step of two at rising times, which is the head's time. An entry at an earlier
/// generation is refused as not next; one at a later generation lands at any later revision,
/// after which the earlier generation is refused too. The store does not hold an entry's time
/// against its own clock: the plane stamps the time, and the store never decides.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn time_and_pairs_never_run_back<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TimeAndPairsNeverRunBack;
    clause.judged(
        async {
            let (place, store, s, era) = opened(factory).await?;
            let other = again(factory, &place).await?;
            let mut clock = Clock::default();
            clock.read(&store, "on the first handle").await?;
            clock.read(&other, "on the second handle").await?;
            let p = author("p");
            let commits = [
                (EMPTY, at(1, 1), 10, "a", Ok(at(1, 1))),
                (at(1, 1), at(1, 2), 10, "b", Ok(at(1, 2))),
                (at(1, 2), at(1, 3), 9, "c", Err(Error::TimeBehind)),
                (at(1, 2), at(0, 3), 11, "c", Err(Error::NotNext)),
                (at(1, 2), at(1, 3), 11, "c", Ok(at(1, 3))),
                (at(1, 3), at(2, 10), 11, "e", Ok(at(2, 10))),
                (at(2, 10), at(1, 11), 12, "f", Err(Error::NotNext)),
                (at(2, 10), at(2, 10), 12, "f", Err(Error::NotNext)),
            ];
            for (n, (on, place, time, name, due)) in commits.into_iter().enumerate() {
                let handle = if n % 2 == 0 { &store } else { &other };
                let answer = commit(handle, single(&s, era, on, place, time, &p, name)).await;
                match due {
                    Ok(landed) => judge::landed(&answer, landed)?,
                    Err(error) => judge::refused(&answer, error)?,
                }
                clock
                    .read(
                        &store,
                        &format!("on the first handle, after the commit of `{name}`"),
                    )
                    .await?;
                clock
                    .read(
                        &other,
                        &format!("on the second handle, after the commit of `{name}`"),
                    )
                    .await?;
            }
            let behind_within = step(
                &s,
                era,
                at(2, 10),
                vec![
                    entry(at(2, 11), 12, &p, "g", b"g"),
                    entry(at(2, 12), 11, &p, "h", b"h"),
                ],
                Vec::new(),
            );
            judge::refused(&commit(&store, behind_within).await, Error::TimeBehind)?;
            head_is(&store, &s, at(2, 10)).await?;
            let rising = vec![
                entry(at(2, 11), 12, &p, "g", b"g"),
                entry(at(2, 12), 13, &p, "h", b"h"),
            ];
            let rising = step(&s, era, at(2, 10), rising, Vec::new());
            judge::landed(&commit(&store, rising).await, at(2, 12))?;
            let behind_last = single(&s, era, at(2, 12), at(2, 13), 12, &p, "i");
            judge::refused(&commit(&store, behind_last).await, Error::TimeBehind)?;
            head_is(&store, &s, at(2, 12)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an author holds an id once, another author may hold it too, and a writer whose
/// commit went unanswered finds by the id what was recorded (§9, clause 3; P7, §11).
///
/// An author is the principal and the seat it named, so the same principal at another seat is
/// another author, and the same principal at the same seat in another capacity, or under
/// another chain of holds, is the same. The scope's owner is an author of its own: an id held by
/// the principal at a seat lands for it as the owner, and one held by it as the owner lands for
/// it at a seat. An id held by one author lands for another, and is refused for the first, in
/// another capacity and as the owner again, in a later step; a read by the id finds each author's
/// entry. Several entries of one author under one id in one step are one act's, which the group
/// of what a step carries holds. Behind [`Faults`], a commit faulted before it reaches the
/// store lands when it is made again; one faulted after it and before its answer is told the
/// head moved when it is made again, and its entry is found by its id, once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_id_is_held_once_per_author<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnIdIsHeldOncePerAuthor;
    clause.judged(
        async {
            let (_place, handle, s, era) = opened(factory).await?;
            let store = Faults::new(handle);
            let (first, second) = (author("p"), author("q"));
            let one = |on, who: &Author, name, written: &[u8]| {
                step(
                    &s,
                    era,
                    on,
                    vec![entry(next(on), 1, who, name, written)],
                    Vec::new(),
                )
            };
            let (other_seat, owning) = (at_seat("p", "elsewhere"), owner("p"));
            let landing: [(&Author, &str, &[u8]); 6] = [
                (&first, "x", b"first"),
                (&second, "x", b"other"),
                (&other_seat, "x", b"seat"),
                (&owning, "x", b"owner"),
                (&owning, "v", b"owner's v"),
                (&first, "v", b"p's v"),
            ];
            let mut now = EMPTY;
            for (who, name, written) in landing {
                judge::landed(
                    &commit(&store, one(now, who, name, written)).await,
                    next(now),
                )?;
                now = next(now);
            }
            for who in [&first, &in_capacity("p"), &owning] {
                let again = commit(&store, one(now, who, "x", b"again")).await;
                judge::refused(&again, Error::IdRecorded)?;
            }
            let x = [
                ("x", b"first".as_slice()),
                ("x", b"other"),
                ("x", b"seat"),
                ("x", b"owner"),
            ];
            found(&store, &s, By::Entries(vec![id("x")]), &x).await?;
            let v = [("v", b"owner's v".as_slice()), ("v", b"p's v")];
            found(&store, &s, By::Entries(vec![id("v")]), &v).await?;
            store.arm(Point::BeforeTheCommit);
            judge::refused(
                &commit(&store, one(now, &first, "z", b"z")).await,
                Error::Unavailable,
            )?;
            unwritten(&store, &s, &["z"]).await?;
            judge::landed(
                &commit(&store, one(now, &first, "z", b"z")).await,
                next(now),
            )?;
            store.arm(Point::BeforeTheAnswer);
            let w = one(next(now), &first, "w", b"w");
            judge::refused(&commit(&store, w.clone()).await, Error::Unavailable)?;
            judge::moved_head(&commit(&store, w).await, next(next(now)))?;
            found(&store, &s, By::Entries(vec![id("w")]), &[("w", b"w")]).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a fact is made once in its space: a step that makes a fact under an id that already
/// names a fact of its space is refused, writing nothing, one that moves the fact lands, and
/// another space makes one under the same id (§1.1; §9, clause 3).
///
/// A step makes `task-1`, as a first send opens it, and another moves it. A step that makes
/// `task-1` again, as a send does after the count of made ids went back, is refused `made_twice`:
/// the head stays, `task-1` reads as it was moved, and the step's entry is not recorded. So is a
/// step that makes `task-2` anew and then `task-1` again, the fact the space holds second, and
/// nothing of it is written, `task-2` included. The step that makes `task-1` again, on an older
/// head, is told the head moved, and under an id its author already holds is refused
/// `id_recorded`, since both are checked before it. It lands in another space, and a step
/// that moves `task-1` in the first lands after it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_fact_is_made_once_per_space<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AFactIsMadeOncePerSpace;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let (bo, ana, b) = (author("bo"), author("ana"), space("b"));
            let one = |space: &Space, on, who: &Author, name: &str, task: Fact| {
                let made = entry(next(on), 1, who, name, name.as_bytes());
                step(space, era, on, vec![made], vec![task])
            };
            let task = |written: &[u8]| fact("task-1", written, Keys::default());
            let again = |written: &[u8]| made("task-1", written, Keys::default());
            let opened = one(&s, EMPTY, &bo, "bo-1", again(b"opened"));
            judge::landed(&commit(&store, opened).await, at(1, 1))?;
            let moved = one(&s, at(1, 1), &bo, "bo-2", task(b"moved"));
            judge::landed(&commit(&store, moved).await, at(1, 2))?;
            let twice = one(&s, at(1, 2), &ana, "ana-2", again(b"made again"));
            judge::refused(&commit(&store, twice).await, Error::MadeTwice)?;
            let fresh = made("task-2", b"made anew", Keys::default());
            let held_second = step(
                &s,
                era,
                at(1, 2),
                vec![entry(at(1, 3), 1, &ana, "ana-2", b"ana-2")],
                vec![fresh, again(b"made again")],
            );
            judge::refused(&commit(&store, held_second).await, Error::MadeTwice)?;
            let behind = one(&s, at(1, 1), &ana, "ana-2", again(b"made again"));
            judge::moved_head(&commit(&store, behind).await, at(1, 2))?;
            let recorded = one(&s, at(1, 2), &bo, "bo-1", again(b"made again"));
            judge::refused(&commit(&store, recorded).await, Error::IdRecorded)?;
            let stands: [(&str, &[u8]); 1] = [("task-1", b"moved")];
            found_at(&store, &s, By::Facts(vec![id("task-1")]), &stands, at(1, 2)).await?;
            unwritten(&store, &s, &["ana-2"]).await?;
            found(&store, &s, By::Facts(vec![id("task-2")]), &[]).await?;
            let elsewhere = one(&b, EMPTY, &ana, "ana-2", again(b"elsewhere"));
            judge::landed(&commit(&store, elsewhere).await, at(1, 1))?;
            let there: [(&str, &[u8]); 1] = [("task-1", b"elsewhere")];
            found(&store, &b, By::Facts(vec![id("task-1")]), &there).await?;
            let moved_again = one(&s, at(1, 2), &ana, "ana-3", task(b"moved again"));
            judge::landed(&commit(&store, moved_again).await, at(1, 3))?;
            let stands: [(&str, &[u8]); 1] = [("task-1", b"moved again")];
            found_at(&store, &s, By::Facts(vec![id("task-1")]), &stands, at(1, 3)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an entry never changes, whatever is committed after it (§1.1).
///
/// Three workload steps are read back by their entries' ids, as written; three more steps move
/// the same facts, and a step that names an id of the first again is refused; every entry of the
/// first three reads back as written still.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_entry_never_changes<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnEntryNeverChanges;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            steps(&store, &s, era, 1, 3).await?;
            entries_read_back(&store, &s, era, 1, 3).await?;
            steps(&store, &s, era, 4, 6).await?;
            let now = head_after(6);
            let again = single(&s, era, now, next(now), 6, &author("a1"), "s1e0");
            judge::refused(&commit(&store, again).await, Error::IdRecorded)?;
            entries_read_back(&store, &s, era, 1, 3).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
