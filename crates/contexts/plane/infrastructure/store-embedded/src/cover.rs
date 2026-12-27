// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions on SQLite (§3.1; §3.3, rule 2): the statements that write the
//! row each region of a fact covers, and those that run the searches by which a read finds each
//! fact one of whose regions overlaps the region asked. The rows, the tree an interval is kept in
//! and the searches are the port's `kept::cover`, which every store shares.
//!
//! SQLite's own R*Tree is not used: its documentation says it stores coordinates as 32-bit
//! floating point values, or as 32-bit signed integers in `rtree_i32`, rounds a box outward, and
//! does not normally give the exact answer, where these numbers run to 2^63 and the answer must be
//! exact.
//!
//! A commit clears each fact's rows in the four tables before it writes them again, a search by
//! the primary key in each, since no record of where a fact's rows are is kept beside the rows
//! themselves: in memory, measured on a loaded machine, that is about 0.6 µs a fact with no
//! region, about 0.6 ms on a step of a thousand.
//!
//! Each read is a few statements, each a search by an index that `src/cover/tests.rs` holds to
//! its plan, each prepared once for the read.

use std::collections::BTreeSet;

use kernel::shape::seats::Region;
use rusqlite::{Connection, Statement, ToSql, params, params_from_iter};
use store::Error;
use store::kept::cover::{Seek, seeks};

use crate::fault::fault;

pub(crate) use store::kept::cover::{Cover, fork, number_of};

/// The facts that cover every seat of a role.
pub(crate) const EVERY: &str = "SELECT fact FROM cover_every WHERE space = ?1 AND role = ?2";
/// The facts that cover a seat at a point.
pub(crate) const SEAT: &str =
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2 AND point = ?3";
/// The facts that cover a seat whose point is in a range of texts.
pub(crate) const SEATS_FROM: &str =
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2 AND point >= ?3 AND point < ?4";
/// The facts that cover a seat whose point is a number of a type in a range.
pub(crate) const SEATS_NUMBERED: &str = "SELECT fact FROM cover_seat
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND number BETWEEN ?4 AND ?5";
/// The facts that cover a prefix.
pub(crate) const PREFIX: &str =
    "SELECT fact FROM cover_prefix WHERE space = ?1 AND role = ?2 AND prefix = ?3";
/// The facts that cover a prefix in a range of texts.
pub(crate) const PREFIXES_FROM: &str = "SELECT fact FROM cover_prefix
     WHERE space = ?1 AND role = ?2 AND prefix >= ?3 AND prefix < ?4";
/// The facts that cover a prefix that is a number of a type in a range.
pub(crate) const PREFIXES_NUMBERED: &str = "SELECT fact FROM cover_prefix
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND number BETWEEN ?4 AND ?5";
/// The facts that cover an interval of a type.
pub(crate) const INTERVALS_OF: &str =
    "SELECT fact FROM cover_interval WHERE space = ?1 AND role = ?2 AND within = ?3";
/// The facts that cover an interval of a type in a range of texts.
pub(crate) const INTERVALS_FROM: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within >= ?3 AND within < ?4";
/// The facts that cover an interval kept at a node left of what is asked, reaching it.
pub(crate) const REACHING: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork = ?4 AND last >= ?5";
/// The facts that cover an interval kept at a node right of what is asked, starting by it.
pub(crate) const STARTING: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork = ?4 AND first <= ?5";
/// The facts that cover an interval kept at a node within what is asked.
pub(crate) const FORKED: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork BETWEEN ?4 AND ?5";
/// The facts that cover a seat, a prefix or an interval of a role.
pub(crate) const ALL: [&str; 3] = [
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2",
    "SELECT fact FROM cover_prefix WHERE space = ?1 AND role = ?2",
    "SELECT fact FROM cover_interval WHERE space = ?1 AND role = ?2",
];

/// What a search asks of a fact's id besides, where it is to begin with a text: every id that
/// begins with the start sorts at or after it and before it followed by the byte 0xFF, which no
/// text in UTF-8 holds. SQLite numbers `:start` after the search's own keys.
pub(crate) const BEGINS: &str = " AND fact >= :start AND fact < :start || CAST(x'FF' AS TEXT)";

/// Returns the id of each fact of `space` one of whose regions overlaps `region`, each once and
/// in the order of the ids; none for an interval that holds no seat. Where `start` is given, those
/// alone whose id begins with it.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub(crate) fn overlapping(
    connection: &Connection,
    space: &str,
    region: &Region,
    start: Option<&str>,
) -> Result<BTreeSet<String>, Error> {
    let mut found = Found {
        connection,
        start,
        prepared: Vec::new(),
        ids: BTreeSet::new(),
    };
    for seek in seeks(region)? {
        found.seek(space, &seek)?;
    }
    Ok(found.ids)
}

/// Holds the ids a read has found, on the read's connection, with each statement it has prepared.
struct Found<'a> {
    /// The read's connection, inside its transaction.
    connection: &'a Connection,
    /// What the ids it finds begin with, where they are to.
    start: Option<&'a str>,
    /// Each statement prepared for the read, by its text.
    prepared: Vec<(&'static str, Statement<'a>)>,
    /// The ids found.
    ids: BTreeSet<String>,
}

impl Found<'_> {
    /// Adds the fact ids one search finds, by the statement written for it.
    fn seek(&mut self, space: &str, seek: &Seek) -> Result<(), Error> {
        match seek {
            Seek::Every { role } => self.add(EVERY, params![space, role]),
            Seek::Seat { role, point } => self.add(SEAT, params![space, role, point]),
            Seek::SeatsFrom { role, low, high } => {
                self.add(SEATS_FROM, params![space, role, low, high])
            }
            Seek::SeatsNumbered {
                role,
                within,
                first,
                last,
            } => self.add(SEATS_NUMBERED, params![space, role, within, first, last]),
            Seek::Prefix { role, prefix } => self.add(PREFIX, params![space, role, prefix]),
            Seek::PrefixesFrom { role, low, high } => {
                self.add(PREFIXES_FROM, params![space, role, low, high])
            }
            Seek::PrefixesNumbered {
                role,
                within,
                first,
                last,
            } => self.add(PREFIXES_NUMBERED, params![space, role, within, first, last]),
            Seek::IntervalsOf { role, within } => {
                self.add(INTERVALS_OF, params![space, role, within])
            }
            Seek::IntervalsFrom { role, low, high } => {
                self.add(INTERVALS_FROM, params![space, role, low, high])
            }
            Seek::Forked {
                role,
                within,
                low,
                high,
            } => self.add(FORKED, params![space, role, within, low, high]),
            Seek::Reaching {
                role,
                within,
                node,
                low,
            } => self.add(REACHING, params![space, role, within, node, low]),
            Seek::Starting {
                role,
                within,
                node,
                high,
            } => self.add(STARTING, params![space, role, within, node, high]),
            Seek::All { role } => {
                for query in ALL {
                    self.add(query, params![space, role])?;
                }
                Ok(())
            }
        }
    }

    /// Adds the fact ids a query finds under its keys, the query prepared once for the read.
    fn add(&mut self, query: &'static str, keys: &[&dyn ToSql]) -> Result<(), Error> {
        let at = if let Some(at) = self.prepared.iter().position(|(text, _)| *text == query) {
            at
        } else {
            let ranged = self.start.map(|_| format!("{query}{BEGINS}"));
            let statement = (self.connection)
                .prepare(ranged.as_deref().unwrap_or(query))
                .map_err(fault)?;
            self.prepared.push((query, statement));
            self.prepared.len() - 1
        };
        let Some((_, statement)) = self.prepared.get_mut(at) else {
            return Ok(());
        };
        let start = self.start.as_ref().map(|start| start as &dyn ToSql);
        let keys = keys.iter().copied().chain(start);
        let mut rows = statement.query(params_from_iter(keys)).map_err(fault)?;
        while let Some(row) = rows.next().map_err(fault)? {
            self.ids.insert(row.get(0).map_err(fault)?);
        }
        Ok(())
    }
}

/// The statements that clear a fact's rows, one for each kind of region.
pub(crate) const CLEARED: [&str; 4] = [
    "DELETE FROM cover_seat WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_prefix WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_interval WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_every WHERE space = ?1 AND fact = ?2",
];

/// Holds the statements a commit writes what its facts cover by, each prepared once for the
/// commit.
pub(crate) struct Covering<'a> {
    /// The statements that clear a fact's rows.
    cleared: [Statement<'a>; 4],
    /// The statement that writes a seat's row.
    seat: Statement<'a>,
    /// The statement that writes a prefix's row.
    prefix: Statement<'a>,
    /// The statement that writes an interval's row.
    interval: Statement<'a>,
    /// The statement that writes every seat's row.
    every: Statement<'a>,
}

impl<'a> Covering<'a> {
    /// Returns the statements prepared on the commit's connection.
    pub(crate) fn on(connection: &'a Connection) -> Result<Self, Error> {
        let prepared = |query: &str| connection.prepare(query).map_err(fault);
        let [seats, prefixes, intervals, every] = CLEARED;
        Ok(Self {
            cleared: [
                prepared(seats)?,
                prepared(prefixes)?,
                prepared(intervals)?,
                prepared(every)?,
            ],
            seat: prepared(
                "INSERT OR IGNORE INTO cover_seat (space, fact, role, point, within, number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?,
            prefix: prepared(
                "INSERT OR IGNORE INTO cover_prefix (space, fact, role, prefix, within, number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?,
            interval: prepared(
                "INSERT OR IGNORE INTO cover_interval (space, fact, role, within, fork, first, last)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?,
            every: prepared("INSERT OR IGNORE INTO cover_every (space, fact, role) VALUES (?1, ?2, ?3)")?,
        })
    }

    /// Writes the row of each region a fact covers, in place of the ones before.
    pub(crate) fn write(&mut self, space: &str, fact: &str, covers: &[Cover]) -> Result<(), Error> {
        for cleared in &mut self.cleared {
            cleared.execute(params![space, fact]).map_err(fault)?;
        }
        for row in covers {
            match row {
                Cover::Seat {
                    role,
                    point,
                    numbered,
                } => {
                    let (within, at) = numbered.as_ref().map(|(within, at)| (within, at)).unzip();
                    self.seat
                        .execute(params![space, fact, role, point, within, at])
                }
                Cover::Prefix {
                    role,
                    prefix,
                    numbered,
                } => {
                    let (within, at) = numbered.as_ref().map(|(within, at)| (within, at)).unzip();
                    self.prefix
                        .execute(params![space, fact, role, prefix, within, at])
                }
                Cover::Interval {
                    role,
                    within,
                    fork,
                    first,
                    last,
                } => self
                    .interval
                    .execute(params![space, fact, role, within, fork, first, last]),
                Cover::Every { role } => self.every.execute(params![space, fact, role]),
            }
            .map_err(fault)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests;
