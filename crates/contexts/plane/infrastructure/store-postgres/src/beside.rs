// SPDX-License-Identifier: Apache-2.0
//! What a store on Postgres keeps beside the ledger, which takes no revision: a signal's last
//! value, a pull's turn, a refusal's count and the last time the plane could admit anything (§1.3;
//! §4.6; §9, clause 7).
//!
//! Every call but a pull and a keep over a value is one statement, which commits alone and holds no
//! transaction open past it; a pull is one transaction of two flights of its own
//! (`commit::turned`), and a keep over a value one of a single flight. A keep puts the value in
//! place of the one before whatever its time and, where the value states a due time, moves the due
//! time of the fact it names in the same statement, only where the fact has a due time, its last
//! step is at or before the bookmark the signal was decided at, and that bookmark names an entry
//! the space holds. A keep over a value read puts it only where the value standing is still the one
//! read, by its bytes, or none stands where none was read, and, where it states a due time, only
//! where the fact it names has not moved since that bookmark: in one statement that waits on any
//! writer of the value, and answers whether it kept it. That statement runs in a transaction of its
//! own, after it takes the lock keyed by the fact the value names ([`LOCKED`]), which a step takes
//! too for each fact whose signal's value it rests on, and holds until it commits: a value read as
//! none is held by no row, and a statement that waited on a row does not read the fact again, so
//! that without the lock a keep could find the fact unmoved after a step that rested on the value
//! ended it. With it, the second of the two reads what the first wrote. A count inserts its first
//! refusal or adds one to it in the statement that returns the count, so that writers at once lose
//! none and count none twice. Each number named is held below 2^63 before any statement.

use kernel::shape::ledger::{Bookmark, Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use store::kept::keys::{self, natural, number};
use store::{Beside, Error, Keep, Kept, Turn};
use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::commit::BEGIN;
use crate::fault::{column, fault};
use crate::flight::{Open, Parameters, all, fixed, typed};

/// Keeps a signal's value, and moves the due time of the fact it names where it may.
pub(crate) const KEEP: &str = "WITH kept AS (
        INSERT INTO {s}.signal (space, signal, about, at, value, due)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (space, signal, about) DO UPDATE SET at = excluded.at,
            value = excluded.value, due = excluded.due
    )
    UPDATE {s}.fact SET due = $6
    WHERE $6 IS NOT NULL AND space = $1 AND id = $3 AND due IS NOT NULL AND {SINCE}";

/// Holds that the step that last moved the fact a value names, its generation and revision, is at
/// or before the bookmark its decider read, `$7` and `$8`, and that the bookmark names an entry.
const SINCE: &str = "((SELECT generation FROM {s}.entry
            WHERE entry.space = $1 AND entry.revision = fact.revision), fact.revision) <= ($7, $8)
        AND EXISTS (SELECT 1 FROM {s}.entry
            WHERE entry.space = $1 AND entry.revision = $8 AND entry.generation = $7)";

/// Holds, where the value states a due time, that the fact it names has not moved since.
const UNMOVED: &str = "($6 IS NULL OR NOT EXISTS (SELECT 1 FROM {s}.fact
        WHERE space = $1 AND id = $3 AND NOT COALESCE({SINCE}, false)))";

/// Moves the due time of the fact a value kept names, where it has one and has not moved since,
/// and answers whether the value was kept.
const MOVED: &str = "moved AS (
        UPDATE {s}.fact SET due = $6
        WHERE EXISTS (SELECT 1 FROM kept) AND $6 IS NOT NULL AND space = $1 AND id = $3
            AND due IS NOT NULL AND {SINCE}
    )
    SELECT EXISTS (SELECT 1 FROM kept)";

/// Keeps a signal's value over the one read, by its bytes, where the fact it names has not moved
/// since its decider read where the value states a due time, moves that fact's due time where it
/// may, and answers whether it kept it.
const KEEP_OVER: &str = "WITH kept AS (
        UPDATE {s}.signal SET at = $4, value = $5, due = $6
        WHERE space = $1 AND signal = $2 AND about = $3 AND value = $9 AND {UNMOVED}
        RETURNING 1
    ), {MOVED}";

/// Keeps a signal's value where none stands, as [`KEEP_OVER`] keeps one over the value read.
const KEEP_FIRST: &str = "WITH kept AS (
        INSERT INTO {s}.signal (space, signal, about, at, value, due)
        SELECT $1, $2, $3, $4, $5, $6 WHERE {UNMOVED}
        ON CONFLICT DO NOTHING RETURNING 1
    ), {MOVED}";

/// Takes, until the transaction ends, the lock keyed by each fact named in a space of the schema
/// named, `$1` to `$3`: a key of the server's hash of the schema's name, the space and the fact,
/// each taken once and in the order of the keys, so that two writers that take several never wait
/// on each other in turn. A key, not a row, so that a fact no row holds yet, or a value none
/// stands for, is held as well.
pub(crate) const LOCKED: &str = "SELECT pg_advisory_xact_lock(key) FROM (
        SELECT DISTINCT hashtextextended('munus fact ' || $1 || ' ' || encode($2, 'hex') || ' '
            || encode(about, 'hex'), 0) AS key
        FROM unnest($3::bytea[]) AS about
    ) AS keys ORDER BY key";

/// A signal's last value.
const SIGNAL: &str = "SELECT at, value, due FROM {s}.signal
    WHERE space = $1 AND signal = $2 AND about = $3";

/// Counts a refusal, and answers the count after.
const COUNT: &str =
    "INSERT INTO {s}.refusal (space, code, rule, author, count) VALUES ($1, $2, $3, $4, 1)
    ON CONFLICT (space, code, rule, author) DO UPDATE SET count = refusal.count + 1
    RETURNING count";

/// Keeps the last time the plane could admit anything, in place of the one before.
const KEEP_LAST_ABLE: &str = "INSERT INTO {s}.last_able (space, at) VALUES ($1, $2)
    ON CONFLICT (space) DO UPDATE SET at = excluded.at";

/// The last time the plane could admit anything.
const LAST_ABLE: &str = "SELECT at FROM {s}.last_able WHERE space = $1";

impl Beside for Postgres {
    async fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> Result<(), Error> {
        let keeping = Keeping::of(named(space, signal, about), kept, decided)?;
        self.statement(&spelled(KEEP), &keeping.parameters()).await
    }

    async fn pull(&self, space: &Space, turn: Turn, read: Option<&[u8]>) -> Result<Keep, Error> {
        self.pulled(space, &turn, read).await
    }

    // jscpd:ignore-start: each store states the port's call as the port states it, as the embedded store does
    async fn keep_over(
        &self,
        space: &Space,
        (signal, about): (Signal, &Id),
        kept: Kept,
        decided: Bookmark,
        read: Option<&[u8]>,
    ) -> Result<Keep, Error> {
        // jscpd:ignore-end
        let keeping = Keeping::of(named(space, signal, about), kept, decided)?;
        let mut parameters = keeping.parameters();
        let template = match &read {
            Some(bytes) => {
                parameters.push((bytes, Type::BYTEA));
                KEEP_OVER
            }
            None => KEEP_FIRST,
        };
        let [space, _, about] = &keeping.named;
        let abouts = vec![about.clone()];
        let locking = self.locking(space, &abouts);
        let text = self.sql(&spelled(template));
        let client = self.client().await?;
        let mut open = Open::on(&client);
        let flight = vec![
            fixed(&client, BEGIN),
            typed(&client, LOCKED, &locking),
            typed(&client, &text, &parameters),
            fixed(&client, "COMMIT"),
        ];
        let answers = all(flight).await;
        open.ended();
        let answers = answers
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(fault)?;
        let answered = answers.get(2).and_then(|rows| rows.first());
        let kept: bool = column(answered.ok_or(Error::Unreadable)?, 0)?;
        Ok(if kept { Keep::Kept } else { Keep::Moved })
    }

    async fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> Result<Option<Kept>, Error> {
        let [space, signal, about] = named(space, signal, about);
        let parameters: [(&(dyn ToSql + Sync), Type); 3] = [
            (&space, Type::BYTEA),
            (&signal, Type::BYTEA),
            (&about, Type::BYTEA),
        ];
        let Some(row) = self.row(SIGNAL, &parameters).await? else {
            return Ok(None);
        };
        let due: Option<i64> = column(&row, 2)?;
        Ok(Some(Kept {
            at: Time(natural(column(&row, 0)?)?),
            value: column(&row, 1)?,
            due: due.map(natural).transpose()?.map(Time),
        }))
    }

    async fn count(&self, space: &Space, refusal: &Refusal, author: &Author) -> Result<u64, Error> {
        let keyed = [
            keys::space(space).as_bytes().to_vec(),
            refusal.code.0.as_bytes().to_vec(),
            keys::rule(refusal.rule.as_ref()).into_bytes(),
            keys::author(author).into_bytes(),
        ];
        let parameters = keyed
            .each_ref()
            .map(|key| (key as &(dyn ToSql + Sync), Type::BYTEA));
        let counted = self.row(COUNT, &parameters).await?;
        natural(column(&counted.ok_or(Error::Unreadable)?, 0)?)
    }

    async fn keep_last_able(&self, space: &Space, at: Time) -> Result<(), Error> {
        let at = number(at.0)?;
        let space = keys::space(space).as_bytes();
        self.statement(KEEP_LAST_ABLE, &[(&space, Type::BYTEA), (&at, Type::INT8)])
            .await
    }

    async fn last_able(&self, space: &Space) -> Result<Option<Time>, Error> {
        let space = keys::space(space).as_bytes();
        let found = self.row(LAST_ABLE, &[(&space, Type::BYTEA)]).await?;
        found
            .map(|row| natural(column(&row, 0)?).map(Time))
            .transpose()
    }
}

/// A value kept as the statements take it: the signal's keys, its time, its bytes, the due time it
/// states, and the bookmark its decider read, each number held below 2^63.
struct Keeping {
    /// The signal's space, its word and what it names.
    named: [Vec<u8>; 3],
    /// Its time.
    at: i64,
    /// Its bytes.
    value: Vec<u8>,
    /// The due time it states, where it states one.
    due: Option<i64>,
    /// The generation of the bookmark its decider read.
    generation: i64,
    /// The revision of that bookmark.
    revision: i64,
}

impl Keeping {
    /// Returns the value `kept`, decided at `decided`, of the signal `named` names.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when a time, a generation or a revision is not below 2^63.
    fn of(named: [Vec<u8>; 3], kept: Kept, decided: Bookmark) -> Result<Self, Error> {
        let Kept { at, value, due } = kept;
        Ok(Self {
            named,
            at: number(at.0)?,
            value,
            due: due.map(|due| number(due.0)).transpose()?,
            generation: number(decided.generation.0)?,
            revision: number(decided.revision.0)?,
        })
    }

    /// Returns the parameters that keep it, `$1` to `$8`.
    fn parameters(&self) -> Vec<(&(dyn ToSql + Sync), Type)> {
        let [space, signal, about] = &self.named;
        vec![
            (space, Type::BYTEA),
            (signal, Type::BYTEA),
            (about, Type::BYTEA),
            (&self.at, Type::INT8),
            (&self.value, Type::BYTEA),
            (&self.due, Type::INT8),
            (&self.generation, Type::INT8),
            (&self.revision, Type::INT8),
        ]
    }
}

/// Returns the keep `template` with the conditions it names spelled out.
pub(crate) fn spelled(template: &str) -> String {
    (template.replace("{UNMOVED}", UNMOVED))
        .replace("{MOVED}", MOVED)
        .replace("{SINCE}", SINCE)
}

/// Returns a signal's keys as the statements take them: its space, its word and what it names.
fn named(space: &Space, signal: Signal, about: &Id) -> [Vec<u8>; 3] {
    [
        keys::space(space).as_bytes().to_vec(),
        keys::signal(signal).as_bytes().to_vec(),
        about.0.as_bytes().to_vec(),
    ]
}

impl Postgres {
    /// Returns the parameters of [`LOCKED`] for the facts `abouts` names in the space `space` holds,
    /// in its kept form.
    pub(crate) fn locking<'a>(
        &'a self,
        space: &'a (dyn ToSql + Sync),
        abouts: &'a Vec<Vec<u8>>,
    ) -> Parameters<'a> {
        vec![
            (self.schema(), Type::TEXT),
            (space, Type::BYTEA),
            (abouts, Type::BYTEA_ARRAY),
        ]
    }

    /// Runs one statement of the template given, which commits alone.
    async fn statement(
        &self,
        template: &str,
        parameters: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<(), Error> {
        let text = self.sql(template);
        let client = self.client().await?;
        client
            .execute_typed(&text, parameters)
            .await
            .map(drop)
            .map_err(fault)
    }

    /// Returns the one row, or none, that a statement of the template given answers.
    async fn row(
        &self,
        template: &str,
        parameters: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<Option<Row>, Error> {
        let text = self.sql(template);
        let client = self.client().await?;
        client
            .query_typed_opt(&text, parameters)
            .await
            .map_err(fault)
    }
}
