// SPDX-License-Identifier: Apache-2.0
//! The clauses of what a store counts and keeps for a space beside its ledger: a refusal's
//! count, the counts read back by code, the last time the plane could admit anything, and both
//! from several writers at once.

use kernel::shape::ledger::{Name, Signal, Time};
use kernel::shape::machine::{Refusal, Values};
use store::{Beside, Capability, Ledger, Store};

use super::{Clause, begun, value};
use crate::calls::head_is;
use crate::factory::{again, answered, fresh};
use crate::fixture::{EMPTY, at, at_seat, author, id, in_capacity, space};
use crate::{Broken, Factory, Ran, judge};

/// Returns a refusal by its code, its rule and the nearest names.
fn refusal(code: &str, rule: Option<&str>, nearest: &[&str]) -> Refusal {
    Refusal {
        code: Name(code.to_owned()),
        rule: rule.map(|rule| Name(rule.to_owned())),
        values: Values::Nearest(
            nearest
                .iter()
                .map(|near| Name((*near).to_owned()))
                .collect(),
        ),
    }
}

/// Holds that a refusal is counted by its code, its rule and its author, the principal and the
/// seat it named, and takes no revision (§9, clause 7).
///
/// One refusal counted twice counts 1 and then 2; once more with other nearest names, 3, and
/// once more by its author in another capacity, 4: neither is part of what is counted. The same
/// refusal under another rule, another code, by another principal, by the same principal at
/// another seat, or in another space counts from 1. The head reads as it was.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_refusal_is_counted_and_takes_no_revision<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ARefusalIsCountedAndTakesNoRevision;
    clause.judged(
        async {
            let (_place, store, a, _) = begun(factory).await?;
            let b = space("b");
            let (p, q, held, elsewhere) = (
                author("p"),
                author("q"),
                in_capacity("p"),
                at_seat("p", "elsewhere"),
            );
            let full = refusal("full", Some("places"), &[]);
            let counted = [
                (
                    &a,
                    full.clone(),
                    &p,
                    1_u64,
                    "`full` under `places` by `p` in `a`",
                ),
                (
                    &a,
                    full.clone(),
                    &p,
                    2,
                    "`full` under `places` by `p` in `a`, again",
                ),
                (
                    &a,
                    refusal("full", Some("places"), &["lock/x"]),
                    &p,
                    3,
                    "`full` with nearest names",
                ),
                (
                    &a,
                    full.clone(),
                    &held,
                    4,
                    "`full` by `p` in another capacity",
                ),
                (
                    &a,
                    refusal("full", None, &[]),
                    &p,
                    1,
                    "`full` under no rule",
                ),
                (
                    &a,
                    refusal("not_found", Some("places"), &[]),
                    &p,
                    1,
                    "`not_found`",
                ),
                (&a, full.clone(), &q, 1, "`full` by `q`"),
                (
                    &a,
                    full.clone(),
                    &elsewhere,
                    1,
                    "`full` by `p` at another seat",
                ),
                (&b, full, &p, 1, "`full` by `p` in `b`"),
            ];
            for (s, refused, who, due, case) in counted {
                let count = answered("count", store.count(s, &refused, who).await)?;
                judge::equal(&format!("the count of {case}"), &count, &due)?;
            }
            head_is(&store, &a, at(1, 1)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the last time the plane could admit anything for a space is kept in place of the
/// one before, whatever its time, and takes no revision.
///
/// None is kept before the first; a time kept is read back, and a later one takes its place,
/// and so does an earlier one after it; another space has none; and the head reads as it was.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_last_time_the_plane_could_admit_is_kept_beside_the_ledger<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger;
    clause.judged(
        async {
            let (_place, store, a, _) = begun(factory).await?;
            let b = space("b");
            let first = answered("last_able", store.last_able(&a).await)?;
            judge::equal("the last time of `a` before any was kept", &first, &None)?;
            for kept in [10, 12, 9] {
                answered("keep_last_able", store.keep_last_able(&a, Time(kept)).await)?;
                let found = answered("last_able", store.last_able(&a).await)?;
                judge::equal(
                    &format!("the last time of `a` after {kept} was kept"),
                    &found,
                    &Some(Time(kept)),
                )?;
            }
            let other = answered("last_able", store.last_able(&b).await)?;
            judge::equal("the last time of `b`", &other, &None)?;
            head_is(&store, &a, at(1, 1)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the refusals a space counted are read back by code, each code's counts by every
/// rule and author summed, in the order of the codes' bytes, and that the read writes nothing.
///
/// A space that counted none reads none. In `a`, `not_found` is counted once, then `full` four
/// times, by `p` under `places` twice, by `q` under no rule and by `p` at another seat, then
/// `burst` once and `Unworded` once; in `b`, `full` once. Then `a` reads `Unworded` 1, `burst` 1,
/// `full` 4 and `not_found` 1, `b` reads `full` 1 alone, a space that counted none still reads
/// none, `a` read again reads as it first did, and the head reads as it was. A capital sorts
/// before every lowercase letter by bytes, and after `not_found` by a locale's order, or by one
/// that folds case: so `Unworded` first tells the order of the bytes from either.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_refusals_of_a_space_are_read_back_by_code<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::TheRefusalsOfASpaceAreReadBackByCode;
    clause.judged(
        async {
            let (_place, store, a, _) = begun(factory).await?;
            let (b, none_counted) = (space("b"), space("c"));
            let none = answered("refusals", store.refusals(&a).await)?;
            judge::equal(
                "the counts of `a` before any was counted",
                &none,
                &Vec::new(),
            )?;
            let (p, other, elsewhere) = (author("p"), author("q"), at_seat("p", "elsewhere"));
            let (places, unruled) = (
                refusal("full", Some("places"), &[]),
                refusal("full", None, &[]),
            );
            let counted = [
                (&a, refusal("not_found", Some("places"), &[]), &p),
                (&a, places.clone(), &p),
                (&a, places.clone(), &p),
                (&a, unruled, &other),
                (&a, places.clone(), &elsewhere),
                (&a, refusal("burst", None, &[]), &p),
                (&a, refusal("Unworded", None, &[]), &p),
                (&b, places, &p),
            ];
            for (of, refused, who) in counted {
                answered("count", store.count(of, &refused, who).await)?;
            }
            let code = |name: &str, count: u64| (Name(name.to_owned()), count);
            let read = |of| store.refusals(of);
            let in_a = answered("refusals", read(&a).await)?;
            let due = vec![
                code("Unworded", 1),
                code("burst", 1),
                code("full", 4),
                code("not_found", 1),
            ];
            judge::equal("the counts of `a`, by code", &in_a, &due)?;
            let in_b = answered("refusals", read(&b).await)?;
            judge::equal("the counts of `b`, by code", &in_b, &vec![code("full", 1)])?;
            let in_c = answered("refusals", read(&none_counted).await)?;
            judge::equal("the counts of `c`, which counted none", &in_c, &Vec::new())?;
            let again = answered("refusals", read(&a).await)?;
            judge::equal("the counts of `a`, read again", &again, &in_a)?;
            head_is(&store, &a, at(1, 1)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// How many writers count and keep at once, and how many times each.
const WRITERS: usize = 4;
/// How many refusals each writer counts, and how many signals it keeps.
const EACH: u64 = 25;

/// Holds that refusals counted and signals kept by several writers at once are each kept, none
/// lost and none counted twice.
///
/// Four writers, each with a handle of its own, count one refusal twenty-five times each and
/// keep a heartbeat of its own for each count, all at once. The counts they are answered are
/// each of 1 to 100 once, one more count answers 101, and each of the hundred heartbeats reads
/// back as kept. It is not run on a store that lacks several writers at once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn refusals_and_signals_from_writers_at_once_are_each_kept<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::RefusalsAndSignalsFromWritersAtOnceAreEachKept;
    clause.judged(
        async {
            let (place, first) = fresh(factory).await?;
            if first.lacks().contains(&Capability::SeveralWriters) {
                return Ok(Ran::Lacked(Capability::SeveralWriters));
            }
            let mut writers = vec![first];
            while writers.len() < WRITERS {
                writers.push(again(factory, &place).await?);
            }
            let started: Vec<_> = writers
                .into_iter()
                .enumerate()
                .map(|(w, writer)| factory.apart(count_and_keep(writer, w)))
                .collect();
            let mut answered_counts = Vec::new();
            for writing in started {
                answered_counts.extend(writing.await?);
            }
            answered_counts.sort_unstable();
            let all: Vec<u64> = (1..=EACH * 4).collect();
            judge::equal(
                "the counts the writers at once were answered, sorted",
                &answered_counts,
                &all,
            )?;
            let reader = again(factory, &place).await?;
            let (s, full, p) = (space("a"), refusal("full", None, &[]), author("p"));
            let after = answered("count", reader.count(&s, &full, &p).await)?;
            judge::equal(
                "the count after the writers at once",
                &after,
                &(EACH * 4 + 1),
            )?;
            for w in 0..WRITERS {
                for n in 0..EACH {
                    let about = id(&format!("w{w}-{n}"));
                    let found =
                        answered("signal", reader.signal(&s, Signal::Heartbeat, &about).await)?;
                    let what = format!("the heartbeat of `w{w}-{n}` kept at once with the others");
                    judge::equal(&what, &found, &Some(value(n, "beat", None)))?;
                }
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Counts one refusal and keeps a heartbeat of the writer's own, again and again, and returns
/// each count it was answered.
async fn count_and_keep<B: Beside>(writer: B, w: usize) -> Result<Vec<u64>, String> {
    let (s, full, p) = (space("a"), refusal("full", None, &[]), author("p"));
    let mut counts = Vec::new();
    for n in 0..EACH {
        counts.push(answered("count", writer.count(&s, &full, &p).await)?);
        let about = id(&format!("w{w}-{n}"));
        answered(
            "keep",
            writer
                .keep(&s, Signal::Heartbeat, &about, value(n, "beat", None), EMPTY)
                .await,
        )?;
    }
    Ok(counts)
}
