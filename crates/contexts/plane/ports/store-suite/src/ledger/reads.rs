// SPDX-License-Identifier: Apache-2.0
//! The clauses of the reads on the act's path: by id, by party and by overlap of regions, the
//! last over every pair of a fixed set of regions, with its expectations from the kernel's
//! `seats::region::overlaps`. The read by due time is the courier's, and is not held here.

use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Party;
use kernel::shape::seats::{Region, Seat};
use store::{By, Fact, Keys, Ledger};

mod many;
mod planned;
mod selected;
mod starts;

use many::many_at_once;

use super::Clause;
use crate::calls::{commit, found, found_at, opened, read, which};
use crate::fixture::{EMPTY, at, author, entry, fact, id, seat, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a fact found by the parties given.
fn naming(name: &str, written: &[u8], parties: Vec<Party>) -> Fact {
    let keys = Keys {
        parties,
        ..Keys::default()
    };
    fact(name, written, keys)
}

/// Holds that a read by ids answers each fact at its last state, or every entry under each id, each
/// once, and nothing for an id under which nothing is written.
///
/// Two authors each have an entry under one id, and a fact is moved by a second step; a read of
/// the fact gives its last state alone, a read of the entries gives both, an entry's id finds no
/// fact and a fact's id no entry, and an id under which nothing is written finds nothing, at the
/// head as it is. Two more facts, `e` and `g`, stand beside `f`, and another space holds a fact
/// and an entry under the ids `f` and `x`: a read of `g`, an id of nothing, `f`, `e` and `f` again
/// finds `e`, `f` at its last state and `g`, each once, in the order of their ids; a read of the
/// entries under `x`, `m` and `x` again finds the three, each once, in the order of their
/// revisions; neither finds anything of the other space; and a read that names no id finds
/// nothing, at the head as it is. A read that names more ids than one statement of a database
/// binds, 70,000, the five among them in reverse and each twice, finds the same, in the same
/// orders: an adapter may read ids in as many statements as it needs, and answers one read.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_id_answers_the_fact_or_the_entries_under_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let (p, q) = (author("p"), author("q"));
            let both = vec![
                entry(at(1, 1), 1, &p, "x", b"p's x"),
                entry(at(1, 2), 1, &q, "x", b"q's x"),
            ];
            let facts = ["f", "e", "g"].map(|name| {
                let written: &[u8] = if name == "f" { b"one" } else { name.as_bytes() };
                fact(name, written, Keys::default())
            });
            let first = step(&s, era, EMPTY, both, facts.to_vec());
            judge::landed(&commit(&store, first).await, at(1, 2))?;
            let away = space("b");
            let beside = vec![entry(at(1, 1), 1, &p, "x", b"b's x")];
            let elsewhere = vec![fact("f", b"b's f", Keys::default())];
            let other = step(&away, era, EMPTY, beside, elsewhere);
            judge::landed(&commit(&store, other).await, at(1, 1))?;
            let moved = vec![entry(at(1, 3), 1, &p, "m", b"m")];
            let second = step(
                &s,
                era,
                at(1, 2),
                moved,
                vec![fact("f", b"two", Keys::default())],
            );
            judge::landed(&commit(&store, second).await, at(1, 3))?;
            found_at(
                &store,
                &s,
                By::Facts(vec![id("f")]),
                &[("f", b"two")],
                at(1, 3),
            )
            .await?;
            let x = [("x", b"p's x".as_slice()), ("x", b"q's x")];
            found(&store, &s, By::Entries(vec![id("x")]), &x).await?;
            found(&store, &s, By::Facts(vec![id("x")]), &[]).await?;
            found(&store, &s, By::Entries(vec![id("f")]), &[]).await?;
            found_at(&store, &s, By::Facts(vec![id("nothing")]), &[], at(1, 3)).await?;
            let named = ["g", "nothing", "f", "e", "f"].map(id).to_vec();
            let three = [("e", b"e".as_slice()), ("f", b"two"), ("g", b"g")];
            found_at(&store, &s, By::Facts(named.clone()), &three, at(1, 3)).await?;
            let facts = read(&store, &s, By::Facts(named)).await?;
            let under = ["x", "m", "x"].map(id).to_vec();
            let x_and_m = [("x", b"p's x".as_slice()), ("x", b"q's x"), ("m", b"m")];
            found_at(&store, &s, By::Entries(under.clone()), &x_and_m, at(1, 3)).await?;
            let entries = read(&store, &s, By::Entries(under)).await?;
            let order = |read: &store::Read| -> Vec<Vec<u8>> {
                read.rows.iter().map(|row| row.written.clone()).collect()
            };
            let due = |rows: &[(&str, &[u8])]| -> Vec<Vec<u8>> {
                rows.iter().map(|(_, written)| written.to_vec()).collect()
            };
            judge::equal(
                "the order of the facts a read by ids finds",
                &order(&facts),
                &due(&three),
            )?;
            judge::equal(
                "the order of the entries a read by ids finds",
                &order(&entries),
                &due(&x_and_m),
            )?;
            found_at(&store, &s, By::Facts(Vec::new()), &[], at(1, 3)).await?;
            found_at(&store, &s, By::Entries(Vec::new()), &[], at(1, 3)).await?;
            many_at_once(&store, &s, (&due(&three), &due(&x_and_m))).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Commits `facts` as the space's step number `number`, after the one before it, with one entry
/// of its own by `author`, and holds that it landed: the first step of a clause, or its second.
async fn landed<L: Ledger>(
    store: &L,
    (space, era, author): (&Space, store::Era, &kernel::shape::parties::Author),
    number: u64,
    facts: Vec<Fact>,
) -> Result<(), String> {
    let (before, id) = if number == 1 {
        (EMPTY, "a")
    } else {
        (at(1, number - 1), "b")
    };
    let made = vec![entry(at(1, number), 1, author, id, id.as_bytes())];
    judge::landed(
        &commit(store, step(space, era, before, made, facts)).await,
        at(1, number),
    )
}

/// Holds that a read by the start of an id answers each fact whose id begins with it, once, in the
/// order of their ids.
///
/// Five facts: `role b`, `role a`, `roles`, `rolex` and `task 1`; a read by `role ` finds `role a`
/// and `role b`, in that order, and none of the others; a read by `none ` finds nothing. A second
/// step moves `role a`: the read finds it at its new state.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_the_start_of_an_id_answers_the_facts_whose_ids_begin_with_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByTheStartOfAnIdAnswersTheFactsWhoseIdsBeginWithIt;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let p = author("p");
            let facts = ["role b", "role a", "roles", "rolex", "task 1"]
                .map(|name| fact(name, name.as_bytes(), Keys::default()))
                .to_vec();
            landed(&store, (&s, era, &p), 1, facts).await?;
            let by = |start: &str| By::Begins(start.to_owned());
            found(
                &store,
                &s,
                by("role "),
                &[("role a", b"role a"), ("role b", b"role b")],
            )
            .await?;
            found(&store, &s, by("none "), &[]).await?;
            let moved = vec![fact("role a", b"role a moved", Keys::default())];
            landed(&store, (&s, era, &p), 2, moved).await?;
            found(
                &store,
                &s,
                by("role "),
                &[("role a", b"role a moved"), ("role b", b"role b")],
            )
            .await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a read by party answers each fact whose envelope names the party, once.
///
/// Three facts name two parties, one of them both; a read by each party finds its facts once,
/// and a third party finds none. A second step moves the fact that named both to name one, and
/// moves a fact onto a party it did not name: the first no longer finds what left it, and finds
/// what came to it. A read by a party and the start of an id finds, of what the party's read
/// finds, those whose ids begin with it, in the order of their ids: `f` finds all of one's, `f3`
/// the one, `f2x` and `g` none, the empty start all, another party's none; the edges
/// `starts::edges` holds; a fact naming a thousand seats' selection, found by it alone
/// (`selected::many_seats`); and a plan's two facts (`planned::plans`).
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_party_answers_the_facts_that_name_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByPartyAnswersTheFactsThatNameIt;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let [one, two, three] = ["one", "two", "three"].map(|point| Party::Seat(seat(point)));
            let p = author("p");
            let facts = vec![
                naming("f1", b"f1", vec![one.clone()]),
                naming("f2", b"f2", vec![one.clone(), two.clone()]),
                naming("f3", b"f3", vec![two.clone()]),
            ];
            landed(&store, (&s, era, &p), 1, facts).await?;
            let by = |party: &Party| By::Party(party.clone());
            found(&store, &s, by(&one), &[("f1", b"f1"), ("f2", b"f2")]).await?;
            found(&store, &s, by(&two), &[("f2", b"f2"), ("f3", b"f3")]).await?;
            found(&store, &s, by(&three), &[]).await?;
            let moved = vec![
                naming("f2", b"f2 moved", vec![two.clone()]),
                naming("f3", b"f3 moved", vec![two.clone(), one.clone()]),
            ];
            landed(&store, (&s, era, &p), 2, moved).await?;
            found(&store, &s, by(&one), &[("f1", b"f1"), ("f3", b"f3 moved")]).await?;
            let twos = [("f2", b"f2 moved".as_slice()), ("f3", b"f3 moved")];
            found(&store, &s, by(&two), &twos).await?;
            found(&store, &s, by(&three), &[]).await?;
            let starting = |party: &Party, start: &str| By::PartyBegins {
                party: party.clone(),
                start: start.to_owned(),
            };
            let ones = [("f1", b"f1".as_slice()), ("f3", b"f3 moved")];
            found(&store, &s, starting(&one, "f"), &ones).await?;
            found(&store, &s, starting(&one, ""), &ones).await?;
            found(&store, &s, starting(&one, "f3"), &[("f3", b"f3 moved")]).await?;
            found(&store, &s, starting(&one, "f2x"), &[]).await?;
            found(&store, &s, starting(&one, "g"), &[]).await?;
            found(&store, &s, starting(&three, "f"), &[]).await?;
            starts::edges(&store, (&s, era, &p), &one).await?;
            selected::many_seats(&store, (&s, era, &p)).await?;
            planned::plans(&store, (&s, era, &p)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// The points the seats and prefixes of the fixed set are at: paths, a path that only shares
/// first letters with another, an empty point, a leading and a trailing `/`, numbered points of
/// the types `r1` and `r2/9`, one with a leading zero, one with a sign, an empty number, a type
/// with no `/`, a text under a number, and numbers at and past the largest a store's integer
/// holds.
const POINTS: [&str; 26] = [
    "x",
    "x/y",
    "x/y/z",
    "xy",
    "x/z",
    "",
    "/x",
    "x/",
    "x//y",
    "r1",
    "r1/0",
    "r1/1",
    "r1/2",
    "r1/3",
    "r1/4",
    "r1/03",
    "r1/+1",
    "r1/",
    "r11",
    "r1/2/w",
    "r2/9",
    "r2/9/1",
    "r2/9/a",
    "r1/9223372036854775806",
    "r1/9223372036854775808",
    "r1/18446744073709551615",
];

/// The ranges of the intervals of the fixed set: empty, of one point, two that touch, nested,
/// whole, and up to the largest number a store's integer holds.
const RANGES: [(u64, u64); 12] = [
    (0, 0),
    (0, 1),
    (1, 2),
    (1, 3),
    (3, 5),
    (2, 4),
    (0, 8),
    (6, 8),
    (4, 4),
    (1, 1 << 62),
    (1 << 62, (1 << 63) - 1),
    ((1 << 63) - 2, (1 << 63) - 1),
];

/// The types of the intervals of the fixed set: a numbered type, one with a `/`, a path, and a
/// numbered point.
const TYPES: [&str; 4] = ["r1", "r2/9", "x", "r1/2"];

/// Returns the seat of a role at a point.
fn at_point(home: &str, role: &str, point: &str) -> Region {
    Region::Seat(Seat {
        space: space(home),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    })
}

/// Returns the seats of a role under a prefix.
fn under(home: &str, role: &str, prefix: &str) -> Region {
    Region::Prefix {
        space: space(home),
        role: Name(role.to_owned()),
        prefix: Name(prefix.to_owned()),
    }
}

/// Returns the numbered points of a type of a role from `from` up to and not including `to`.
fn slots(home: &str, role: &str, within: &str, (from, to): (u64, u64)) -> Region {
    Region::Interval {
        space: space(home),
        role: Name(role.to_owned()),
        within: Name(within.to_owned()),
        from,
        to,
    }
}

/// Returns every seat of a role.
fn every(home: &str, role: &str) -> Region {
    Region::All {
        space: space(home),
        role: Name(role.to_owned()),
    }
}

/// Returns the fixed set: in space `a` and role `room`, a seat and a prefix at each point, an
/// interval of each type over each range, two intervals more, and every seat; and one of each
/// kind in space `b` or role `lock`.
fn fixed() -> Vec<Region> {
    let mut set = Vec::new();
    for point in POINTS {
        set.push(at_point("a", "room", point));
        set.push(under("a", "room", point));
    }
    for within in TYPES {
        for range in RANGES {
            set.push(slots("a", "room", within, range));
        }
    }
    set.extend([
        slots("a", "room", "x0", (1, 3)),
        slots("a", "room", "r1", (2, (1 << 62) + 2)),
        every("a", "room"),
        at_point("b", "room", "x"),
        at_point("a", "lock", "x"),
        under("a", "lock", "x"),
        slots("b", "room", "r1", (0, 8)),
        every("b", "room"),
        every("a", "lock"),
    ]);
    set
}

/// Returns what each fact of the clause covers, by its id: the fact `f<n>` covers the region of
/// the fixed set `shift` places after the `n`th, and the fact `two` a seat and an interval.
fn held(set: &[Region], shift: usize) -> Vec<(String, Vec<Region>)> {
    let mut held: Vec<(String, Vec<Region>)> = (0..set.len())
        .map(|n| {
            let covered = set.get((n + shift) % set.len()).cloned();
            (format!("f{n:03}"), covered.into_iter().collect())
        })
        .collect();
    held.push((
        "two".to_owned(),
        vec![
            at_point("a", "room", "x/y"),
            slots("a", "room", "r2/9", (3, 5)),
        ],
    ));
    held
}

/// Returns the facts of a step, each covering what `held` says and written as its id with a
/// prefix of its space's.
fn covering(held: &[(String, Vec<Region>)], tag: &str) -> Vec<Fact> {
    held.iter()
        .map(|(id, regions)| {
            let keys = Keys {
                regions: regions.clone(),
                ..Keys::default()
            };
            let named = format!("{tag}{id}");
            fact(&named, named.as_bytes(), keys)
        })
        .collect()
}

/// Holds that a read by each region of the set answers the facts of `held` one of whose regions
/// overlaps it, as the kernel says.
async fn every_pair<L: Ledger>(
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

/// Holds that a read by region answers each fact one of whose regions overlaps it, as the
/// kernel's `seats::region::overlaps` says, for every pair of a fixed set of the four kinds of
/// region, and after each fact moves to another region.
///
/// The fixed set holds 109 regions (§3.1): in one space and role, a seat and a prefix at each of
/// 26 points (paths; `x` beside `xy`, which shares only its first letters; an empty point; a
/// leading, a trailing and a doubled `/`; numbered points, among them one with a leading zero,
/// one with a sign, an empty number, and numbers at and past the largest a store's integer
/// holds), an interval of each of four types over each of twelve ranges (empty, of one point,
/// two that touch, nested, up to 2^63 - 1; the types a numbered type, one with a `/` that is
/// a prefix's child, a path, and a numbered point), an interval of the type `x0`, which is the
/// prefix `x` and a `0` and lies under no prefix of the set but its own, and one of `r1` from 2
/// up past 2^62, which holds low points and the root of the tree an index keeps intervals in,
/// and every seat of the role; and a region of each kind in another space or another role. One step writes a fact covering each region of
/// the set, and one covering two; another space writes the same facts under other ids. A read
/// by each region of the set finds exactly the facts the kernel's function says overlap it, and
/// nothing of the other space. A second step moves each fact onto the next region, and every
/// read is made again.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_region_answers_the_facts_whose_regions_overlap<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let (set, p) = (fixed(), author("p"));
            let written = |at, id: &str| vec![entry(at, 1, &p, id, id.as_bytes())];
            let first = step(
                &a,
                era,
                EMPTY,
                written(at(1, 1), "covered"),
                covering(&held(&set, 0), ""),
            );
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let b = space("b");
            let other = step(
                &b,
                era,
                EMPTY,
                written(at(1, 1), "covered"),
                covering(&held(&set, 0), "b-"),
            );
            judge::landed(&commit(&store, other).await, at(1, 1))?;
            every_pair(&store, &a, &set, &held(&set, 0)).await?;
            let moved = step(
                &a,
                era,
                at(1, 1),
                written(at(1, 2), "moved"),
                covering(&held(&set, 1), ""),
            );
            judge::landed(&commit(&store, moved).await, at(1, 2))?;
            every_pair(&store, &a, &set, &held(&set, 1)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
