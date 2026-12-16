// SPDX-License-Identifier: Apache-2.0
//! The clauses of an export and an import, which every store is run on: an import goes into a
//! new place, and begins an era there.

use kernel::shape::ledger::{Space, Time};
use store::{By, Courier, Error, Followers, Ledger, Operator, Read};

use super::bytes::{Given, Kept, ODD};
use super::covered::{Covers, covered, keyed};
use super::{
    Clause, Taken, after, at_era, export, exported, holding, import, taken_beside_a_writer,
};
use crate::calls::{commit, fed_whole, opened, read, steps, unwritten, which};
use crate::factory::{again, answered};
use crate::fixture::{
    at, author, entries_of, entry, fed_of, head_after, id, ids, next, party, space, step, workload,
};
use crate::{Broken, Factory, Ran, judge};

/// Holds that a read on one store found the rows a read on another found; `what` says which.
fn same_rows(what: &str, found: &Read, due: &Read) -> Result<(), String> {
    let rows: Vec<(&str, &[u8])> = due
        .rows
        .iter()
        .map(|row| (row.id.0.as_str(), row.written.as_slice()))
        .collect();
    judge::rows(what, found, &rows)
}

/// Holds that the reads by due time and by id of `b`, and what is due, are the same on the store
/// imported into as on the store exported from.
async fn same_reads<S: Ledger + Courier>(from: &S, into: &S, b: &Space) -> Result<(), String> {
    let reads = [By::Due(Time(7)), By::Facts(vec![id("due")])];
    for by in reads {
        let what = format!("after the import, {}", which(b, &by));
        let one = read(from, b, by.clone()).await?;
        same_rows(&what, &read(into, b, by).await?, &one)?;
    }
    let exported = answered("due", from.due(Time(1000), None, 100).await)?;
    let imported = answered("due", into.due(Time(1000), None, 100).await)?;
    judge::due("what is due after the import", &imported, &exported)
}

/// Holds that an export and an import keep revisions, generations, heads, ids, times, keys and
/// content, and the import begins the era it is given.
///
/// One store holds eight workload steps and an entry at a later generation in one space, and in
/// another three steps and a step whose facts cover a seat, a numbered seat, a prefix, a prefix
/// under a numbered point, an interval and every seat of a role, and fall due. Its export, imported into a new place at the era after that place's,
/// cut otherwise than it was written, gives the export's heads; the new store reads at that era,
/// each space at its head with its feed, its content, its facts and the sum of the workload's
/// measure as the first; a read by overlap of each kind finds what the kernel says overlaps it;
/// its reads by due time and by id, and what is due, are the first's. There an author's recorded id is refused, an entry behind the
/// head's time is refused, and another author's entry under the same id lands on the head.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_and_an_import_keep_revisions_generations_heads_and_ids<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Courier + Operator,
{
    let clause = Clause::AnExportAndAnImportKeepRevisionsGenerationsHeadsAndIds;
    clause.judged(
        async {
            let (_place, from, a, era) = opened(factory).await?;
            let b = space("b");
            let last = steps(&from, &a, era, 1, 8).await?;
            let p = author("p");
            let later = entry(at(2, last.revision.0 + 4), 8, &p, "later", b"later");
            let jump = step(&a, era, last, vec![later.clone()], Vec::new());
            judge::landed(&commit(&from, jump).await, later.at)?;
            steps(&from, &b, era, 1, 3).await?;
            let keys_at = keyed(&from, (&b, era), head_after(3), Covers::Regions).await?;
            let before = holding(&from, &["a", "b"]).await?;
            let mut kept = Kept::default();
            let heads = export(&from, &mut kept).await?;
            let due = [(a.clone(), later.at), (b.clone(), keys_at)];
            judge::heads("the export", &heads, &due)?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            let imported = import(&into, &mut kept.cut(ODD), after(into_era)).await?;
            judge::heads("the import", &imported, &due)?;
            let now = holding(&into, &["a", "b"]).await?;
            judge::held("after the import", &now, &at_era(&before, after(into_era)))?;
            same_reads(&from, &into, &b).await?;
            covered(&into, &b, "after the import").await?;
            let again = |who: &str, name: &str, time| {
                let made = vec![entry(next(later.at), time, &author(who), name, b"again")];
                step(&a, after(into_era), later.at, made, Vec::new())
            };
            judge::refused(
                &commit(&into, again("a1", "s1e0", 8)).await,
                Error::IdRecorded,
            )?;
            judge::refused(
                &commit(&into, again("q", "fresh", 7)).await,
                Error::TimeBehind,
            )?;
            judge::landed(&commit(&into, again("q", "s1e0", 8)).await, next(later.at))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that after an import a step of any era but the one it began is refused, the era before
/// it included.
///
/// Two workload steps are exported and imported into a new place at the era after its own. There
/// the third step at the place's earlier era, and at the era after the one begun, are each refused
/// as of a stale era and write nothing; at the era begun it lands. So every store, whatever its
/// capabilities, is tried with a step of the era before its own.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn after_an_import_a_step_of_any_other_era_is_refused<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Courier + Operator,
{
    let clause = Clause::AfterAnImportAStepOfAnyOtherEraIsRefused;
    clause.judged(
        async {
            let (_place, _from, a, _, kept) = exported(factory).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            let begun = after(into_era);
            import(&into, &mut kept.cut(ODD), begun).await?;
            for other in [into_era, after(begun)] {
                let answer = commit(&into, workload(&a, other, 3)).await;
                judge::refused(&answer, Error::StaleEra)?;
                unwritten(&into, &a, &ids(3)).await?;
            }
            steps(&into, &a, begun, 3, 3).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an import is refused into a store that holds a ledger, at an era not after its own,
/// or from bytes that are no export, and a failed import leaves no ledger.
///
/// Two workload steps are exported. An import into the store that holds them is refused, and it
/// holds what it held. Into a new place, an import at the place's own era is refused as of a
/// stale era, one of bytes that are no export as unreadable, and one from a supply that cannot
/// give its first chunk as unavailable; after each the place holds no ledger, and the export, as
/// it was written, then imports there whole.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_import_into_a_ledger_or_at_a_stale_era_is_refused<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Courier + Operator,
{
    let clause = Clause::AnImportIntoALedgerOrAtAStaleEraIsRefused;
    clause.judged(
        async {
            let (_place, from, a, era, kept) = exported(factory).await?;
            let before = holding(&from, &["a"]).await?;
            let into_itself = from.import(&mut kept.cut(ODD), after(era)).await;
            let what = "an import into a store that holds a ledger";
            judge::refused_heads(what, &into_itself, Error::NotEmpty)?;
            judge::held(
                &format!("after {what}"),
                &holding(&from, &["a"]).await?,
                &before,
            )?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            let empty = holding(&into, &["a"]).await?;
            let refused = [
                (
                    "at the place's own era",
                    kept.cut(ODD),
                    into_era,
                    Error::StaleEra,
                ),
                (
                    "of bytes that are no export",
                    Given::nothing_kept(),
                    after(into_era),
                    Error::Unreadable,
                ),
                (
                    "from a failing supply",
                    kept.as_written().failing(0),
                    after(into_era),
                    Error::Unavailable,
                ),
            ];
            for (how, mut supply, at_era, error) in refused {
                let what = format!("an import {how}");
                judge::refused_heads(&what, &into.import(&mut supply, at_era).await, error)?;
                let now = holding(&into, &["a"]).await?;
                judge::held(&format!("after {what}"), &now, &empty)?;
            }
            let imported = import(&into, &mut kept.as_written(), after(into_era)).await?;
            judge::heads(
                "the import after those refused",
                &imported,
                &[(a, head_after(2))],
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an export taken beside a writer imports as a ledger that was: each space whole at
/// the head the export gives.
///
/// One writer commits sixty workload steps; once ten have landed, it waits for an export to
/// begin on another handle, and the export's first chunk waits for the writer's next commit, so
/// that the export overlaps it, each wait bounded by the factory's patience. Imported into a new place, the store holds the step that the export's
/// head ends: its facts whole at that head, and its feed exactly the entries of the steps up to
/// it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_beside_a_writer_is_whole_at_the_heads_it_gives<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Courier + Operator,
{
    let clause = Clause::AnExportBesideAWriterIsWholeAtTheHeadsItGives;
    clause.judged(
        async {
            let (place, writer, a, era) = opened(factory).await?;
            let other = again(factory, &place).await?;
            let handles = (writer, &other);
            let (heads, kept) =
                taken_beside_a_writer(factory, handles, (&a, era), Taken::Export).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            let imported = import(&into, &mut kept.cut(ODD), after(into_era)).await?;
            judge::heads("the import of an export beside a writer", &imported, &heads)?;
            let k = judge::step_whole(&read(&into, &a, By::Party(party())).await?)?;
            judge::heads(
                "the export beside a writer",
                &heads,
                &[(a.clone(), head_after(k))],
            )?;
            let fed = fed_whole(&into, &a, 100).await?;
            let due = fed_of(&entries_of(&a, era, 1, k));
            judge::fed(
                "the feed imported from an export beside a writer",
                &fed,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
