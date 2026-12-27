// SPDX-License-Identifier: Apache-2.0
//! The calls the clauses make again and again: a store opened on a new place with its era, a
//! read judged by the rows and the head it is due, a commit with the step it answered, the
//! workload's steps committed, entries read back or found missing by their ids, a space's whole
//! feed, and the store's time read again and again.

use kernel::shape::ledger::{Bookmark, Id, Space, Time};
use store::{By, Era, Fed, Followers, Ledger, Read, Step};

use crate::Factory;
use crate::factory::{answered, fresh};
use crate::fixture::{EMPTY, head_after, id, space, workload};
use crate::judge::{self, Answered};

/// The id under which nothing is written: a read by it says the era and the head alone.
const NOTHING: &str = "nothing is written under this id";

/// The most pages a whole feed is read in, past which a store that never reaches its head is
/// broken.
const PAGES: usize = 100_000;

/// Returns every entry of a space's feed, read in pages of `limit` from the empty cursor, each
/// page judged, until a page that gives none, which must be at the head.
pub(crate) async fn fed_whole<S: Ledger + Followers>(
    store: &S,
    space: &Space,
    limit: usize,
) -> Result<Vec<Fed>, String> {
    let head = head(store, space).await?.head;
    let what = format!("the feed of `{}` in pages of {limit}", space.0.0);
    let (mut after, mut all) = (EMPTY, Vec::new());
    for _ in 0..PAGES {
        let feed = answered("feed", store.feed(space, after, limit).await)?;
        let page = judge::page(&what, feed, after, limit)?;
        let Some(last) = page.last() else {
            judge::ended(&what, after, head)?;
            return Ok(all);
        };
        after = last.at;
        all.extend(page);
    }
    Err(format!(
        "{what} gave entries in more than {PAGES} pages without reaching its head"
    ))
}

/// Returns a new place, a handle on it, the space `a` that the clauses write, and the store's
/// era as a first read gives it.
pub(crate) async fn opened<F: Factory>(
    factory: &F,
) -> Result<(F::Place, F::Opened, Space, Era), String>
where
    F::Opened: Ledger,
{
    let (place, store) = fresh(factory).await?;
    let home = space("a");
    let era = head(&store, &home).await?.era;
    Ok((place, store, home, era))
}

/// Returns a read in words: its space and its index with the key.
pub(crate) fn which(space: &Space, by: &By) -> String {
    let key = match by {
        By::Facts(ids) => format!("the facts under the ids {}", named(ids)),
        By::Entries(ids) => format!("the entries under the ids {}", named(ids)),
        By::Party(party) => format!("party, of {party:?}"),
        By::Region(region) => format!("region, of {region:?}"),
        By::RegionBegins { region, start } => {
            format!("region, of {region:?}, and the start of an id, `{start}`")
        }
        By::Due(time) => format!("due time, by {}", time.0),
        By::Begins(start) => format!("the start of an id, `{start}`"),
        By::PartyBegins { party, start } => {
            format!("party, of {party:?}, and the start of an id, `{start}`")
        }
    };
    format!("the read in `{}` by {key}", space.0.0)
}

/// Returns `ids` in words, each in backticks, or `none` where there is none.
fn named(ids: &[Id]) -> String {
    if ids.is_empty() {
        return "none".to_owned();
    }
    let each: Vec<String> = ids.iter().map(|id| format!("`{}`", id.0)).collect();
    each.join(", ")
}

/// Returns what a read found, or what the store answered in place of it, naming the read.
pub(crate) async fn read<L: Ledger>(store: &L, space: &Space, by: By) -> Result<Read, String> {
    let what = which(space, &by);
    let found = store.read(space, by).await;
    found.map_err(|error| format!("{what} answered `{}`", error.code()))
}

/// Returns a read that finds nothing, for the era and the head it was read at.
pub(crate) async fn head<L: Ledger>(store: &L, space: &Space) -> Result<Read, String> {
    read(store, space, By::Facts(vec![id(NOTHING)])).await
}

/// Holds that a space's head is the one given.
pub(crate) async fn head_is<L: Ledger>(
    store: &L,
    space: &Space,
    due: Bookmark,
) -> Result<(), String> {
    let what = format!("a read of the head of `{}`", space.0.0);
    judge::head(&what, &head(store, space).await?, due)
}

/// Holds that a read finds exactly these rows, and returns it.
pub(crate) async fn found<L: Ledger>(
    store: &L,
    space: &Space,
    by: By,
    due: &[(&str, &[u8])],
) -> Result<Read, String> {
    let what = which(space, &by);
    let read = read(store, space, by).await?;
    judge::rows(&what, &read, due)?;
    Ok(read)
}

/// Holds that the fact `h` of a space, written `h`, falls due by `by` and not by the time before
/// it, as the read by due time finds it.
pub(crate) async fn due_by<L: Ledger>(store: &L, s: &Space, by: u64) -> Result<(), String> {
    found(store, s, By::Due(Time(by)), &[("h", b"h")]).await?;
    found(store, s, By::Due(Time(by - 1)), &[]).await?;
    Ok(())
}

/// Holds that a read finds exactly these rows, at the head given.
pub(crate) async fn found_at<L: Ledger>(
    store: &L,
    space: &Space,
    by: By,
    due: &[(&str, &[u8])],
    at: Bookmark,
) -> Result<(), String> {
    let what = which(space, &by);
    let read = found(store, space, by, due).await?;
    judge::head(&what, &read, at)
}

/// Returns what a commit answered, with the step it answered.
pub(crate) async fn commit<L: Ledger>(store: &L, step: Step) -> Answered {
    let about = judge::about(&step);
    Answered {
        answer: store.commit(step).await,
        step: about,
    }
}

/// Commits workload steps `from` to `to`, each on the head of the one before, and returns the
/// head after the last; each must land at the head it is due at.
pub(crate) async fn steps<L: Ledger>(
    store: &L,
    space: &Space,
    era: Era,
    from: u64,
    to: u64,
) -> Result<Bookmark, String> {
    for k in from..=to {
        judge::landed(&commit(store, workload(space, era, k)).await, head_after(k))?;
    }
    Ok(head_after(to))
}

/// Holds that every entry of workload steps `from` to `to` reads back by its id, as written.
pub(crate) async fn entries_read_back<L: Ledger>(
    store: &L,
    space: &Space,
    era: Era,
    from: u64,
    to: u64,
) -> Result<(), String> {
    for k in from..=to {
        for written in workload(space, era, k).entries {
            let due: [(&str, &[u8]); 1] = [(&written.id.0, &written.written)];
            found(store, space, By::Entries(vec![written.id.clone()]), &due).await?;
        }
    }
    Ok(())
}

/// Holds that nothing is written under any of the ids given.
pub(crate) async fn unwritten<L: Ledger, S: AsRef<str>>(
    store: &L,
    space: &Space,
    ids: &[S],
) -> Result<(), String> {
    for unwritten in ids {
        found(store, space, By::Entries(vec![id(unwritten.as_ref())]), &[]).await?;
    }
    Ok(())
}

/// Holds the store's time, read again and again, to the rule that it never runs back.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clock {
    /// The latest time read, or none before the first.
    last: Option<Time>,
}

impl Clock {
    /// Reads the store's time on `store`, holds that it is not before the one read before, and
    /// returns it; `what` says where it was read.
    pub(crate) async fn read<L: Ledger>(&mut self, store: &L, what: &str) -> Result<Time, String> {
        let now = answered("time", store.time().await)?;
        if let Some(last) = self.last {
            judge::never_back(what, last, now)?;
        }
        self.last = Some(now);
        Ok(now)
    }
}
