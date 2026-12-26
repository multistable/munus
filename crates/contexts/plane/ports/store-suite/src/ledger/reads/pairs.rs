// SPDX-License-Identifier: Apache-2.0
//! The reads of the clause of reads by region: by each region of its fixed set, whole and by the
//! start of an id, and the edges of a read by the start of an id at one seat.

use kernel::shape::ledger::Space;
use kernel::shape::parties::Author;
use kernel::shape::seats::Region;
use store::{By, Era, Fact, Keys, Ledger};

use crate::calls::{commit, found, read, which};
use crate::fixture::{at, entry, fact, seat, step};
use crate::judge;

/// The starts the regions are read by, each region by the next: two that each begin some of the ids
/// `f<n>`, and a whole id, that of the fact that covers two regions.
const STARTS: [&str; 3] = ["f0", "f1", "two"];

/// Holds that a read by each region of the set answers the facts of `held` one of whose regions
/// overlaps it, as the kernel says.
pub(super) async fn every_pair<L: Ledger>(
    store: &L,
    s: &Space,
    set: &[Region],
    held: &[(String, Vec<Region>)],
) -> Result<(), String> {
    for asked in set {
        let by = By::Region(asked.clone());
        let what = which(s, &by);
        judge::overlapping(&what, &read(store, s, by).await?, asked, held)?;
    }
    Ok(())
}

/// Holds that a read by each region of the set and one of [`STARTS`] answers the facts of `held`
/// whose id begins so and one of whose regions overlaps it, as the kernel says. Each region is read
/// by one start and not by all, since a store reads a numbered seat by some sixty searches.
pub(super) async fn every_pair_begun<L: Ledger>(
    store: &L,
    s: &Space,
    set: &[Region],
    held: &[(String, Vec<Region>)],
) -> Result<(), String> {
    for (asked, start) in set.iter().zip(STARTS.into_iter().cycle()) {
        let begun: Vec<(String, Vec<Region>)> = (held.iter())
            .filter(|(id, _)| id.starts_with(start))
            .cloned()
            .collect();
        let by = begins(asked, start);
        let what = which(s, &by);
        judge::overlapping(&what, &read(store, s, by).await?, asked, &begun)?;
    }
    Ok(())
}

/// Holds the edges of a read by a seat and the start of an id, in the space `s` at its second
/// revision, a third step landed by `author`: of facts that cover the seat `begun`, `l9`, `m`,
/// `m\u{7F}z`, `m\u{10FFFF}` and `n0`, the start `m` finds the three that begin with it, the last two
/// of whose next characters sort high, in the order of their ids' bytes; `m\u{7F}` finds one, `k` none
/// and the empty start all five; and a fact `m-beside`, which covers another seat, is found by none.
pub(super) async fn edges<L: Ledger>(
    store: &L,
    (s, era, author): (&Space, Era, &Author),
) -> Result<(), String> {
    let covering = |id: &str, point: &str| -> Fact {
        let keys = Keys {
            regions: vec![Region::Seat(seat(point))],
            ..Keys::default()
        };
        fact(id, id.as_bytes(), keys)
    };
    let mut facts: Vec<Fact> = ["l9", "m", "m\u{7F}z", "m\u{10FFFF}", "n0"]
        .map(|id| covering(id, "begun"))
        .into();
    facts.push(covering("m-beside", "beside"));
    let made = vec![entry(at(1, 3), 1, author, "begun", b"begun")];
    judge::landed(
        &commit(store, step(s, era, at(1, 2), made, facts)).await,
        at(1, 3),
    )?;

    let begun = Region::Seat(seat("begun"));
    let due = [
        ("m", b"m".as_slice()),
        ("m\u{7F}z", b"m\x7Fz"),
        ("m\u{10FFFF}", "m\u{10FFFF}".as_bytes()),
    ];
    found(store, s, begins(&begun, "m"), &due).await?;
    found(
        store,
        s,
        begins(&begun, "m\u{7F}"),
        &[("m\u{7F}z", b"m\x7Fz")],
    )
    .await?;
    found(store, s, begins(&begun, "k"), &[]).await?;
    let [m, high, highest] = due;
    let every = [("l9", b"l9".as_slice()), m, high, highest, ("n0", b"n0")];
    found(store, s, begins(&begun, ""), &every).await?;
    Ok(())
}

/// The read by `region` and the start of an id.
fn begins(region: &Region, start: &str) -> By {
    By::RegionBegins {
        region: region.clone(),
        start: start.to_owned(),
    }
}
