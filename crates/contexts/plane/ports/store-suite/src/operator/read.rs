// SPDX-License-Identifier: Apache-2.0
//! The clauses of the reads that say what a restore would do before it does it: a backup read
//! without its restore, the counts of made ids it brings, and the entries a restore would lose.

use kernel::shape::ledger::{Bookmark, Name, Revision, Space, Time};
use store::{Backed, Capability, Count, Era, Error, Keys, Ledger, Operator};

use super::bytes::{Given, Kept, ODD};
use super::{Clause, backed, backed_after, backup, export};
use crate::calls::{commit, head, opened, steps};
use crate::factory::answered;
use crate::fixture::{author, ends, entry, head_after, made, next, space, step};
use crate::judge;
use crate::{Broken, Factory, Ran};

/// Returns what a read of a backup gave, or what the store answered in place of it, saying how
/// the bytes were cut.
async fn read_back<S: Operator>(store: &S, from: &mut Given) -> Result<Backed, String> {
    let how = from.how();
    store
        .backed(from)
        .await
        .map_err(|error| format!("`backed` of bytes {how} answered `{}`", error.code()))
}

/// Returns the store's time, or what it answered in place of it.
async fn time<S: Ledger>(store: &S) -> Result<Time, String> {
    answered("time", store.time().await)
}

/// Commits, on the head `on` of `space`, one step of one entry that makes a fact under each id
/// given, and returns the head after it.
async fn making<L: Ledger>(
    store: &L,
    (space, era): (&Space, Era),
    on: Bookmark,
    ids: &[&str],
) -> Result<Bookmark, String> {
    let place = next(on);
    let own = entry(
        place,
        place.revision.0,
        &author("maker"),
        &format!("made at {}", place.revision.0),
        b"made",
    );
    let facts = ids
        .iter()
        .map(|id| made(id, b"made", Keys::default()))
        .collect();
    judge::landed(
        &commit(store, step(space, era, on, vec![own], facts)).await,
        place,
    )?;
    Ok(place)
}

/// Returns the count of the kind `word` in `space` at `next`.
fn count(space: &Space, word: &str, next: u64) -> Count {
    Count {
        space: space.clone(),
        kind: Name(word.to_owned()),
        next,
    }
}

/// Holds that a backup read without its restore gives the heads the backup gave and the store's
/// time when it was taken, reads alike however its bytes are cut, refuses bytes that are no
/// backup, and changes nothing in the store.
///
/// Five workload steps in one space and three in another are backed up between two reads of the
/// store's time, and two more steps follow in the first. The backup is read as written and cut
/// otherwise: each gives the backup's heads and a time from the first read to the second, and
/// both are one. The store's export and bytes that are no backup are each refused as unreadable.
/// The store then reads at the era it was at, the first space at the seventh step's head. It is
/// not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::ABackupIsReadWithoutItsRestoreAtTheHeadsAndTheTimeItHolds;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed_after(factory, 5).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let b = space("b");
            steps(&store, &b, era, 1, 3).await?;
            let before = time(&store).await?;
            let mut kept = Kept::default();
            let heads = backup(&store, &mut kept).await?;
            let taken = time(&store).await?;
            steps(&store, &a, era, 6, 7).await?;
            let mut exported = Kept::default();
            export(&store, &mut exported).await?;

            let written = read_back(&store, &mut kept.as_written()).await?;
            let cut = read_back(&store, &mut kept.cut(ODD)).await?;
            let refused = [
                store.backed(&mut exported.as_written()).await.err(),
                store
                    .backed(&mut Given::of(vec![b"no backup".to_vec()]))
                    .await
                    .err(),
            ];

            judge::heads(
                "the backup",
                &heads,
                &[(a.clone(), head_after(5)), (b, head_after(3))],
            )?;
            judge::equal("the heads the read gives", &written.heads, &heads)?;
            judge::never_back("the time the read gives", before, written.latest)?;
            judge::never_back("the time after the backup", written.latest, taken)?;
            judge::equal("the read of the bytes cut otherwise", &cut, &written)?;
            judge::equal(
                "what the export and bytes that are no backup answer",
                &refused,
                &[Some(Error::Unreadable), Some(Error::Unreadable)],
            )?;
            let now = head(&store, &a).await?;
            judge::equal("the era after the reads", &now.era, &era)?;
            judge::head("the first space after the reads", &now, head_after(7))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that each count a backup's read gives is the highest id the plane made of its kind in its
/// space, never how many such ids there are, and that a read of the backup gives what it holds and
/// not what the store made after it.
///
/// In one space, a step makes the facts `task-1`, `task-2`, `task-9`, `set-1`, `gated-act-3` and
/// `tasks-9`, and a later step, as after a restart that skipped the rest of a block of 64,
/// `task-66` and `hold-65`; in another, a step makes `message-4`. The store is backed up, and then makes `task-67` and `set-2`. The
/// read of the backup gives, by space and in the kernel's order of its words, `set` 1, `task` 66,
/// `gated act` 3 and `hold` 65 in the first, and `message` 4 in the second: `task-9`, which a
/// store's order of ids may give after `task-66`, counts no higher, and `tasks-9` is no task's id.
/// It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn each_count_is_the_highest_made_id_of_its_kind<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::EachCountIsTheHighestMadeIdOfItsKind;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let b = space("b");
            let first = [
                "task-1",
                "task-2",
                "task-9",
                "set-1",
                "gated-act-3",
                "tasks-9",
            ];
            let on = making(&store, (&a, era), head_after(0), &first).await?;
            let on = making(&store, (&a, era), on, &["task-66", "hold-65"]).await?;
            making(&store, (&b, era), head_after(0), &["message-4"]).await?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            making(&store, (&a, era), on, &["task-67", "set-2"]).await?;

            let read = read_back(&store, &mut kept.cut(ODD)).await?;

            let due = vec![
                count(&a, "set", 1),
                count(&a, "task", 66),
                count(&a, "gated act", 3),
                count(&a, "hold", 65),
                count(&b, "message", 4),
            ];
            judge::equal("the counts the backup's read gives", &read.made, &due)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the entries a space holds past a revision are counted as a restore of a backup at
/// that head would lose them: every entry past it, all of them past revision 0, and none in a
/// space that holds none.
///
/// Eight workload steps land in one space. Past the fifth step's head, the count is the entries
/// of the sixth to the eighth; past revision 0, every entry; past the eighth step's head, none;
/// and in a space that holds no entry, none. Each count is read twice and the store's head does
/// not move.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_entries_past_a_revision_are_counted_as_a_restore_there_would_lose_them<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::TheEntriesPastARevisionAreCountedAsARestoreThereWouldLoseThem;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            steps(&store, &a, era, 1, 8).await?;
            let none = space("none");
            let asked = [
                (&a, head_after(5).revision),
                (&a, Revision(0)),
                (&a, head_after(8).revision),
                (&none, Revision(0)),
            ];
            let mut counted = Vec::new();
            for _ in 0..2 {
                for (space, after) in asked {
                    counted.push(answered("past", store.past(space, after).await)?);
                }
            }

            let once = [ends(8) - ends(5), ends(8), 0, 0];
            judge::equal(
                "the counts past each revision",
                &counted,
                &[once, once].concat(),
            )?;
            judge::head(
                "the space after the counts",
                &head(&store, &a).await?,
                head_after(8),
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
