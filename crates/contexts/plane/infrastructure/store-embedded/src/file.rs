// SPDX-License-Identifier: Apache-2.0
//! The place on a file: the one opener that makes the file, the opening of a store made before,
//! and the connections of the handles opened on it.
//!
//! The file's journal is SQLite's write-ahead log, with every commit flushed: `synchronous` is
//! `FULL`, so a commit answers only once its frames are flushed to the log. On macOS the flush
//! is the system's `fsync`, which leaves the drive's own cache to the drive, so a power cut can
//! lose what that cache held; on Linux it is flushed whole. The write-ahead log is the one
//! setting a database keeps in its own header, so it is set once, by [`File::new`], before any
//! other connection opens the file: connections that open a new file at once and each set it
//! answer `SQLITE_BUSY`, which no busy timeout waits out. Every other connection only reads it.
//!
//! Every connection takes its busy timeout before its first statement, and then every setting it
//! depends on is read back and compared exactly: the journal's mode, the synchronisation, the
//! busy timeout. A connection that answers another value is refused, since a commit on it would
//! be answered before it is flushed, and no kill of a process shows that. A connection is
//! refused too when the file's schema is of another version than the one the store reads, but
//! for a file one version behind, which the opening of a store made before moves forward. An
//! opening that answers `SQLITE_BUSY` is made again, a bounded number of times, and on no other
//! failure.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, ErrorCode, OpenFlags};
use store::Error;

#[cfg(test)]
use crate::fault::fault;
use crate::fault::{Unopened, opening};
use crate::handle::{BUSY, Kept, Shared};
use crate::schema::priced;
use crate::{Clock, Embedded, schema};

/// How many times an opening is made before an `SQLITE_BUSY` is answered as unavailable.
const ATTEMPTS: u32 = 3;

/// SQLite's word for the write-ahead log, as `journal_mode` answers it.
const WRITE_AHEAD: &str = "wal";

/// SQLite's number for `synchronous = FULL`.
const FULL: i64 = 2;

/// Holds a store on a file at its path, which handles are opened on.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
///
/// use kernel::shape::ledger::Time;
/// use munus_store_embedded::{Clock, File};
///
/// struct Noon;
///
/// impl Clock for Noon {
///     fn now(&self) -> Time {
///         Time(43_200)
///     }
/// }
///
/// let made = File::new(Path::new("ledger.db"), Noon)?;
/// let store = made.open()?;
/// let again = File::at(Path::new("ledger.db"), Noon)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct File<C> {
    /// What the place shares with its handles.
    shared: Arc<Shared<C>>,
    /// The file's path.
    path: PathBuf,
    /// How each connection on it is opened.
    opening: Opening,
}

/// Opens a connection on a store made before on a file: an opener of the kill harness's pair,
/// which only the crate's tests have.
#[cfg(test)]
pub(crate) type Opener = fn(&Path) -> Result<Connection, Error>;

/// Names how a connection on a file is opened: by [`connect`], as every store's, or by an opener
/// of the kill harness's pair, which only the crate's tests can give.
#[derive(Clone, Copy, Debug)]
enum Opening {
    /// By [`connect`]: in the write-ahead log, its settings read back.
    WriteAhead,
    /// By the opener given.
    #[cfg(test)]
    By(Opener),
}

impl<C: Clock> File<C> {
    /// Returns a new store on a file at `path`, which holds none: it makes the file, sets the
    /// write-ahead log before any other connection opens it, and makes the schema.
    ///
    /// # Errors
    ///
    /// [`Unopened::Full`] when the volume or the quota has no room for the file; [`Unopened::Setting`]
    /// when a setting is not taken; and [`Unopened::Store`] with [`Error::Unavailable`] when
    /// SQLite cannot make the file otherwise, or when the file already holds a database, a store
    /// or any other, or is no database; such a file is left as it was.
    pub fn new(path: &Path, clock: C) -> Result<Self, Unopened> {
        let mut opener = again(|| made(path))?;
        schema::make(&mut opener)?;
        drop(opener);
        Ok(Self::kept(path, Opening::WriteAhead, clock))
    }

    /// Returns a store made before on a file at `path`, which a handle of another process may
    /// hold at once: a file at the version before the store's is moved forward first, in one
    /// transaction (`within`).
    ///
    /// # Errors
    ///
    /// [`Unopened::Store`] when the file is missing or SQLite fails; [`Unopened::Setting`] when
    /// a connection on it does not take a setting, the write-ahead log among them;
    /// [`Unopened::Version`] when it holds the schema at another version; [`Unopened::Full`]
    /// when the volume or the quota has no room for what the opening writes, its log among it.
    pub fn at(path: &Path, clock: C) -> Result<Self, Unopened> {
        drop(forwarded(path)?);
        Ok(Self::kept(path, Opening::WriteAhead, clock))
    }

    /// Returns a store made before on a file at `path`, opened as it stands, for a copy of it:
    /// its content and its version are never moved, so a file at any other version than the
    /// store's, the one before it among them, is refused. As any opening of the file does, it
    /// applies a log that a stop which was not clean left beside it, and its last close then
    /// folds the log into the file and removes it.
    ///
    /// # Errors
    ///
    /// [`Unopened::Store`] when the file is missing or SQLite fails; [`Unopened::Setting`] when
    /// a connection on it does not take a setting; [`Unopened::Version`] when it holds the schema
    /// at another version.
    pub fn standing(path: &Path, clock: C) -> Result<Self, Unopened> {
        drop(connect(path)?);
        Ok(Self::kept(path, Opening::WriteAhead, clock))
    }

    /// Returns a handle on the store, a connection of its own.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when SQLite cannot open the connection or it does not take a
    /// setting; [`Error::Unreadable`] when the file holds the schema at another version.
    pub fn open(&self) -> Result<Embedded<C>, Error> {
        let connection = match self.opening {
            Opening::WriteAhead => connect(&self.path)?,
            #[cfg(test)]
            Opening::By(opener) => opener(&self.path)?,
        };
        Ok(Embedded::on(&self.shared, connection))
    }

    /// Returns the place on the file at `path`, each connection opened as `opening` says.
    fn kept(path: &Path, opening: Opening, clock: C) -> Self {
        Self {
            shared: Arc::new(Shared {
                kept: Kept::File,
                clock,
            }),
            path: path.to_owned(),
            opening,
        }
    }

    /// Returns a store made before on a file at `path`, each connection opened by `opener`: a
    /// half of the kill harness's pair alone.
    #[cfg(test)]
    pub(crate) fn by(path: &Path, opener: Opener, clock: C) -> Result<Self, Error> {
        drop(opener(path)?);
        Ok(Self::kept(path, Opening::By(opener), clock))
    }
}

/// Holds why one opening failed: SQLite's failure, which may be `SQLITE_BUSY`, or a refusal.
#[derive(Debug)]
pub(crate) enum Attempt {
    /// SQLite failed.
    Failed(rusqlite::Error),
    /// The connection or the file was refused.
    Refused(Unopened),
}

impl From<rusqlite::Error> for Attempt {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error)
    }
}

/// Returns what an opening gives, made again where it answered `SQLITE_BUSY`, at most
/// [`ATTEMPTS`] times in all; any other failure, and a refusal, is answered at once.
pub(crate) fn again<T>(mut attempt: impl FnMut() -> Result<T, Attempt>) -> Result<T, Unopened> {
    let mut made = 1;
    loop {
        match attempt() {
            Ok(opened) => return Ok(opened),
            Err(Attempt::Failed(failure))
                if made < ATTEMPTS
                    && failure.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) =>
            {
                made += 1;
            }
            Err(Attempt::Failed(failure)) => return Err(opening(failure)),
            Err(Attempt::Refused(refused)) => return Err(refused),
        }
    }
}

/// Returns a connection on a store made before on a file at `path`, with its settings read back
/// and the schema's version held, made again where it answered `SQLITE_BUSY`.
pub(crate) fn connect(path: &Path) -> Result<Connection, Unopened> {
    reached(path, |_| Ok(()))
}

/// Returns a connection as [`connect`] gives one, a file at the version before the store's moved
/// forward first ([`within`]) and the planner's statistics written where it holds others or none
/// (`priced`): the opening of a store made before, not a handle's.
fn forwarded(path: &Path) -> Result<Connection, Unopened> {
    reached(path, |connection| {
        within::forward(connection)?;
        Ok(priced::kept(connection)?)
    })
}

/// Returns a connection on a store made before on a file at `path`, with its settings read back,
/// `moved` applied, and the schema's version held, made again where it answered `SQLITE_BUSY`.
fn reached(
    path: &Path,
    moved: impl Fn(&mut Connection) -> Result<(), Attempt>,
) -> Result<Connection, Unopened> {
    again(|| {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let mut connection = settled(connection, settings)?;
        moved(&mut connection)?;
        held(&connection)?;
        Ok(connection)
    })
}

/// Returns the opener's connection on a new file at `path`: it makes the file and sets the
/// write-ahead log, and its settings are read back.
fn made(path: &Path) -> Result<Connection, Attempt> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    settings(&connection)?;
    // A file that holds any database, a store or another, is not taken, so that its journal is
    // never switched; one that is no database answers SQLite's failure here.
    let held: i64 =
        connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    if held != 0 {
        return Err(Attempt::Refused(Unopened::Store(Error::Unavailable)));
    }
    settled(connection, |connection| {
        // The mode the journal took is read back with the other settings.
        connection
            .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))
            .map(drop)
    })
}

/// Gives a connection the settings every connection takes: the busy timeout first, before any
/// statement, then the synchronisation and temporary data in memory.
pub(crate) fn settings(connection: &Connection) -> Result<(), rusqlite::Error> {
    connection.busy_timeout(BUSY)?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "temp_store", "MEMORY")
}

/// Returns `connection` once `settle` has given it its settings and each is read back as the
/// store gives it: the journal's mode, the synchronisation and the busy timeout.
pub(crate) fn settled(
    connection: Connection,
    settle: impl FnOnce(&Connection) -> Result<(), rusqlite::Error>,
) -> Result<Connection, Attempt> {
    settle(&connection)?;
    let journal: String = connection.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
    exactly("journal_mode", journal.as_str(), WRITE_AHEAD)?;
    let synchronous: i64 = connection.query_row("PRAGMA synchronous", [], |row| row.get(0))?;
    exactly("synchronous", synchronous, FULL)?;
    let busy: i64 = connection.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
    exactly(
        "busy_timeout",
        busy,
        i64::try_from(BUSY.as_millis()).unwrap_or(i64::MAX),
    )?;
    Ok(connection)
}

/// Holds that a connection answered a setting as the store gives it.
fn exactly<T: PartialEq + ToString + Copy>(
    setting: &'static str,
    answered: T,
    given: T,
) -> Result<(), Attempt> {
    if answered == given {
        Ok(())
    } else {
        Err(Attempt::Refused(Unopened::Setting {
            setting,
            answered: answered.to_string(),
            given: given.to_string(),
        }))
    }
}

/// Holds that the file holds the schema at the version the store reads.
fn held(connection: &Connection) -> Result<(), Attempt> {
    let holds: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let reads = schema::version();
    if holds == reads {
        Ok(())
    } else {
        Err(Attempt::Refused(Unopened::Version { holds, reads }))
    }
}

/// Returns a connection on a store made before on a file at `path`, opened by [`connect`] as
/// every store's and then given a page cache that spills ([`spilled`]): the half of the kill
/// harness's pair that must hold. It states no setting of the journal or of the flush, so it
/// keeps whatever the store's own opener gives.
#[cfg(test)]
pub(crate) fn spilling(path: &Path) -> Result<Connection, Error> {
    spilled(connect(path)?)
}

/// Returns a connection on a store made before on a file at `path`, with no journal and a page
/// cache that spills ([`spilled`]): the half of the kill harness's pair that must break, so it
/// holds no check of the journal.
#[cfg(test)]
pub(crate) fn unjournalled(path: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(fault)?;
    settings(&connection).map_err(fault)?;
    connection
        .pragma_update_and_check(None, "journal_mode", "OFF", |row| row.get::<_, String>(0))
        .map_err(fault)?;
    spilled(connection)
}

/// Returns `connection` with a page cache of one page that spills, so that a step's pages reach
/// the store's files while the step is written: the one setting of the kill harness's pair.
///
/// With its own cache, SQLite keeps a step's pages in memory and writes them out in one short
/// burst at COMMIT: a child held after its step's rows and ended there, 60 times, left the file
/// whole every time. So the cache holds one page (`cache_size = 1`) and spills as soon as it holds
/// more than one (`cache_spill = 1`): each page a step makes dirty is written out as the next
/// page is fetched, to the write-ahead log as frames with no commit frame after them, or, with no
/// journal, over the database's own pages. Once the step's rows are written all but the last
/// pages it made dirty are out, while the space's head is not.
#[cfg(test)]
fn spilled(connection: Connection) -> Result<Connection, Error> {
    connection
        .pragma_update(None, "cache_size", 1)
        .map_err(fault)?;
    connection
        .pragma_update(None, "cache_spill", 1)
        .map_err(fault)?;
    Ok(connection)
}

#[cfg(test)]
mod tests;
mod within;
