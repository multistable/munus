// SPDX-License-Identifier: Apache-2.0
//! The reads of what steps carried beside their entries and facts: what a seat's head was served,
//! the facts ever keyed at a region, the last work under a hold, the ids that count in one group
//! of a measure, and the content kept with each of some entries. Each is one statement, at the head
//! it is read at, as every read of a step is: the places of a read of contents travel as two arrays,
//! numbered in their order, so a place named twice is answered twice.
//!
//! A count reads each id a fact states in the group, with the time it began to count and the fact
//! that states it, and counts each id once by the kernel's own window, `measure::within`, so that
//! what a window holds is said in one place, the kernel's.

// jscpd:ignore-start: each store reads the port's groups in the kernel's words, as the embedded store does
use std::collections::BTreeSet;

use kernel::ledger::measure;
use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use kernel::shape::turn::Served;
// jscpd:ignore-end
use store::kept::cover::cover;
use store::kept::form;
use store::kept::keys::{self, natural, number};
use store::{Begun, Contents, Counted, Error, SeatHead, Work};
use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use super::{HEAD, JOINED, headed};
use crate::Postgres;
use crate::fault::{column, fault, text};

/// What a seat's head was served, in the order of its places.
const SERVED: &str = "found.word, found.fact {JOINED}
    LEFT JOIN LATERAL (SELECT word, fact, place FROM {s}.served
        WHERE space = $1 AND seat = $2) AS found ON true
    ORDER BY found.place";

/// How many facts were ever keyed at exactly a region.
const BEGUN: &str = "(SELECT count(*) FROM {s}.begun WHERE space = $1 AND region = $2) {JOINED}";

/// When the last work under a hold came.
const WORKED: &str = "(SELECT at FROM {s}.worked WHERE space = $1 AND hold = $2) {JOINED}";

/// Each id that counts in one group of a measure, with the time it began to and its fact.
const COUNTED: &str = "found.once, found.since, found.fact {JOINED}
    LEFT JOIN LATERAL (SELECT once, since, fact FROM {s}.counted
        WHERE space = $1 AND measure = $2 AND grouped = $3) AS found ON true";

/// The content kept with the entry at each of some places, their revisions and their generations, by
/// the number of each place in the order named, from 1.
const CONTENTS: &str = "found.place, found.content {JOINED}
    LEFT JOIN LATERAL (SELECT asked.place, content.content
        FROM unnest($2::int8[], $3::int8[]) WITH ORDINALITY AS asked(revision, generation, place)
        JOIN {s}.entry ON entry.space = $1 AND entry.revision = asked.revision
            AND entry.generation = asked.generation
        JOIN {s}.content ON content.space = entry.space AND content.revision = entry.revision)
        AS found ON true
    ORDER BY found.place";

impl Postgres {
    /// Returns the rows of a read whose columns after the era and the head `body` names, with
    /// the space as its first parameter and `named` after it.
    pub(super) async fn carried(
        &self,
        space: &Space,
        body: &str,
        named: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<Vec<Row>, Error> {
        let kept = keys::space(space).as_bytes().to_vec();
        let mut parameters: Vec<(&(dyn ToSql + Sync), Type)> = vec![(&kept, Type::BYTEA)];
        parameters.extend_from_slice(named);
        let statement = self.sql(&format!("{HEAD}, {}", body.replace("{JOINED}", JOINED)));
        let client = self.client().await?;
        client
            .query_typed(&statement, &parameters)
            .await
            .map_err(fault)
    }

    /// Returns what a seat's head was served, in the order of its places.
    pub(super) async fn seat_head(&self, space: &Space, seat: &Seat) -> Result<SeatHead, Error> {
        let kept = keys::seat(seat).into_bytes();
        let rows = self.carried(space, SERVED, &[(&kept, Type::BYTEA)]).await?;
        let (era, head) = headed(rows.first())?;
        let mut served = Vec::new();
        for row in &rows {
            let (word, fact): (Option<Vec<u8>>, Option<Vec<u8>>) =
                (column(row, 4)?, column(row, 5)?);
            if let Some((word, fact)) = word.zip(fact) {
                served.push(Served {
                    seat: seat.clone(),
                    word: keys::item_of(&text(word)?)?,
                    fact: Id(text(fact)?),
                });
            }
        }
        Ok(SeatHead { era, head, served })
    }

    /// Returns how many facts were ever keyed at exactly a region.
    pub(super) async fn keyed_at(&self, space: &Space, region: &Region) -> Result<Begun, Error> {
        cover(region)?;
        let kept = keys::region(region).into_bytes();
        let rows = self.carried(space, BEGUN, &[(&kept, Type::BYTEA)]).await?;
        let (era, head) = headed(rows.first())?;
        let count: i64 = rows.first().map_or(Ok(0), |row| column(row, 4))?;
        Ok(Begun {
            era,
            head,
            count: natural(count)?,
        })
    }

    /// Returns when the last work under a hold came.
    pub(super) async fn work(&self, space: &Space, hold: &Id) -> Result<Work, Error> {
        let kept = hold.0.as_bytes();
        let rows = self.carried(space, WORKED, &[(&kept, Type::BYTEA)]).await?;
        let (era, head) = headed(rows.first())?;
        let at: Option<i64> = rows.first().map_or(Ok(None), |row| column(row, 4))?;
        let at = at.map(natural).transpose()?.map(Time);
        Ok(Work { era, head, at })
    }

    /// Returns how many ids count in one group of a measure over live facts, those whose time the
    /// window holds at `now` as the kernel holds it, what one fact counts left out.
    // jscpd:ignore-start: each store counts each id once by the kernel's window, as the embedded store does; one helper for both would be the port's
    pub(super) async fn ids(
        &self,
        space: &Space,
        (named, group): (&Measure, &[Grouped]),
        (window, now): (Option<Window>, Time),
        without: Option<&Id>,
    ) -> Result<Counted, Error> {
        form::window(window.unwrap_or(Window::Rolling(now)), now)?;
        let (measure, grouped) = (named.name.0.as_bytes(), keys::group(group).into_bytes());
        let parameters: [(&(dyn ToSql + Sync), Type); 2] =
            [(&measure, Type::BYTEA), (&grouped, Type::BYTEA)];
        let rows = self.carried(space, COUNTED, &parameters).await?;
        let (era, head) = headed(rows.first())?;
        let without = without.map(|id| id.0.as_bytes());
        let mut ids = BTreeSet::new();
        for row in &rows {
            let once: Option<Vec<u8>> = column(row, 4)?;
            let since: Option<i64> = column(row, 5)?;
            let fact: Option<Vec<u8>> = column(row, 6)?;
            let Some(((once, since), fact)) = once.zip(since).zip(fact) else {
                continue;
            };
            let since = Time(natural(since)?);
            let inside = window.is_none_or(|window| measure::within(window, now, since));
            if inside && without != Some(fact.as_slice()) {
                ids.insert(once);
            }
        }
        let count = u64::try_from(ids.len()).map_err(|_| Error::TooLarge)?;
        Ok(Counted { era, head, count })
    }
    // jscpd:ignore-end

    /// Returns the content kept with the entry at each place of `at`, its generation and its
    /// revision, in that order: none where no entry of that generation is at that revision.
    pub(super) async fn kept_contents(
        &self,
        space: &Space,
        at: &[Bookmark],
    ) -> Result<Contents, Error> {
        let mut revisions = Vec::with_capacity(at.len());
        let mut generations = Vec::with_capacity(at.len());
        for place in at {
            revisions.push(number(place.revision.0)?);
            generations.push(number(place.generation.0)?);
        }
        let parameters: [(&(dyn ToSql + Sync), Type); 2] = [
            (&revisions, Type::INT8_ARRAY),
            (&generations, Type::INT8_ARRAY),
        ];
        let rows = self.carried(space, CONTENTS, &parameters).await?;
        let (era, head) = headed(rows.first())?;
        let mut contents = vec![None; at.len()];
        for row in &rows {
            let (place, content): (Option<i64>, Option<Vec<u8>>) =
                (column(row, 4)?, column(row, 5)?);
            if let Some((place, content)) = place.zip(content) {
                let index = usize::try_from(natural(place)?)
                    .ok()
                    .and_then(|place| place.checked_sub(1))
                    .ok_or(Error::Unreadable)?;
                *contents.get_mut(index).ok_or(Error::Unreadable)? = Some(content);
            }
        }
        Ok(Contents {
            era,
            head,
            contents,
        })
    }
}
