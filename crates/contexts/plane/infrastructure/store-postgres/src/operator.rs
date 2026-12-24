// SPDX-License-Identifier: Apache-2.0
//! What the operator asks of a store on Postgres: a backup, a restore, an export and an import
//! (§9, clause 4; §1.1). Each holds the store's contents whole in memory, twice at its peak (the
//! records and their bytes), and none holds a transaction while it waits on a sink or a supply.
//!
//! A backup and an export read every record of the port's form, `store::kept::export`, in one
//! flight of one `REPEATABLE READ READ ONLY` transaction, so that they are of one snapshot, which
//! waits for a lock as long as a commit does, and write their bytes after it ends: an export as
//! `munus export`, a backup under the store's own opening, `munus postgres backup` and a line
//! feed, at format 1, never the database's own tools, so that only the port's restore begins an
//! era. A restore takes only a backup of this store,
//! and an import only an export: any other bytes are unreadable.
//!
//! A restore and an import read their supply whole and check it before anything else. Then one
//! `READ COMMITTED` transaction of two flights. The first takes the era's fence, `EXCLUSIVE` on
//! the table `head`, before any other lock, so that a commit beside it waits on the head it moves
//! and then reads the era it begins; then `EXCLUSIVE` on every other table it writes, `signal`
//! before `fact` as a keep takes them; and reads the era, and whether a space holds an entry, under
//! those locks. An import into a store that holds a ledger is refused, and an era not after the
//! store's, and nothing is written. The second flight writes: a restore puts back every table but
//! the era, the store's time and the counts of refusals, with the entries' trigger turned off
//! inside the transaction alone, since it is the one place the store removes entries; an import
//! replaces only what the store keeps beside an empty ledger. Each keeps for every count of
//! refusals the larger of the two and the later of the two times, sets the era and reads the heads.
//! Then `COMMIT` is sent alone, once every statement before it is answered: a call cut short before
//! then, by its bound on an answer or a lost connection, leaves a transaction the server can only
//! end without committing, so nothing of the store is written; one cut after it is sent and before
//! its answer comes may have landed or not, which a restore says apart ([`Stopped`]). Reads
//! beside it see the store as it was until it commits.
//!
//! A read of a backup without its restore reads and checks the supply as a restore does, and
//! takes nothing to the database: the heads, the ids and the time are the records'. A count of
//! the entries past a revision is one read of the store.
//!
//! Turning a trigger off is its table's owner's alone: a restore needs the role that owns the
//! store's tables, and with any other answers that the store is unavailable, and puts nothing back.

mod rows;

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use store::kept::export::{self, Kind, Record};
use store::kept::keys::{self, natural, number};
use store::kept::made;
use store::records::{self, Field, Format};
use store::{Backed, Era, Error, Operator, Sink, Supply};
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;

use self::rows::Filled;
use crate::Postgres;
use crate::commit::{BEGIN, lock_wait, rolled_back};
use crate::fault::{column, fault, text};
use crate::flight::{Answer, Open, Parameters, Sent, all};
use crate::handle::{Held, ends};

/// The opening of a backup's bytes, and the number of its format: the export's records, under
/// the store's own opening.
const BACKUP: Format = Format {
    opening: b"munus postgres backup\n",
    number: 1,
};

/// How many bytes a backup or an export gives its sink at once.
const CHUNK: usize = 64 * 1024;

/// The opening of a read of every record: one snapshot, which writes nothing, and waits for a lock
/// as long as a commit does ([`lock_wait`]), so that a read behind another's lock is refused by the
/// server, not cut by its bound on an answer, however long a command makes that bound.
const READING: &str = concat!(
    "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL ",
    lock_wait!()
);

/// The era's fence: the table every commit moves the head in, taken before any other.
const FENCE: &str = "LOCK TABLE {s}.head IN EXCLUSIVE MODE";

/// Every other table a restore or an import writes, `signal` before `fact` as a keep takes them,
/// and `turn` before `turn_fetched` as a pull does.
const LOCKED: &str = "LOCK TABLE {s}.signal, {s}.fact, {s}.entry, {s}.content, {s}.fact_party,
    {s}.cover_seat, {s}.cover_prefix, {s}.cover_interval, {s}.cover_every, {s}.appended,
    {s}.seat_head, {s}.served, {s}.worked, {s}.begun, {s}.counted, {s}.turn, {s}.turn_fetched,
    {s}.last_able, {s}.cursor, {s}.refusal, {s}.clock, {s}.era IN EXCLUSIVE MODE";

/// The store's era, and whether any space holds an entry.
const STANDING: &str = "SELECT era, EXISTS (SELECT 1 FROM {s}.head) FROM {s}.era";

/// The tables a restore empties before it puts back a backup's records: all but the era, the
/// store's time and the counts of refusals.
const RESTORED: [&str; 20] = [
    "head",
    "entry",
    "content",
    "fact",
    "fact_party",
    "cover_seat",
    "cover_prefix",
    "cover_interval",
    "cover_every",
    "appended",
    "seat_head",
    "served",
    "worked",
    "begun",
    "counted",
    "turn",
    "turn_fetched",
    "signal",
    "last_able",
    "cursor",
];

/// The tables an import empties: what a store keeps beside an empty ledger.
const IMPORTED: [&str; 3] = ["signal", "last_able", "cursor"];

/// Turns the entries' trigger off, inside a restore's transaction alone.
const UNTRIGGERED: &str = "ALTER TABLE {s}.entry DISABLE TRIGGER entry_never_changes";

/// Turns the entries' trigger on again, before the restore's transaction commits.
const TRIGGERED: &str = "ALTER TABLE {s}.entry ENABLE TRIGGER entry_never_changes";

/// Sets the era a restore or an import begins.
const ERA: &str = "UPDATE {s}.era SET era = $1";

/// How many entries a space holds past a revision.
const PAST: &str = "SELECT count(*) FROM {s}.entry WHERE space = $1 AND revision > $2";

/// The head of each space that holds an entry, by space.
const HEADS: &str = "SELECT space, generation, revision FROM {s}.head ORDER BY space";

/// The heads of the spaces that hold an entry, by space.
type Heads = Vec<(Space, Bookmark)>;

/// Names what puts records back: a restore of a backup, or an import of an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Put {
    /// A restore, which replaces every table but the era, the time and the counts.
    Restore,
    /// An import, into a store that holds no ledger.
    Import,
}

/// Where a restore through [`Postgres::restored`] stopped, short of its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// Before its commit was sent, or at a commit the server answered with an error: the server
    /// ends the transaction without committing it, so the store stands as it was; what the port
    /// answers.
    BeforeCommit(Error),
    /// At its commit, sent and not answered: the bound on an answer passed, or the connection or
    /// its session ended, first. Whether the store holds the backup is not known.
    AtCommit,
}

impl Stopped {
    /// Returns what the port answers for it: [`Error::Unavailable`] at a commit not answered.
    #[must_use]
    pub fn error(self) -> Error {
        match self {
            Self::BeforeCommit(error) => error,
            Self::AtCommit => Error::Unavailable,
        }
    }
}

impl From<Error> for Stopped {
    fn from(error: Error) -> Self {
        Self::BeforeCommit(error)
    }
}

impl Operator for Postgres {
    async fn backup<S: Sink + Send>(&self, into: &mut S) -> Result<Heads, Error> {
        let records = self.drained().await?;
        send(into, &records::written(&BACKUP, &records)?).await?;
        heads(&records)
    }

    async fn restore<S: Supply + Send>(&self, from: &mut S, era: Era) -> Result<Heads, Error> {
        self.restored(from, era).await.map_err(Stopped::error)
    }

    async fn export<S: Sink + Send>(&self, into: &mut S) -> Result<Heads, Error> {
        let records = self.drained().await?;
        send(into, &export::written(&records)?).await?;
        heads(&records)
    }

    async fn import<S: Supply + Send>(&self, from: &mut S, era: Era) -> Result<Heads, Error> {
        (self.put(Put::Import, from, era).await).map_err(Stopped::error)
    }

    async fn backed<S: Supply + Send>(&self, from: &mut S) -> Result<Backed, Error> {
        let records = records::read(&BACKUP, &drain(from).await?)?;
        Filled::of(&records)?;
        let ids = records
            .iter()
            .filter(|record| record.kind == Kind::Fact)
            .map(|record| match record.fields.as_slice() {
                [Field::Text(space), Field::Text(id), ..] => {
                    Ok((Space(Name(space.clone())), Id(id.clone())))
                }
                _ => Err(Error::Unreadable),
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let latest = records
            .iter()
            .filter(|record| record.kind == Kind::Time)
            .map(|record| match record.fields.as_slice() {
                [Field::Number(time)] => Ok(*time),
                _ => Err(Error::Unreadable),
            })
            .try_fold(0, |latest, time| time.map(|time| latest.max(time)))?;
        Ok(Backed {
            heads: heads(&records)?,
            made: made::counted(ids)?,
            latest: Time(latest),
        })
    }

    async fn past(&self, space: &Space, after: Revision) -> Result<u64, Error> {
        let after = number(after.0)?;
        let space = keys::space(space).as_bytes();
        let found = self
            .row(PAST, &[(&space, Type::BYTEA), (&after, Type::INT8)])
            .await?;
        natural(column(&found.ok_or(Error::Unreadable)?, 0)?)
    }
}

// jscpd:ignore-start: each store drains its supply whole and gives its sink chunks alike, as the embedded store does; one helper for both would be the port's
/// Returns every byte a supply gives, to its end.
async fn drain<S: Supply>(from: &mut S) -> Result<Vec<u8>, Error> {
    let mut all = Vec::new();
    while let Some(chunk) = from.read().await? {
        all.extend_from_slice(&chunk);
    }
    Ok(all)
}

/// Gives a sink bytes, a chunk at a time.
async fn send<S: Sink>(into: &mut S, bytes: &[u8]) -> Result<(), Error> {
    for chunk in bytes.chunks(CHUNK) {
        into.write(chunk).await?;
    }
    Ok(())
}
// jscpd:ignore-end

/// Returns the head of each space that holds an entry, by space, as the records of the heads
/// give it.
fn heads(records: &[Record]) -> Result<Heads, Error> {
    records
        .iter()
        .filter(|record| record.kind == Kind::Head)
        .map(|record| match record.fields.as_slice() {
            [
                Field::Text(space),
                Field::Number(generation),
                Field::Number(revision),
                _,
            ] => Ok((
                Space(Name(space.clone())),
                Bookmark {
                    generation: Generation(*generation),
                    revision: Revision(*revision),
                },
            )),
            _ => Err(Error::Unreadable),
        })
        .collect()
}

/// Returns what a failed statement of a restore or an import answers: a record the store's
/// tables do not take, one that repeats a key among them, is unreadable; every other failure, a
/// role that may not turn the entries' trigger off among them, is unavailable.
fn refused(failure: tokio_postgres::Error) -> Error {
    let taken = failure.code().is_some_and(|code| {
        let class = code.code().get(..2);
        *code == SqlState::CARDINALITY_VIOLATION || matches!(class, Some("22" | "23"))
    });
    if taken {
        Error::Unreadable
    } else {
        fault(failure)
    }
}

impl Postgres {
    /// Puts back what a backup holds in place of what the store holds, begins `era`, and returns
    /// each space's head after it, as the port's restore does, saying apart a failure before its
    /// commit was sent from a commit not answered.
    ///
    /// # Errors
    ///
    /// [`Stopped::BeforeCommit`] with what the port's restore answers, where the store stands as it
    /// was; [`Stopped::AtCommit`] where its commit was sent and not answered.
    pub async fn restored<S: Supply + Send>(
        &self,
        from: &mut S,
        era: Era,
    ) -> Result<Heads, Stopped> {
        self.put(Put::Restore, from, era).await
    }

    /// Returns every record the store holds, kind by kind in the export's order, read in one
    /// flight of one snapshot that writes nothing.
    async fn drained(&self) -> Result<Vec<Record>, Error> {
        let (kinds, texts): (Vec<Kind>, Vec<String>) = Kind::ALL
            .iter()
            .filter_map(|kind| rows::drained(*kind).map(|text| (*kind, self.sql(text))))
            .unzip();
        let client = self.client().await?;
        let mut open = client.open();
        let mut flight: Vec<Sent<'_, Answer>> = vec![client.fixed(READING)];
        flight.extend(texts.iter().map(|text| client.typed(text, &[])));
        flight.push(client.fixed("COMMIT"));
        let answers = all(flight).await;
        open.ended();
        drop(open);
        drop(client);
        let answers = answers
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(fault)?;
        let mut records = Vec::new();
        for (kind, rows) in kinds.iter().zip(answers.iter().skip(1)) {
            for row in rows {
                records.push(rows::record(*kind, row)?);
            }
        }
        Ok(records)
    }

    /// Puts back what a supply holds, as a restore or an import does: the era held below 2^63, the
    /// supply drained whole and read as a backup or an export, then one transaction of two
    /// flights and its commit, which begins `era`.
    async fn put<S: Supply + Send>(
        &self,
        put: Put,
        from: &mut S,
        era: Era,
    ) -> Result<Heads, Stopped> {
        let era = number(era.0)?;
        let bytes = drain(from).await?;
        let records = match put {
            Put::Restore => records::read(&BACKUP, &bytes)?,
            Put::Import => export::read(&bytes)?,
        };
        let filled = Filled::of(&records)?;
        let (fence, locked, standing) = (self.sql(FENCE), self.sql(LOCKED), self.sql(STANDING));
        let client = self.client().await?;
        let mut open = client.open();
        let flight: Vec<Sent<'_, Answer>> = vec![
            client.fixed(BEGIN),
            client.typed(&fence, &[]),
            client.typed(&locked, &[]),
            client.typed(&standing, &[]),
        ];
        let begun = all(flight).await.into_iter().collect::<Result<Vec<_>, _>>();
        let refusal = match begun {
            Ok(answers) => standing_of(answers.last().and_then(|rows| rows.first()))
                .and_then(|standing| stands(put, standing, era)),
            Err(failure) => Err(fault(failure)),
        };
        if let Err(refusal) = refusal {
            rolled_back(&client, &mut open).await?;
            return Err(refusal.into());
        }
        self.replaced(&client, &mut open, put, &filled, era).await
    }

    /// Writes the records in the second flight, sets the era and reads the heads; then, once each
    /// of them is answered, sends `COMMIT` alone, and ends the transaction `open` holds with
    /// `ROLLBACK` where one failed.
    async fn replaced(
        &self,
        client: &Held<'_>,
        open: &mut Open<'_>,
        put: Put,
        filled: &Filled,
        era: i64,
    ) -> Result<Heads, Stopped> {
        let emptied: &[&str] = match put {
            Put::Restore => &RESTORED,
            Put::Import => &IMPORTED,
        };
        let mut statements: Vec<(String, Parameters<'_>)> = Vec::new();
        if put == Put::Restore {
            statements.push((self.sql(UNTRIGGERED), Vec::new()));
        }
        for table in emptied {
            statements.push((self.sql(&format!("DELETE FROM {{s}}.{table}")), Vec::new()));
        }
        statements.extend(filled.statements(self));
        statements.push((self.sql(ERA), vec![(&era, Type::INT8)]));
        if put == Put::Restore {
            statements.push((self.sql(TRIGGERED), Vec::new()));
        }
        statements.push((self.sql(HEADS), Vec::new()));
        let flight = (statements.iter())
            .map(|(text, parameters)| client.typed(text, parameters))
            .collect();
        let mut answers = all(flight).await;
        let heads = answers.pop().unwrap_or_else(|| Ok(Vec::new()));
        let written = match answers.into_iter().find_map(Result::err) {
            Some(failure) => Err(refused(failure)),
            None => heads.map_err(refused).and_then(|rows| read_heads(&rows)),
        };
        let heads = match written {
            Ok(heads) => heads,
            Err(refusal) => {
                let _rolled = rolled_back(client, open).await;
                return Err(refusal.into());
            }
        };
        let committed = client.batch_execute("COMMIT").await;
        open.ended();
        match committed {
            Ok(()) => Ok(heads),
            Err(failure) if ends(&failure) => Err(Stopped::AtCommit),
            Err(failure) => Err(fault(failure).into()),
        }
    }
}

/// Returns each space's head of the rows a read of the heads answered.
fn read_heads(rows: &[tokio_postgres::Row]) -> Result<Heads, Error> {
    rows.iter()
        .map(|row| {
            Ok((
                Space(Name(text(column(row, 0)?)?)),
                Bookmark {
                    generation: Generation(natural(column(row, 1)?)?),
                    revision: Revision(natural(column(row, 2)?)?),
                },
            ))
        })
        .collect()
}

/// Returns the store's era and whether a space holds an entry, as the first flight read them.
fn standing_of(row: Option<&tokio_postgres::Row>) -> Result<(i64, bool), Error> {
    let row = row.ok_or(Error::Unreadable)?;
    Ok((column(row, 0)?, column(row, 1)?))
}

/// Holds what the first flight read under the locks, the store's era and whether a space holds an
/// entry: an import into a store that holds a ledger is refused, then an era not after the
/// store's.
fn stands(put: Put, (store, held): (i64, bool), era: i64) -> Result<(), Error> {
    if put == Put::Import && held {
        return Err(Error::NotEmpty);
    }
    if era <= store {
        return Err(Error::StaleEra);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
