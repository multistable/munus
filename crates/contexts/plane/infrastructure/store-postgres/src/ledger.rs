// SPDX-License-Identifier: Apache-2.0
//! The group of a step on Postgres: the reads by id, by party, by due time and by overlap of
//! regions, and the read of one group of a measure over a window, each with the era and the head
//! it was read at; the reads of what steps carried (`carried`) and of the turns (`turns`); the
//! store's time; and the commit, which `commit` holds.
//!
//! Each read, and the read of a measure, is one statement, which sees one snapshot, so the era, the
//! head and the rows it gives are of one revision (§8.3): the era and the head joined to what is
//! found, a row of the era and head alone where nothing is; a read by overlap joins every search
//! it makes (`cover`) into that one statement. Keys order by their bytes:
//! a read by party or by the ids of facts answers in the order of the facts' ids, a read by the ids
//! of entries in the order of the entries' revisions, a read by due time the earliest first, and a
//! read by overlap in the order of the ids, each fact once. A read by ids asks for them all in the
//! one statement, as an array, so an id named twice finds its rows once.
//!
//! The read of one group over a window takes every amount appended to the group, each at the
//! time of its step's last entry and in the order of the steps, and sums them by the kernel's own
//! function, so that what a window holds is said in one place, the kernel's.

use kernel::ledger::measure;
use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use store::kept::form::{self, standing};
use store::kept::keys::{self, natural, number};
use store::{
    Begun, By, Commit, Contents, Counted, Era, Error, Ledger, Read, Row, SeatHead, Step, Summed,
    TurnBy, Turns, Work,
};
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::commit;
use crate::cover::{Value, overlapping, overlapping_begins};
use crate::fault::{column, fault, text};

mod carried;
mod turns;

#[cfg(test)]
mod tests;

/// The era and the space's head, the head of every read.
const HEAD: &str = "SELECT era.era, head.generation, head.revision, head.time";

/// The era and the space's head, joined to what a read finds.
const JOINED: &str = "FROM {s}.era LEFT JOIN {s}.head ON head.space = $1";

/// The facts under any of some ids, in the order of their ids.
const BY_FACTS: &str = "LEFT JOIN {s}.fact AS found ON found.space = $1 AND found.id = ANY($2)
    ORDER BY found.id";

/// The entries under any of some ids, of whichever author, in the order of their revisions.
const BY_ENTRIES: &str = "LEFT JOIN LATERAL (SELECT id, written, revision FROM {s}.entry
        WHERE space = $1 AND id = ANY($2)) AS found ON true
    ORDER BY found.revision";

/// The facts whose envelope names a party, in the order of their ids.
const BY_PARTY: &str = "LEFT JOIN LATERAL (SELECT fact.id, fact.written FROM {s}.fact_party
        JOIN {s}.fact ON fact.space = fact_party.space AND fact.id = fact_party.fact
        WHERE fact_party.space = $1 AND fact_party.party = $2) AS found ON true
    ORDER BY found.id";

/// The facts whose envelope names a party and whose id begins with a text, in the order of their
/// ids: a range of the party's index, since every id that begins with the start sorts at or after
/// it and before it followed by the byte 0xFF, which no text in UTF-8 holds. Each fact is read by
/// its key from the row of the party's index that names it, a subquery for each, which the server
/// never joins otherwise: estimating the range at thousands of rows, it read the space's facts
/// whole to join them.
pub(crate) const BY_PARTY_BEGINS: &str = "LEFT JOIN LATERAL (SELECT fact_party.fact AS id,
            (SELECT fact.written FROM {s}.fact
                WHERE fact.space = fact_party.space AND fact.id = fact_party.fact) AS written
        FROM {s}.fact_party
        WHERE fact_party.space = $1 AND fact_party.party = $2
            AND fact_party.fact >= $3 AND fact_party.fact < $3 || '\\xff'::bytea) AS found ON true
    ORDER BY found.id";

/// The facts whose due time has come by a time, the earliest first.
pub(crate) const BY_DUE: &str = "LEFT JOIN LATERAL (SELECT id, written, due FROM {s}.fact
        WHERE space = $1 AND due <= $2) AS found ON true
    ORDER BY found.due";

/// The facts whose id begins with a text, in the order of their ids: a range of the key, since
/// every id that begins with the start sorts at or after it and before it followed by the byte
/// 0xFF, which no text in UTF-8 holds.
const BY_BEGINS: &str = "LEFT JOIN LATERAL (SELECT id, written FROM {s}.fact
        WHERE space = $1 AND id >= $2 AND id < $2 || '\\xff'::bytea) AS found ON true
    ORDER BY found.id";

/// Every amount appended to one group of a measure, at its time, in the order of the steps.
const APPENDED: &str = "LEFT JOIN LATERAL (SELECT time, amount, revision, place FROM {s}.appended
        WHERE space = $1 AND measure = $2 AND grouped = $3) AS added ON true
    ORDER BY added.revision, added.place";

/// Returns the template of a read whose rows the body given finds: the era and the head, joined to
/// each row's id and what was written of it.
pub(crate) fn reading(body: &str) -> String {
    format!("{HEAD}, found.id, found.written {JOINED} {body}")
}

impl Ledger for Postgres {
    async fn read(&self, space: &Space, by: By) -> Result<Read, Error> {
        let kept = keys::space(space).as_bytes().to_vec();
        let (body, values): (String, Vec<Value>) = match &by {
            By::Facts(ids) => (BY_FACTS.to_owned(), vec![keyed(ids)]),
            By::Entries(ids) => (BY_ENTRIES.to_owned(), vec![keyed(ids)]),
            By::Party(party) => (
                BY_PARTY.to_owned(),
                vec![Value::Key(keys::party(party).into_bytes())],
            ),
            By::Due(time) => (BY_DUE.to_owned(), vec![Value::Number(number(time.0)?)]),
            By::Region(region) => overlapping(region)?,
            By::RegionBegins { region, start } => overlapping_begins(region, start)?,
            By::PartyBegins { party, start } => (
                BY_PARTY_BEGINS.to_owned(),
                vec![
                    Value::Key(keys::party(party).into_bytes()),
                    Value::Key(start.as_bytes().to_vec()),
                ],
            ),
            By::Begins(start) => (
                BY_BEGINS.to_owned(),
                vec![Value::Key(start.as_bytes().to_vec())],
            ),
        };
        let statement = self.sql(&reading(&body));
        let mut parameters: Vec<(&(dyn ToSql + Sync), Type)> = vec![(&kept, Type::BYTEA)];
        parameters.extend(values.iter().map(Value::parameter));
        let client = self.client().await?;
        let rows = client
            .query_typed(&statement, &parameters)
            .await
            .map_err(fault)?;
        drop(client);
        let (era, head) = headed(rows.first())?;
        let mut found = Vec::new();
        for row in &rows {
            let (id, written): (Option<Vec<u8>>, Option<Vec<u8>>) =
                (column(row, 4)?, column(row, 5)?);
            if let Some((id, written)) = id.zip(written) {
                found.push(Row {
                    id: Id(text(id)?),
                    written,
                });
            }
        }
        Ok(Read {
            era,
            head,
            rows: found,
        })
    }

    async fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> Result<Summed, Error> {
        form::window(window, now)?;
        let kept = keys::space(space).as_bytes().to_vec();
        let (named, grouped) = (measure.name.0.as_bytes(), keys::group(group).into_bytes());
        let statement = self.sql(&format!(
            "{HEAD}, added.time, added.amount {JOINED} {APPENDED}"
        ));
        let client = self.client().await?;
        let rows = client
            .query_typed(
                &statement,
                &[
                    (&kept, Type::BYTEA),
                    (&named, Type::BYTEA),
                    (&grouped, Type::BYTEA),
                ],
            )
            .await
            .map_err(fault)?;
        drop(client);
        let (era, head) = headed(rows.first())?;
        let mut appended = Vec::new();
        for row in &rows {
            let (time, amount): (Option<i64>, Option<i64>) = (column(row, 4)?, column(row, 5)?);
            if let Some((time, amount)) = time.zip(amount) {
                appended.push((Time(natural(time)?), amount));
            }
        }
        let amounts = measure::held(&appended, window, now);
        Ok(Summed { era, head, amounts })
    }

    async fn served(&self, space: &Space, seat: &Seat) -> Result<SeatHead, Error> {
        self.seat_head(space, seat).await
    }

    async fn begun(&self, space: &Space, region: &Region) -> Result<Begun, Error> {
        self.keyed_at(space, region).await
    }

    async fn worked(&self, space: &Space, hold: &Id) -> Result<Work, Error> {
        self.work(space, hold).await
    }

    // jscpd:ignore-start: each store states the port's call as the port states it, as the embedded store does
    async fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> Result<Counted, Error> {
        self.ids(space, group, (window, now), without).await
    }
    // jscpd:ignore-end

    async fn turns(&self, space: &Space, by: TurnBy) -> Result<Turns, Error> {
        self.found(space, &by).await
    }

    async fn contents(&self, space: &Space, at: &[Bookmark]) -> Result<Contents, Error> {
        self.kept_contents(space, at).await
    }

    async fn time(&self) -> Result<Time, Error> {
        self.now().await
    }

    async fn commit(&self, step: Step) -> Result<Commit, Error> {
        commit::commit(self, &step).await
    }
}

/// Returns the ids `ids` as one parameter, an array of their bytes.
fn keyed(ids: &[Id]) -> Value {
    Value::Keys(ids.iter().map(|id| id.0.as_bytes().to_vec()).collect())
}

/// Returns the era and the space's head a read's first row gives.
///
/// # Errors
///
/// [`Error::Unreadable`] when the read gave no row, which is a store without its era, or a number
/// that does not read back.
fn headed(
    row: Option<&tokio_postgres::Row>,
) -> Result<(Era, kernel::shape::ledger::Bookmark), Error> {
    let Some(row) = row else {
        return Err(Error::Unreadable);
    };
    let era = Era(natural(column(row, 0)?)?);
    let generation: Option<i64> = column(row, 1)?;
    let revision: Option<i64> = column(row, 2)?;
    let time: Option<i64> = column(row, 3)?;
    let kept = generation
        .zip(revision)
        .zip(time)
        .map(|((generation, revision), time)| (generation, revision, time));
    Ok((era, standing(kept)?.at))
}
