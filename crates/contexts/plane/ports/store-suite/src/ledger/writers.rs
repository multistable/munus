// SPDX-License-Identifier: Apache-2.0
//! The clauses of work at once: writers that race on one head, writers that retry until each of
//! their steps lands, and readers beside a writer.
//!
//! Each writer and each reader has a handle of its own on one place, and runs through
//! [`Factory::apart`], so that they run at once and not one after the other. A loop of reads
//! gives way between reads, so that it holds no runtime of one thread for itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::shape::ledger::{Bookmark, Space};
use store::{By, Capability, Commit, Era, Ledger, Moved, Step, Store};

use super::Clause;
use crate::calls::{Clock, commit, found, head, head_is, opened, read, steps};
use crate::factory::{Attended, again, answered, fresh, give_way};
use crate::fixture::{
    EMPTY, WIDE, at, author, entry, id, ids, next, party, space, step, wide, wide_party,
};
use crate::{Broken, Factory, Ran, judge};

/// How many readers run beside a writer.
const READERS: usize = 2;

/// How many steps each writer that retries commits.
const EACH: u64 = 40;

/// Returns `count` handles on one new place, with the space `a` and the store's era; or none,
/// where the store lacks several writers at once.
async fn several<F: Factory>(
    factory: &F,
    count: usize,
) -> Result<Option<(F::Place, Vec<F::Opened>, Space, Era)>, String>
where
    F::Opened: Ledger,
{
    let (place, first) = fresh(factory).await?;
    if first.lacks().contains(&Capability::SeveralWriters) {
        return Ok(None);
    }
    let home = space("a");
    let era = head(&first, &home).await?.era;
    let mut handles = vec![first];
    while handles.len() < count {
        handles.push(again(factory, &place).await?);
    }
    Ok(Some((place, handles, home, era)))
}

/// Names what a reader beside a writer reads and judges.
#[derive(Clone, Copy)]
enum Watch {
    /// The workload's facts, and the first entry of the step after them.
    Steps,
    /// The wide workload's facts.
    Wide,
}

/// Runs a writer and readers at once, each on a handle of its own: the writer commits steps 1
/// to `commits` of what `watch` names and, after each, waits until each reader still reading has
/// read once more; each reader reads until the writer has stopped, judging each read. Holds that
/// each reader's last read saw the last step, and that the readers made a read each after every
/// commit.
async fn beside_a_writer<F: Factory>(
    factory: &F,
    place: &F::Place,
    (writer, s, era): (F::Opened, &Space, Era),
    (watch, commits): (Watch, u64),
) -> Result<(), String>
where
    F::Opened: Ledger,
{
    let mut handles = Vec::new();
    while handles.len() < READERS {
        handles.push(again(factory, place).await?);
    }
    let stopped = Arc::new(AtomicBool::new(false));
    let attended = Arc::new(Attended::new(READERS, factory.patience()));
    let reading: Vec<_> = handles
        .into_iter()
        .enumerate()
        .map(|(n, handle)| {
            let (s, stopped) = (s.clone(), Arc::clone(&stopped));
            let attended = Arc::clone(&attended);
            factory.apart(async move {
                let read = reads(handle, s, stopped, watch, (&attended, n))
                    .await
                    .map_err(|found| format!("reader {n} beside the writer: {found}"));
                attended.stop(n);
                read
            })
        })
        .collect();
    let (stop, waited, written) = (Arc::clone(&stopped), Arc::clone(&attended), s.clone());
    let wrote = factory.apart(async move {
        let wrote = writes(&writer, &written, era, (watch, commits), &waited).await;
        // The readers stop once the writer has, however it ended.
        stop.store(true, Ordering::SeqCst);
        wrote
    });
    wrote.await?;
    for read in reading {
        judge::equal("the last step a reader saw", &read.await?, &commits)?;
    }
    Ok(())
}

/// Commits steps 1 to `commits` of what `watch` names, each landing at its head, and waits after
/// each until the readers have read once more.
async fn writes<L: Ledger>(
    writer: &L,
    s: &Space,
    era: Era,
    (watch, commits): (Watch, u64),
    attended: &Attended,
) -> Result<(), String> {
    for k in 1..=commits {
        let before = attended.counts();
        match watch {
            Watch::Steps => steps(writer, s, era, k, k).await.map(drop)?,
            Watch::Wide => judge::landed(&commit(writer, wide(s, era, k)).await, at(1, k))?,
        }
        attended.after(&before, k).await?;
    }
    Ok(())
}

/// Reads what `watch` names until the writer has stopped, judging each read and counting it as
/// reader `n`'s, and returns the step its last read saw.
async fn reads<L: Ledger>(
    reader: L,
    s: Space,
    stopped: Arc<AtomicBool>,
    watch: Watch,
    (attended, n): (&Attended, usize),
) -> Result<u64, String> {
    let mut clock = Clock::default();
    loop {
        let last = stopped.load(Ordering::SeqCst);
        clock.read(&reader, "on a reader beside a writer").await?;
        let k = match watch {
            Watch::Steps => {
                let k = judge::step_whole(&read(&reader, &s, By::Party(party())).await?)?;
                let first = ids(k + 1).into_iter().next().unwrap_or_default();
                let first = read(&reader, &s, By::Entries(vec![id(&first)])).await?;
                judge::entry_seen_whole(&first, k + 1)?;
                k
            }
            Watch::Wide => {
                let by_party = read(&reader, &s, By::Party(wide_party())).await?;
                let k = judge::one_revision(&by_party, WIDE)?;
                let named = (0..WIDE).map(|f| id(&format!("f{f}"))).collect();
                judge::one_revision(&read(&reader, &s, By::Facts(named)).await?, WIDE)?;
                k
            }
        };
        attended.read(n);
        if last {
            return Ok(k);
        }
        give_way().await;
    }
}

/// Holds that of writers that race on one head exactly one lands, and each other is told where
/// the head moved (§9, clause 2).
///
/// Four handles on one store each read the head and the store's time, then each commits a step
/// on it, all at once; in each of a hundred rounds one lands at the next revision and three are
/// told the head moved there, and the time read on the four in turn never runs back. It is not
/// run on a store that lacks several writers at once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn racing_connections_one_lands<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const ROUNDS: u64 = 100;
    let clause = Clause::RacingConnectionsOneLands;
    clause.judged(
        async {
            let Some((_place, handles, s, era)) = several(factory, 4).await? else {
                return Ok(Ran::Lacked(Capability::SeveralWriters));
            };
            let racers: Vec<_> = handles.into_iter().map(Arc::new).collect();
            let (mut now, mut clock) = (EMPTY, Clock::default());
            for round in 1..=ROUNDS {
                for (n, racer) in racers.iter().enumerate() {
                    head_is(racer.as_ref(), &s, now).await?;
                    clock
                        .read(racer.as_ref(), &format!("on racer {n} in round {round}"))
                        .await?;
                }
                let started: Vec<_> = racers
                    .iter()
                    .enumerate()
                    .map(|(n, racer)| {
                        let (racer, name) = (Arc::clone(racer), format!("r{round}-{n}"));
                        let racing = one(&s, era, now, round, &name);
                        factory.apart(async move { racer.commit(racing).await })
                    })
                    .collect();
                let mut answers = Vec::new();
                for answer in started {
                    answers.push(answer.await);
                }
                now = judge::one_landed(&answers, now)?;
            }
            for racer in &racers {
                head_is(racer.as_ref(), &s, at(1, ROUNDS)).await?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that writers that retry on a moved head land each step once, at contiguous revisions
/// (§9, clause 2).
///
/// Four writers, each with a handle of its own, commit forty steps of one entry each, all at
/// once, reading the head again whenever they are told it moved. Every step lands once, the head
/// ends at the revision of the hundred and sixtieth, and each entry reads back by its id. It is
/// not run on a store that lacks several writers at once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn retrying_writers_are_serialised<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const WRITERS: usize = 4;
    let clause = Clause::RetryingWritersAreSerialised;
    clause.judged(
        async {
            let Some((place, writers, s, era)) = several(factory, WRITERS).await? else {
                return Ok(Ran::Lacked(Capability::SeveralWriters));
            };
            let started: Vec<_> = writers
                .into_iter()
                .enumerate()
                .map(|(w, writer)| factory.apart(write_each(writer, s.clone(), era, w)))
                .collect();
            for writing in started {
                writing.await?;
            }
            let reader = again(factory, &place).await?;
            let all = (0..WRITERS).map(|_| EACH).sum();
            head_is(&reader, &s, at(1, all)).await?;
            for w in 0..WRITERS {
                for n in 0..EACH {
                    let name = format!("w{w}-{n}");
                    found(
                        &reader,
                        &s,
                        By::Entries(vec![id(&name)]),
                        &[(&name, name.as_bytes())],
                    )
                    .await?;
                }
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Commits a writer's steps, each read again on its head until it lands, and returns how many
/// times it was told the head moved.
async fn write_each<L: Ledger>(writer: L, s: Space, era: Era, w: usize) -> Result<u64, String> {
    const RETRIES: u64 = 100_000;
    let mut retries = 0_u64;
    for n in 0..EACH {
        let name = format!("w{w}-{n}");
        loop {
            let now = head(&writer, &s).await?.head;
            let answer = answered("commit", writer.commit(one(&s, era, now, 1, &name)).await)?;
            match answer {
                Commit::Landed(landed) if landed == next(now) => break,
                Commit::Moved(Moved::Head { .. }) if retries < RETRIES => retries += 1,
                Commit::Landed(_)
                | Commit::Moved(Moved::Head { .. } | Moved::Signal { .. } | Moved::Turn { .. }) => {
                    return Err(format!(
                        "a writer that retried {retries} times was answered {} on the head at {}",
                        judge::described(&Ok(answer)),
                        judge::shown(now)
                    ));
                }
            }
            give_way().await;
        }
    }
    Ok(retries)
}

/// Returns a step of one entry on a head, whose bytes are its id.
fn one(s: &Space, era: Era, now: Bookmark, time: u64, name: &str) -> Step {
    let written = entry(next(now), time, &author("p"), name, name.as_bytes());
    step(s, era, now, vec![written], Vec::new())
}

/// Holds that no reader sees part of a step: its facts and its entries appear with the head at
/// its end (§9, clause 2).
///
/// One writer commits sixty workload steps while two readers, each with a handle of its own,
/// read the workload's facts by party and the first entry of the next step by its id, again and
/// again; after each commit the writer waits until each reader has read once more. Every read
/// sees whole steps alone, each reader's last read, made after the writer ended, sees the last
/// step, and the readers made at least one read each after every commit.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn no_reader_sees_part_of_a_step<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 60;
    let clause = Clause::NoReaderSeesPartOfAStep;
    clause.judged(watched(factory, (Watch::Steps, STEPS)).await)
}

/// Runs a writer of what `watch` names beside readers, on a new place.
async fn watched<F: Factory>(factory: &F, watching: (Watch, u64)) -> Result<Ran, String>
where
    F::Opened: Ledger,
{
    let (place, writer, s, era) = opened(factory).await?;
    beside_a_writer(factory, &place, (writer, &s, era), watching).await?;
    Ok(Ran::Held)
}

/// Holds that every read is at one revision: all it finds is of the head it gives.
///
/// One writer commits forty steps, each moving fifty facts of one party to its number, while two
/// readers, each with a handle of its own, read the fifty by party and by their ids, in one read
/// each, again and again; after each
/// commit the writer waits until each reader has read once more. Every read finds the fifty at
/// one number and gives the head of that step, each reader's last read, made after the writer
/// ended, sees the last step, and the readers made at least one read each after every commit.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_reader_sees_one_revision_throughout<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 40;
    let clause = Clause::AReaderSeesOneRevisionThroughout;
    clause.judged(watched(factory, (Watch::Wide, STEPS)).await)
}
