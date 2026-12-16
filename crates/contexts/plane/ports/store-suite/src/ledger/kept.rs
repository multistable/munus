// SPDX-License-Identifier: Apache-2.0
//! The clauses of what a store keeps: what the plane wrote, byte for byte and with its content
//! apart, a chain whole, an acknowledged commit past its handle, and every fact until an entry
//! ends it.

use store::{By, Keys, Ledger};

use super::Clause;
use crate::calls::{Clock, commit, entries_read_back, found, found_at, opened, read, steps};
use crate::factory::again;
use crate::fixture::{
    EMPTY, at, author, entry, fact, head_after, id, next, party, size, step, workload,
};
use crate::{Broken, Factory, Ran, judge};

/// Holds that what the plane wrote of an entry or a fact reads back byte for byte, on every
/// handle (§9, clause 10).
///
/// One step writes three entries, of every byte value once, of no byte, and of a mebibyte, and
/// two facts of the first two; each reads back as it was written, on the handle that wrote it and
/// on another. Content is read back by the feed alone, which this group does not hold.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn entries_read_back_byte_for_byte<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::EntriesReadBackByteForByte;
    clause.judged(
        async {
            let (place, store, s, era) = opened(factory).await?;
            let every: Vec<u8> = (0..=u8::MAX).collect();
            let large = vec![0xA5_u8; 1 << 20];
            let written: [(&str, &[u8]); 3] = [("every", &every), ("none", &[]), ("large", &large)];
            let p = author("p");
            let mut place_of = EMPTY;
            let mut entries = Vec::new();
            for (name, bytes) in written {
                place_of = next(place_of);
                entries.push(entry(place_of, 1, &p, name, bytes));
            }
            let facts = vec![
                fact("every", &every, Keys::default()),
                fact("none", &[], Keys::default()),
            ];
            let both = step(&s, era, EMPTY, entries, facts);
            judge::landed(&commit(&store, both).await, at(1, 3))?;
            let other = again(factory, &place).await?;
            for handle in [&store, &other] {
                for (name, bytes) in written {
                    found(handle, &s, By::Entries(vec![id(name)]), &[(name, bytes)]).await?;
                }
                found(
                    handle,
                    &s,
                    By::Facts(vec![id("every")]),
                    &[("every", &every)],
                )
                .await?;
                found(handle, &s, By::Facts(vec![id("none")]), &[("none", &[])]).await?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an entry's content is kept apart, and the entry reads whole without it.
///
/// Two entries are written with their content apart, one of them with no bytes of its own; a
/// read by each one's id gives exactly the bytes the plane wrote of it, and none of its content.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_entry_reads_whole_without_its_content<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnEntryReadsWholeWithoutItsContent;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let p = author("p");
            let mut kept = entry(at(1, 1), 1, &p, "kept", b"what the plane wrote");
            kept.content = b"the content kept apart".to_vec();
            let mut bare = entry(at(1, 2), 1, &p, "bare", b"");
            bare.content = b"all of it is content".to_vec();
            let both = step(&s, era, EMPTY, vec![kept, bare], Vec::new());
            judge::landed(&commit(&store, both).await, at(1, 2))?;
            let kept: [(&str, &[u8]); 1] = [("kept", b"what the plane wrote")];
            found(&store, &s, By::Entries(vec![id("kept")]), &kept).await?;
            found(&store, &s, By::Entries(vec![id("bare")]), &[("bare", b"")]).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that each entry reads back as committed, with its link to the entry before it, so a
/// chain written whole reads back whole.
///
/// Twenty workload steps write a chain of entries, each naming the one before it in what the
/// plane wrote of it, the first naming none; each is read back by its id, in the order
/// committed, and the chain walks whole. The order of the whole ledger is read by the feed
/// alone, which this group does not hold; recomputing the hash of each link is a follower's.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_chain_reads_back_whole<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 20;
    let clause = Clause::TheChainReadsBackWhole;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            steps(&store, &s, era, 1, STEPS).await?;
            let committed: Vec<_> = (1..=STEPS)
                .flat_map(|k| workload(&s, era, k).entries)
                .collect();
            let mut chain = Vec::new();
            for written in &committed {
                let found = read(&store, &s, By::Entries(vec![written.id.clone()])).await?;
                match found.rows.as_slice() {
                    [row] => chain.push(row.written.clone()),
                    rows => {
                        return Err(format!(
                            "the read in `a` by the entries under the id `{}` found {} rows, \
                             where one was due",
                            written.id.0,
                            rows.len()
                        ));
                    }
                }
            }
            judge::chained(&committed, &chain)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit acknowledged outlives the handle that made it (§9, clause 2).
///
/// A handle commits twenty-five workload steps and is dropped; a handle opened on the same place
/// after it, while the place stands, finds the head, the facts and every entry as acknowledged.
/// Every store keeps this, so the clause needs no capability. Durability itself, an
/// acknowledged step surviving the end of the process that wrote it, is held by the harness that
/// ends the process, which is where a store's lack of durability is read.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn acknowledged_commits_outlive_their_connection<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 25;
    let clause = Clause::AcknowledgedCommitsOutliveTheirConnection;
    clause.judged(
        async {
            let (place, writer, s, era) = opened(factory).await?;
            steps(&writer, &s, era, 1, STEPS).await?;
            drop(writer);
            let reader = again(factory, &place).await?;
            let (steps_now, size_now) = (STEPS.to_string(), size(STEPS).to_string());
            let facts = [
                ("steps", steps_now.as_bytes()),
                ("size", size_now.as_bytes()),
            ];
            found_at(&reader, &s, By::Party(party()), &facts, head_after(STEPS)).await?;
            entries_read_back(&reader, &s, era, 1, STEPS).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the store ends no fact by itself, one whose due time has passed included (§9,
/// clause 10).
///
/// A fact due at the store's time, and one never due, are written; after five more steps and
/// the store's time read again, each still reads back by its id and by its party, as written.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_store_ends_no_fact_by_itself<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TheStoreEndsNoFactByItself;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let mut clock = Clock::default();
            let now = clock.read(&store, "before the facts were written").await?;
            let keys = |due| Keys {
                parties: vec![party()],
                due,
                ..Keys::default()
            };
            let p = author("p");
            let facts = vec![
                fact("due", b"due", keys(Some(now))),
                fact("never", b"never", keys(None)),
            ];
            let made = vec![entry(at(1, 1), now.0, &p, "made", b"made")];
            judge::landed(
                &commit(&store, step(&s, era, EMPTY, made, facts)).await,
                at(1, 1),
            )?;
            for k in 2..=6 {
                let name = format!("later{k}");
                let later = vec![entry(at(1, k), now.0, &p, &name, b"later")];
                let answer = commit(&store, step(&s, era, at(1, k - 1), later, Vec::new())).await;
                judge::landed(&answer, at(1, k))?;
            }
            clock.read(&store, "after five more steps").await?;
            found(&store, &s, By::Facts(vec![id("due")]), &[("due", b"due")]).await?;
            found(
                &store,
                &s,
                By::Facts(vec![id("never")]),
                &[("never", b"never")],
            )
            .await?;
            let both = [("due", b"due".as_slice()), ("never", b"never")];
            found(&store, &s, By::Party(party()), &both).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
