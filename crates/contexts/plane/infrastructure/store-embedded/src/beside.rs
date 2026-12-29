// SPDX-License-Identifier: Apache-2.0
//! What the embedded store keeps beside the ledger, which takes no revision: a signal's last
//! value, a pull's turn, which `turns` keeps, a refusal's count and the last time the plane could
//! admit anything (§1.3; §9, clause 7).
//!
//! A keep is one `BEGIN IMMEDIATE` transaction: the value takes the place of the one before
//! whatever its time, or, kept over a value read, only where that value still stands and, where it
//! states a due time, the fact it names has not moved since it was decided (`courier::MOVED`); and,
//! where it states a due time, the fact it names has its due time moved to it as `courier::MOVES`
//! allows. Many kept together are one transaction, each put as one alone is. A pull's keep is `turns`' own transaction. Each other call is one
//! statement, in a transaction of its own: a
//! count inserts its first refusal or adds one to it in the statement that returns the count, so
//! that writers at once lose none and count none twice; the counts are read back by the space's
//! rows and summed by code here, not by SQLite's `SUM`, which fails past 2^63 where the port holds
//! a sum at its most. Each number named is held below 2^63 before any statement.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use store::{Beside, Error, Keep, Kept, Turn, ValueOver};

use crate::courier::{MOVED, MOVES};
use crate::fault::fault;
use crate::keys::{self, natural, number};
use crate::{Clock, Embedded, turns};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the statements run at the first poll and not at the call, so each body is async with nothing to await"
)]
impl<C: Clock> Beside for Embedded<C> {
    async fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> Result<(), Error> {
        let keep = kept_over(
            &mut self.connection(),
            (space, signal, about),
            (kept, decided),
            Over::Any,
        )?;
        match keep {
            Keep::Kept | Keep::Moved => Ok(()),
        }
    }

    async fn keep_over(
        &self,
        space: &Space,
        (signal, about): (Signal, &Id),
        kept: Kept,
        decided: Bookmark,
        read: Option<&[u8]>,
    ) -> Result<Keep, Error> {
        let over = Over::Read(read);
        kept_over(
            &mut self.connection(),
            (space, signal, about),
            (kept, decided),
            over,
        )
    }

    async fn keep_each(
        &self,
        space: &Space,
        kept: Vec<(ValueOver, Kept)>,
        decided: Bookmark,
    ) -> Result<Keep, Error> {
        let mut connection = self.connection();
        let keeping = begun(&mut connection)?;
        let mut all = Keep::Kept;
        for (over, kept) in kept {
            let (about, read) = ((space, over.signal, &over.about), over.read.as_deref());
            match put(&keeping, about, (kept, decided), Over::Read(read))? {
                Keep::Kept => {}
                Keep::Moved => all = Keep::Moved,
            }
        }
        keeping.commit().map_err(fault)?;
        Ok(all)
    }

    async fn pull(&self, space: &Space, turn: Turn, read: Option<&[u8]>) -> Result<Keep, Error> {
        turns::pull(&mut self.connection(), space, &turn, read)
    }

    async fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> Result<Option<Kept>, Error> {
        let found: Option<(i64, Vec<u8>, Option<i64>)> = self
            .connection()
            .query_row(
                "SELECT at, value, due FROM signal WHERE space = ?1 AND signal = ?2 AND about = ?3",
                params![keys::space(space), keys::signal(signal), about.0],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(fault)?;
        found
            .map(|(at, value, due)| {
                Ok(Kept {
                    at: Time(natural(at)?),
                    value,
                    due: due.map(natural).transpose()?.map(Time),
                })
            })
            .transpose()
    }

    async fn count(&self, space: &Space, refusal: &Refusal, author: &Author) -> Result<u64, Error> {
        let count: i64 = self
            .connection()
            .query_row(
                "INSERT INTO refusal (space, code, rule, author, count) VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT (space, code, rule, author) DO UPDATE SET count = count + 1
                 RETURNING count",
                params![
                    keys::space(space),
                    refusal.code.0,
                    keys::rule(refusal.rule.as_ref()),
                    keys::author(author)
                ],
                |row| row.get(0),
            )
            .map_err(fault)?;
        natural(count)
    }

    async fn refusals(&self, space: &Space) -> Result<Vec<(Name, u64)>, Error> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT code, count FROM refusal WHERE space = ?1")
            .map_err(fault)?;
        let rows = statement
            .query_map([keys::space(space)], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(fault)?;
        let mut counts = Vec::new();
        for row in rows {
            let (code, count) = row.map_err(fault)?;
            counts.push((code, natural(count)?));
        }
        Ok(summed(counts))
    }

    async fn keep_last_able(&self, space: &Space, at: Time) -> Result<(), Error> {
        let at = number(at.0)?;
        self.connection()
            .execute(
                "INSERT INTO last_able (space, at) VALUES (?1, ?2)
                 ON CONFLICT (space) DO UPDATE SET at = excluded.at",
                params![keys::space(space), at],
            )
            .map_err(fault)?;
        Ok(())
    }

    async fn last_able(&self, space: &Space) -> Result<Option<Time>, Error> {
        let found: Option<i64> = self
            .connection()
            .query_row(
                "SELECT at FROM last_able WHERE space = ?1",
                [keys::space(space)],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault)?;
        found.map(|at| natural(at).map(Time)).transpose()
    }
}

/// What a keep of a signal's last value rests on: nothing, or the value read.
#[derive(Clone, Copy, Debug)]
enum Over<'a> {
    /// It keeps whatever stands.
    Any,
    /// It keeps only where the value standing is still these bytes, or none stands where none
    /// was read.
    Read(Option<&'a [u8]>),
}

/// Keeps a signal's last value, as [`put`] puts it, in a transaction of its own.
fn kept_over(
    connection: &mut Connection,
    about: (&Space, Signal, &Id),
    kept: (Kept, Bookmark),
    over: Over<'_>,
) -> Result<Keep, Error> {
    let keeping = begun(connection)?;
    let keep = put(&keeping, about, kept, over)?;
    keeping.commit().map_err(fault)?;
    Ok(keep)
}

/// Begins the `BEGIN IMMEDIATE` transaction of a keep.
fn begun(connection: &mut Connection) -> Result<Transaction<'_>, Error> {
    (connection.transaction_with_behavior(TransactionBehavior::Immediate)).map_err(fault)
}

/// Puts a signal's last value in `keeping`, in place of the one before, and moves the due time of what
/// it names as `courier::MOVES` allows; over a value read, only where that value still stands and,
/// where the value states a due time, the fact it names has not moved since it was decided.
fn put(
    keeping: &Transaction<'_>,
    (space, signal, about): (&Space, Signal, &Id),
    (kept, decided): (Kept, Bookmark),
    over: Over<'_>,
) -> Result<Keep, Error> {
    let at = number(kept.at.0)?;
    let due = kept.due.map(|due| number(due.0)).transpose()?;
    let generation = number(decided.generation.0)?;
    let revision = number(decided.revision.0)?;
    if let Over::Read(read) = over {
        let standing: Option<Vec<u8>> = keeping
            .query_row(
                "SELECT value FROM signal WHERE space = ?1 AND signal = ?2 AND about = ?3",
                params![keys::space(space), keys::signal(signal), about.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault)?;
        if standing.as_deref() != read {
            return Ok(Keep::Moved);
        }
        if due.is_some() {
            let moved: i64 = keeping
                .query_row(
                    MOVED,
                    params![keys::space(space), about.0, generation, revision],
                    |row| row.get(0),
                )
                .map_err(fault)?;
            if moved > 0 {
                return Ok(Keep::Moved);
            }
        }
    }
    keeping
        .execute(
            "INSERT INTO signal (space, signal, about, at, value, due)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (space, signal, about) DO UPDATE SET at = excluded.at,
                 value = excluded.value, due = excluded.due",
            params![
                keys::space(space),
                keys::signal(signal),
                about.0,
                at,
                kept.value,
                due
            ],
        )
        .map_err(fault)?;
    if let Some(due) = due {
        keeping
            .execute(
                MOVES,
                params![keys::space(space), about.0, due, generation, revision],
            )
            .map_err(fault)?;
    }
    Ok(Keep::Kept)
}

/// Returns the counts of refusals `counts` holds, each a code with its count by one rule and one
/// author, summed by code as [`Beside::refusals`] answers them, in the order of the codes' bytes;
/// a sum past what a `u64` holds is held at its most.
fn summed(counts: impl IntoIterator<Item = (String, u64)>) -> Vec<(Name, u64)> {
    let mut by_code = BTreeMap::new();
    for (code, count) in counts {
        let sum: &mut u64 = by_code.entry(code).or_default();
        *sum = sum.saturating_add(count);
    }
    by_code
        .into_iter()
        .map(|(code, sum)| (Name(code), sum))
        .collect()
}

#[cfg(test)]
mod tests;
