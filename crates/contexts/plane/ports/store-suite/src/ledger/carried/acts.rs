// SPDX-License-Identifier: Apache-2.0
//! The clause of one act's several entries under its author and id (§9, clause 3; P7, §11).

use store::{By, Error, Ledger};

use super::Clause;
use crate::calls::{commit, found, head_is, opened, unwritten};
use crate::fixture::{EMPTY, at, author, entry, id, step};
use crate::{Broken, Factory, Ran, judge};

/// Holds that the entries one step holds under one author and id land, as one act's, each read
/// back by the id in its order, and that no later step adds to them or opens the id again
/// (§9, clause 3; P7, §11).
///
/// In the space `a`, a first step holds two entries of `r` under `y`, as a take an act lands on
/// its way and the act's own entry, and one of `q` under `y`: it lands, and the read by `y`
/// finds all three in their order. A step of one more entry of `r` under `y` is refused; so is one
/// that holds an entry of `s` under `y` and then one more of `q`, whose place among its own
/// entries is still the first, whatever `s` holds; and so is one that holds two entries of `r`
/// under `w` and one more under `y`, whole: nothing under `w` is written. A step of three entries of `r` under `w` then lands, and the read by `w` finds the
/// three.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let (actor, other) = (author("r"), author("q"));
            let first = vec![
                entry(at(1, 1), 1, &actor, "y", b"take"),
                entry(at(1, 2), 1, &actor, "y", b"answer"),
                entry(at(1, 3), 1, &other, "y", b"other"),
            ];
            judge::landed(
                &commit(&store, step(&s, era, EMPTY, first, Vec::new())).await,
                at(1, 3),
            )?;
            let under_y = [("y", b"take".as_slice()), ("y", b"answer"), ("y", b"other")];
            found(&store, &s, By::Entries(vec![id("y")]), &under_y).await?;
            let later = vec![entry(at(1, 4), 2, &actor, "y", b"later")];
            let later = commit(&store, step(&s, era, at(1, 3), later, Vec::new())).await;
            judge::refused(&later, Error::IdRecorded)?;
            let crossed = vec![
                entry(at(1, 4), 2, &author("s"), "y", b"third"),
                entry(at(1, 5), 2, &other, "y", b"again"),
            ];
            let crossed = commit(&store, step(&s, era, at(1, 3), crossed, Vec::new())).await;
            judge::refused(&crossed, Error::IdRecorded)?;
            found(&store, &s, By::Entries(vec![id("y")]), &under_y).await?;
            let beside = vec![
                entry(at(1, 4), 2, &actor, "w", b"w1"),
                entry(at(1, 5), 2, &actor, "w", b"w2"),
                entry(at(1, 6), 2, &actor, "y", b"again"),
            ];
            let beside = commit(&store, step(&s, era, at(1, 3), beside, Vec::new())).await;
            judge::refused(&beside, Error::IdRecorded)?;
            unwritten(&store, &s, &["w"]).await?;
            head_is(&store, &s, at(1, 3)).await?;
            let three = vec![
                entry(at(1, 4), 2, &actor, "w", b"w1"),
                entry(at(1, 5), 2, &actor, "w", b"w2"),
                entry(at(1, 6), 2, &actor, "w", b"w3"),
            ];
            judge::landed(
                &commit(&store, step(&s, era, at(1, 3), three, Vec::new())).await,
                at(1, 6),
            )?;
            let under_w = [("w", b"w1".as_slice()), ("w", b"w2"), ("w", b"w3")];
            found(&store, &s, By::Entries(vec![id("w")]), &under_w).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
