// SPDX-License-Identifier: Apache-2.0
//! The group of a step on the embedded store: the reads by id, by party and by overlap of
//! regions, and the read of one group of a measure over a window, each in one transaction that
//! gives the era and the head it was read at, as `commit` reads them; the store's time; and the
//! commit, which `commit` holds.
//!
//! A read's first statement fixes what the transaction sees, so the era, the head and the rows
//! it gives are of one revision (§8.3). In memory a read holds a writer's commit until it ends.
//! A read by overlap answers each fact one of whose regions overlaps the region asked, each once,
//! as `cover` finds them. A read by due time answers each fact of the space whose due time has
//! come by the time asked, by `courier`'s statement; a time not below 2^63 is refused before the
//! transaction.
//!
//! The read of one group over a window takes every amount appended to the group, each at the
//! time of its step's last entry and in the order of the steps, and sums them by the kernel's own
//! function, so that what a window holds is said in one place, the kernel's.
//!
//! The reads of what a step carries are each one transaction too: what a seat's head was served,
//! in the order of its places; how many facts were ever keyed at exactly a region, counted by the
//! index on the space and the region, so it costs the facts begun there and never every fact; and
//! when the last work under a hold came; and the content kept with the entry at a place, of that
//! generation alone. So is the read of one group of a measure over live facts,
//! which reads what counts in the group and holds each to the window as the reference model holds
//! it, by the kernel's `ledger::measure::within`: a fact that began after the time read counts, as
//! the model counts it, which `ledger::measure::holds` for a measure over a window does not. The
//! read of the turns is `turns`'.

use std::collections::BTreeSet;

use kernel::ledger::measure;
use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use kernel::shape::turn::Served;
use rusqlite::{Connection, OptionalExtension, Params, Transaction, TransactionBehavior, params};
use store::kept::{cover as kept_cover, form};
use store::{
    Begun, By, Commit, Content, Counted, Era, Error, Ledger, Read, Row, SeatHead, Step, Summed,
    TurnBy, Turns, Work,
};

use crate::commit::{self, era, head};
use crate::fault::fault;
use crate::keys::{self, number};
use crate::{Clock, Embedded};
use crate::{courier, cover, turns};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the statements run at the first poll and not at the call, so each body is async with nothing to await"
)]
impl<C: Clock> Ledger for Embedded<C> {
    async fn read(&self, space: &Space, by: By) -> Result<Read, Error> {
        read(&mut self.connection(), space, by)
    }

    async fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> Result<Summed, Error> {
        sum(&mut self.connection(), space, (measure, group), window, now)
    }

    async fn served(&self, space: &Space, seat: &Seat) -> Result<SeatHead, Error> {
        served(&mut self.connection(), space, seat)
    }

    async fn begun(&self, space: &Space, region: &Region) -> Result<Begun, Error> {
        begun(&mut self.connection(), space, region)
    }

    async fn worked(&self, space: &Space, hold: &Id) -> Result<Work, Error> {
        worked(&mut self.connection(), space, hold)
    }

    async fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> Result<Counted, Error> {
        let mut connection = self.connection();
        counted(&mut connection, space, group, (window, now), without)
    }

    async fn turns(&self, space: &Space, by: TurnBy) -> Result<Turns, Error> {
        if let TurnBy::Key(_, incarnation, _) = &by {
            number(incarnation.0)?;
        }
        let read = |at: &Transaction<'_>| turns::found_by(at, space, &by);
        let (era, head, turns) = at_head(&mut self.connection(), space, read)?;
        Ok(Turns { era, head, turns })
    }

    async fn content(&self, space: &Space, at: Bookmark) -> Result<Content, Error> {
        let place = (number(at.generation.0)?, number(at.revision.0)?);
        let read = |at: &Transaction<'_>| kept_content(at, space, place);
        let (era, head, content) = at_head(&mut self.connection(), space, read)?;
        Ok(Content { era, head, content })
    }

    async fn time(&self) -> Result<Time, Error> {
        self.now()
    }

    async fn commit(&self, step: Step) -> Result<Commit, Error> {
        commit::commit(&mut self.connection(), &step)
    }
}

/// Reads a space by an index, in one transaction, with the era and the head it was read at.
fn read(connection: &mut Connection, space: &Space, by: By) -> Result<Read, Error> {
    let due_by = match &by {
        By::Due(time) => Some(number(time.0)?),
        By::Fact(_) | By::Entry(_) | By::Party(_) | By::Region(_) | By::Begins(_) => None,
    };
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let era = era(&at)?;
    let head = head(&at, space)?.at;
    let kept = keys::space(space);
    let rows = match by {
        By::Fact(id) => rows(
            &at,
            "SELECT id, written FROM fact WHERE space = ?1 AND id = ?2",
            params![kept, id.0],
        )?,
        By::Entry(id) => rows(
            &at,
            "SELECT id, written FROM entry WHERE space = ?1 AND id = ?2 ORDER BY revision",
            params![kept, id.0],
        )?,
        By::Party(party) => rows(
            &at,
            "SELECT fact.id, fact.written FROM fact_party JOIN fact
                 ON fact.space = fact_party.space AND fact.id = fact_party.fact
             WHERE fact_party.space = ?1 AND fact_party.party = ?2 ORDER BY fact.id",
            params![kept, keys::party(&party)],
        )?,
        By::Region(region) => overlapping(&at, kept, &region)?,
        By::Due(_) => rows(&at, courier::DUE_IN_SPACE, params![kept, due_by])?,
        By::Begins(start) => rows(
            &at,
            "SELECT id, written FROM fact
             WHERE space = ?1 AND substr(CAST(id AS BLOB), 1, length(CAST(?2 AS BLOB))) = CAST(?2 AS BLOB)
             ORDER BY CAST(id AS BLOB)",
            params![kept, start],
        )?,
    };
    at.commit().map_err(fault)?;
    Ok(Read { era, head, rows })
}

/// Reads one group of a measure over a window at `now`, in one transaction, with the era and the
/// head it was read at: every amount appended to the group, at its time and in the order of the
/// steps, summed by the kernel's own function.
fn sum(
    connection: &mut Connection,
    space: &Space,
    (named, group): (&Measure, &[Grouped]),
    window: Window,
    now: Time,
) -> Result<Summed, Error> {
    form::window(window, now)?;
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let era = era(&at)?;
    let head = head(&at, space)?.at;
    let rows = {
        let mut appended = at
            .prepare(
                "SELECT time, amount FROM appended
                 WHERE space = ?1 AND measure = ?2 AND grouped = ?3 ORDER BY revision, place",
            )
            .map_err(fault)?;
        let found = appended
            .query_map(
                params![keys::space(space), named.name.0, keys::group(group)],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(fault)?;
        found
            .map(|row| {
                let (time, amount) = row.map_err(fault)?;
                Ok((Time(keys::natural(time)?), amount))
            })
            .collect::<Result<Vec<_>, Error>>()?
    };
    at.commit().map_err(fault)?;
    let sum = measure::summed(&rows, window, now);
    Ok(Summed { era, head, sum })
}

/// Runs `read` in one transaction, and returns what it gave with the era and the head it was read
/// at.
fn at_head<T>(
    connection: &mut Connection,
    space: &Space,
    read: impl FnOnce(&Transaction<'_>) -> Result<T, Error>,
) -> Result<(Era, Bookmark, T), Error> {
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let era = era(&at)?;
    let head = head(&at, space)?.at;
    let found = read(&at)?;
    at.commit().map_err(fault)?;
    Ok((era, head, found))
}

/// Reads what a seat's head was served, in the order of its places.
fn served(connection: &mut Connection, space: &Space, seat: &Seat) -> Result<SeatHead, Error> {
    let (era, head, served) = at_head(connection, space, |at| {
        let mut items = at
            .prepare("SELECT word, fact FROM served WHERE space = ?1 AND seat = ?2 ORDER BY place")
            .map_err(fault)?;
        let found = items
            .query_map(params![keys::space(space), keys::seat(seat)], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(fault)?;
        found
            .map(|row| {
                let (word, fact) = row.map_err(fault)?;
                Ok(Served {
                    seat: seat.clone(),
                    word: keys::item_of(&word)?,
                    fact: Id(fact),
                })
            })
            .collect::<Result<Vec<_>, Error>>()
    })?;
    Ok(SeatHead { era, head, served })
}

/// Reads how many facts were ever keyed at exactly a region.
fn begun(connection: &mut Connection, space: &Space, region: &Region) -> Result<Begun, Error> {
    kept_cover::cover(region)?;
    let (era, head, count) = at_head(connection, space, |at| {
        at.query_row(
            "SELECT count(*) FROM begun WHERE space = ?1 AND region = ?2",
            params![keys::space(space), keys::region(region)],
            |row| row.get::<_, i64>(0),
        )
        .map_err(fault)
    })?;
    Ok(Begun {
        era,
        head,
        count: keys::natural(count)?,
    })
}

/// Reads the content kept with the entry at a place, its generation and its revision: none where
/// no entry of that generation is at that revision.
fn kept_content(
    at: &Transaction<'_>,
    space: &Space,
    (generation, revision): (i64, i64),
) -> Result<Option<Vec<u8>>, Error> {
    at.query_row(
        "SELECT content.content FROM entry JOIN content
             ON content.space = entry.space AND content.revision = entry.revision
         WHERE entry.space = ?1 AND entry.revision = ?2 AND entry.generation = ?3",
        params![keys::space(space), revision, generation],
        |row| row.get::<_, Vec<u8>>(0),
    )
    .optional()
    .map_err(fault)
}

/// Reads when the last work under a hold came.
fn worked(connection: &mut Connection, space: &Space, hold: &Id) -> Result<Work, Error> {
    let (era, head, at) = at_head(connection, space, |at| {
        at.query_row(
            "SELECT at FROM worked WHERE space = ?1 AND hold = ?2",
            params![keys::space(space), hold.0],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(fault)
    })?;
    let at = at.map(keys::natural).transpose()?.map(Time);
    Ok(Work { era, head, at })
}

/// Reads how many ids count in one group of a measure over live facts, those whose time the window
/// holds at `now` as the reference model holds it (`measure::within`), what one fact counts left out.
fn counted(
    connection: &mut Connection,
    space: &Space,
    (named, group): (&Measure, &[Grouped]),
    (window, now): (Option<Window>, Time),
    without: Option<&Id>,
) -> Result<Counted, Error> {
    form::window(window.unwrap_or(Window::Rolling(now)), now)?;
    let (era, head, stated) = at_head(connection, space, |at| {
        let mut statement = at
            .prepare(
                "SELECT once, since, fact FROM counted
                 WHERE space = ?1 AND measure = ?2 AND grouped = ?3",
            )
            .map_err(fault)?;
        let found = statement
            .query_map(
                params![keys::space(space), named.name.0, keys::group(group)],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(fault)?;
        found
            .collect::<Result<Vec<(String, i64, String)>, _>>()
            .map_err(fault)
    })?;
    let mut ids = BTreeSet::new();
    for (once, since, fact) in stated {
        let since = Time(keys::natural(since)?);
        let inside = window.is_none_or(|window| measure::within(window, now, since));
        if inside && without.is_none_or(|without| without.0 != fact) {
            ids.insert(once);
        }
    }
    let count = u64::try_from(ids.len()).map_err(|_| Error::TooLarge)?;
    Ok(Counted { era, head, count })
}

/// Returns each fact of the space one of whose regions overlaps `region`, once, in the order of
/// the ids.
fn overlapping(connection: &Connection, space: &str, region: &Region) -> Result<Vec<Row>, Error> {
    let ids = cover::overlapping(connection, space, region)?;
    let mut fact = connection.prepare(cover::FACT).map_err(fault)?;
    ids.iter()
        .map(|id| {
            fact.query_row(params![space, id], |row| {
                Ok(Row {
                    id: Id(row.get(0)?),
                    written: row.get(1)?,
                })
            })
            .map_err(fault)
        })
        .collect()
}

/// Returns the rows a query of ids and what was written of them finds.
fn rows(connection: &Connection, query: &str, keys: impl Params) -> Result<Vec<Row>, Error> {
    let mut statement = connection.prepare(query).map_err(fault)?;
    let found = statement
        .query_map(keys, |row| {
            Ok(Row {
                id: Id(row.get(0)?),
                written: row.get(1)?,
            })
        })
        .map_err(fault)?;
    found.collect::<Result<_, _>>().map_err(fault)
}
