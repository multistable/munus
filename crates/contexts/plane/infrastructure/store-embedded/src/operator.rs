// SPDX-License-Identifier: Apache-2.0
//! What the operator asks of the embedded store: a backup, a restore, an export and an import
//! (§9, clause 4; §1.1). Each holds the store's contents whole in memory, twice at its peak (an
//! image and its copy, bytes and their records), and none holds a transaction while it waits on a
//! sink or a supply.
//!
//! A backup is the database's own image, a file of SQLite with the store's schema: one read
//! transaction reads the heads and copies the image, and the image is written out after it ends.
//! On a file the image is that transaction's snapshot and holds no writer; in memory writers wait
//! for the copy.
//!
//! A restore reads its supply whole, then checks it before it writes anything: SQLite's header
//! and the image's length, the schema's version, SQLite's `quick_check`, and every row of the
//! schema the store's own. The image's journal bytes are set to the rollback journal's in the
//! store's own copy, since a database opened from bytes keeps no write-ahead log. Then one
//! `BEGIN IMMEDIATE` compares the era, replaces every table but the era, the time and the counts
//! of refusals with the image's, keeps for each count the larger of the two, sets the era it is
//! given and the later of the two times, and commits. It is the one place the store removes
//! entries: the triggers that refuse it are turned off on the restoring connection alone, and a
//! guard turns them on again on every path.
//!
//! A read of a backup without its restore attaches the image as a restore does and holds it to
//! the same checks, but that an image of a store at another version of the schema, one that holds
//! the store's first table, answers its version as another format; then it reads the image's
//! heads, the ids its facts hold and its time, and detaches it, changing nothing in the store. A
//! count of the entries past a revision is one read of the store.
//!
//! An export reads every record in one read transaction and writes their bytes after it, in the
//! port's format of an export, `store::kept::export` (`rows`). An import reads and checks the whole export, then in one `BEGIN IMMEDIATE`
//! refuses a store that holds a ledger and an era not after the store's, replaces what the store
//! keeps beside an empty ledger with the export's, but keeps the larger of each count of
//! refusals, writes every record, sets the era and the later of the two times, and commits.

pub(crate) mod rows;
#[cfg(test)]
mod tests;

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use rusqlite::config::DbConfig;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use store::kept::{export, made};
use store::{Backed, Era, Error, Operator, Sink, Supply};

use crate::fault::fault;
use crate::keys::{natural, number};
use crate::schema::priced;
use crate::{Clock, Embedded, schema};

/// How many bytes a backup or an export gives its sink at once.
const CHUNK: usize = 64 * 1024;

/// The opening of every database file of SQLite.
const SQLITE: &[u8] = b"SQLite format 3\0";

/// The heads of the spaces that hold an entry, by space.
type Heads = Vec<(Space, Bookmark)>;

/// What a test point inside a call runs, with the connection the call holds.
pub(crate) type Point<'a> = &'a mut dyn FnMut(&Connection) -> Result<(), Error>;

impl<C: Clock> Operator for Embedded<C> {
    async fn backup<S: Sink + Send>(&self, into: &mut S) -> Result<Heads, Error> {
        let (heads, image) = image(&mut self.connection(), &mut |_| Ok(()))?;
        send(into, &image).await?;
        Ok(heads)
    }

    async fn restore<S: Supply + Send>(&self, from: &mut S, era: Era) -> Result<Heads, Error> {
        let era = number(era.0)?;
        let bytes = drain(from).await?;
        restored(&mut self.connection(), bytes, era, &mut |_| Ok(()))
    }

    async fn export<S: Sink + Send>(&self, into: &mut S) -> Result<Heads, Error> {
        let (heads, bytes) = exported(&mut self.connection(), &mut |_| Ok(()))?;
        send(into, &bytes).await?;
        Ok(heads)
    }

    async fn import<S: Supply + Send>(&self, from: &mut S, era: Era) -> Result<Heads, Error> {
        let era = number(era.0)?;
        let records = export::read(&drain(from).await?)?;
        imported(&mut self.connection(), &records, era)
    }

    async fn backed<S: Supply + Send>(&self, from: &mut S) -> Result<Backed, Error> {
        let bytes = drain(from).await?;
        read_back(&mut self.connection(), bytes)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "the statement runs at the first poll and not at the call, so the body is async with nothing to await"
    )]
    async fn past(&self, space: &Space, after: Revision) -> Result<u64, Error> {
        let after = number(after.0)?;
        let counted: i64 = self
            .connection()
            .query_row(
                "SELECT count(*) FROM entry WHERE space = ?1 AND revision > ?2",
                rusqlite::params![space.0.0, after],
                |row| row.get(0),
            )
            .map_err(fault)?;
        natural(counted)
    }
}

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

/// Returns the head of each space that holds an entry, by space.
fn heads(connection: &Connection) -> Result<Heads, Error> {
    heads_in(connection, "main")
}

/// Returns the head of each space that holds an entry in the attached database `database`, by
/// space.
fn heads_in(connection: &Connection, database: &str) -> Result<Heads, Error> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT space, generation, revision FROM {database}.head ORDER BY space"
        ))
        .map_err(fault)?;
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(fault)?;
    rows.map(|row| {
        let (space, generation, revision): (String, i64, i64) = row.map_err(fault)?;
        Ok((
            Space(Name(space)),
            Bookmark {
                generation: Generation(natural(generation)?),
                revision: Revision(natural(revision)?),
            },
        ))
    })
    .collect()
}

/// Runs `read` in one read transaction on `connection`, which its first statement fixes, and
/// ends the transaction on every path.
fn reading<T>(
    connection: &mut Connection,
    read: impl FnOnce(&mut Connection) -> Result<T, Error>,
) -> Result<T, Error> {
    connection.execute_batch("BEGIN DEFERRED").map_err(fault)?;
    let read = read(connection);
    let ended = connection.execute_batch("COMMIT").map_err(fault);
    let read = read?;
    ended?;
    Ok(read)
}

/// Returns the heads and the database's image, read in one transaction, without the statistics'
/// tables (`unpriced`); `between` runs in it once the heads are read and before the image is
/// copied, the crate's tests' point.
pub(crate) fn image(
    connection: &mut Connection,
    between: Point<'_>,
) -> Result<(Heads, Vec<u8>), Error> {
    let (heads, image) = reading(connection, |connection| {
        let heads = heads(connection)?;
        between(connection)?;
        let image = connection.serialize("main").map_err(fault)?.to_vec();
        Ok((heads, image))
    })?;
    Ok((heads, unpriced(image)?))
}

/// Returns `image` without the statistics' tables (`schema::priced::dropped`), so that a backup is
/// the same whichever build took it and a build that keeps no statistics restores it; the restoring
/// store writes its own statistics again. The copy is made after the read transaction ends.
fn unpriced(mut image: Vec<u8>) -> Result<Vec<u8>, Error> {
    // A database in memory keeps no write-ahead log, so the copy is opened as the rollback
    // journal's, as a restore opens an image (`whole`); the image keeps its own journal bytes.
    let journal: Vec<u8> = image.get(18..20).map_or_default(<[u8]>::to_vec);
    for byte in image.get_mut(18..20).into_iter().flatten() {
        *byte = 1;
    }
    let mut copy = Connection::open_in_memory().map_err(fault)?;
    copy.deserialize_read_exact("main", image.as_slice(), image.len(), false)
        .map_err(fault)?;
    drop(image);
    priced::dropped(&copy).map_err(fault)?;
    let mut unpriced = copy.serialize("main").map_err(fault)?.to_vec();
    if let Some(bytes) = unpriced.get_mut(18..20) {
        bytes.copy_from_slice(&journal);
    }
    Ok(unpriced)
}

/// Returns the heads and the bytes of an export, its records read in one transaction; `between`
/// runs in it once the heads are read and before the records are, the crate's tests' point.
pub(crate) fn exported(
    connection: &mut Connection,
    between: Point<'_>,
) -> Result<(Heads, Vec<u8>), Error> {
    let (heads, records) = reading(connection, |connection| {
        let heads = heads(connection)?;
        between(connection)?;
        Ok((heads, rows::drain(connection)?))
    })?;
    Ok((heads, export::written(&records)?))
}

/// Returns the image a restore may open: the bytes of a database file of SQLite, whole, with its
/// journal bytes set to the rollback journal's in this copy.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes do not open as SQLite's, or their length is not the one
/// the header states.
fn whole(mut image: Vec<u8>) -> Result<Vec<u8>, Error> {
    let at = |from: usize, to: usize| image.get(from..to).ok_or(Error::Unreadable);
    let word = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0_usize, |word, byte| (word << 8) | usize::from(*byte))
    };
    if at(0, 16)? != SQLITE {
        return Err(Error::Unreadable);
    }
    let page = match word(at(16, 18)?) {
        1 => 65_536,
        page => page,
    };
    let (pages, counted, valid) = (word(at(28, 32)?), at(24, 28)?, at(92, 96)?);
    if page < 512 || counted != valid || pages.checked_mul(page) != Some(image.len()) {
        return Err(Error::Unreadable);
    }
    for journal in image.get_mut(18..20).into_iter().flatten() {
        *journal = 1;
    }
    Ok(image)
}

/// Holds the triggers of a connection off, and turns them on again when it is dropped, on every
/// path: a restore is the one place the store removes entries.
struct Untriggered<'a>(&'a Connection);

impl<'a> Untriggered<'a> {
    /// Turns the connection's triggers off.
    fn off(connection: &'a Connection) -> Result<Self, Error> {
        connection
            .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)
            .map_err(fault)?;
        Ok(Self(connection))
    }
}

impl Drop for Untriggered<'_> {
    fn drop(&mut self) {
        // Turning a setting on fails only on a connection that is gone, which runs nothing more.
        let _ = self
            .0
            .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, true);
    }
}

/// Returns the tables a restore replaces whole: every table of the store but the era, the time
/// and the counts of refusals.
fn replaced(connection: &Connection) -> Result<Vec<String>, Error> {
    let mut statement = connection
        .prepare(
            "SELECT name FROM main.sqlite_schema WHERE type = 'table'
                 AND name NOT IN ('era', 'clock', 'refusal') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
             ORDER BY name",
        )
        .map_err(fault)?;
    let names = statement.query_map([], |row| row.get(0)).map_err(fault)?;
    names.map(|name| name.map_err(fault)).collect()
}

/// A row of a database's schema: its type, its name and its statement.
type Described = (String, String, Option<String>);

/// Returns every row of a database's schema but where each is kept, and but the statistics'
/// tables, which are derived from the schema (`schema::priced`) and which an image of a build that
/// keeps none, or of this build, lacks.
fn schema_of(connection: &Connection, database: &str) -> Result<Vec<Described>, Error> {
    let query = format!(
        "SELECT type, name, sql FROM {database}.sqlite_schema
         WHERE name NOT LIKE 'sqlite\\_stat%' ESCAPE '\\' ORDER BY type, name"
    );
    let mut statement = connection.prepare(&query).map_err(fault)?;
    let described = statement
        .query_map([], |row| row.try_into())
        .map_err(fault)?;
    described.map(|row| row.map_err(fault)).collect()
}

/// Puts back what an image holds, as a restore does, attached to the connection for the call;
/// `inside` runs once every table is replaced, while the triggers are off and before the era is
/// set and the commit, the crate's tests' point.
pub(crate) fn restored(
    connection: &mut Connection,
    image: Vec<u8>,
    era: i64,
    inside: Point<'_>,
) -> Result<Heads, Error> {
    let image = whole(image)?;
    connection
        .execute_batch("ATTACH ':memory:' AS incoming")
        .map_err(fault)?;
    // A restore takes an image at another version as no backup it reads, as its port says.
    let opened = opened(connection, &image);
    let opened = if matches!(opened, Err(Error::OtherFormat(_))) {
        Err(Error::Unreadable)
    } else {
        opened
    };
    let restored = opened.and_then(|()| replace(connection, era, inside));
    let detached = connection.execute_batch("DETACH incoming").map_err(fault);
    let restored = restored?;
    detached?;
    Ok(restored)
}

/// Opens the image as the attached database, and holds it to SQLite's check and to the store's
/// own version and schema.
///
/// # Errors
///
/// [`Error::OtherFormat`] with the image's version where SQLite's check passes, the version is
/// another and above 0, and the image holds the store's first table, `era`, which every version
/// of the schema holds; [`Error::Unreadable`] for every other image the store does not take.
fn opened(connection: &mut Connection, image: &[u8]) -> Result<(), Error> {
    connection
        .deserialize_read_exact("incoming", image, image.len(), false)
        .map_err(|_| Error::Unreadable)?;
    let version: i64 = connection
        .query_row("PRAGMA incoming.user_version", [], |row| row.get(0))
        .map_err(|_| Error::Unreadable)?;
    let checked: String = connection
        .query_row("PRAGMA incoming.quick_check", [], |row| row.get(0))
        .map_err(|_| Error::Unreadable)?;
    if checked != "ok" {
        return Err(Error::Unreadable);
    }
    if version != schema::version() {
        let stored: bool = connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM incoming.sqlite_schema
                     WHERE type = 'table' AND name = 'era')",
                [],
                |row| row.get(0),
            )
            .map_err(|_| Error::Unreadable)?;
        return Err(match u64::try_from(version) {
            Ok(holds) if holds > 0 && stored => Error::OtherFormat(holds),
            _ => Error::Unreadable,
        });
    }
    let same = schema_of(connection, "incoming").map_err(|_| Error::Unreadable)?
        == schema_of(connection, "main")?;
    if !same {
        return Err(Error::Unreadable);
    }
    Ok(())
}

/// Reads what an image holds without putting it back, attached to the connection for the call
/// and held to a restore's checks: its heads, the highest count of each kind of id its facts
/// hold, and its time.
pub(crate) fn read_back(connection: &mut Connection, image: Vec<u8>) -> Result<Backed, Error> {
    let image = whole(image)?;
    connection
        .execute_batch("ATTACH ':memory:' AS incoming")
        .map_err(fault)?;
    let read = opened(connection, &image).and_then(|()| held(connection));
    let detached = connection.execute_batch("DETACH incoming").map_err(fault);
    let read = read?;
    detached?;
    Ok(read)
}

/// Returns what the attached image holds that a restore brings: its heads, the highest count of
/// each kind of id its facts hold, and its time.
fn held(connection: &Connection) -> Result<Backed, Error> {
    let heads = heads_in(connection, "incoming")?;
    let mut statement = connection
        .prepare("SELECT space, id FROM incoming.fact")
        .map_err(fault)?;
    let ids = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(fault)?
        .map(|row| {
            let (space, id): (String, String) = row.map_err(fault)?;
            Ok((Space(Name(space)), Id(id)))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let latest: i64 = connection
        .query_row("SELECT latest FROM incoming.clock", [], |row| row.get(0))
        .map_err(fault)?;
    Ok(Backed {
        heads,
        made: made::counted(ids)?,
        latest: Time(natural(latest)?),
    })
}

/// Replaces the store's tables with the attached image's in one `BEGIN IMMEDIATE`, and begins the
/// era.
fn replace(connection: &mut Connection, era: i64, inside: Point<'_>) -> Result<Heads, Error> {
    let tables = replaced(connection)?;
    let replacing = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    begun(&replacing, era)?;
    let untriggered = Untriggered::off(&replacing)?;
    for table in &tables {
        replacing
            .execute_batch(&format!(
                "DELETE FROM main.\"{table}\";
                 INSERT INTO main.\"{table}\" SELECT * FROM incoming.\"{table}\";"
            ))
            .map_err(fault)?;
    }
    inside(&replacing)?;
    drop(untriggered);
    priced::write(&replacing).map_err(fault)?;
    replacing
        .execute_batch(
            "INSERT INTO main.refusal SELECT * FROM incoming.refusal WHERE true
                 ON CONFLICT (space, code, rule, author)
                 DO UPDATE SET count = max(count, excluded.count);
             UPDATE main.clock SET latest = max(latest, (SELECT latest FROM incoming.clock));",
        )
        .map_err(fault)?;
    ended(replacing, era)
}

/// Holds the era a restore or an import begins after the store's.
fn begun(transaction: &Transaction<'_>, era: i64) -> Result<(), Error> {
    let store: i64 = transaction
        .query_row("SELECT era FROM main.era", [], |row| row.get(0))
        .map_err(fault)?;
    if era <= store {
        return Err(Error::StaleEra);
    }
    Ok(())
}

/// Sets the era, reads the heads and commits.
fn ended(transaction: Transaction<'_>, era: i64) -> Result<Heads, Error> {
    transaction
        .execute("UPDATE main.era SET era = ?1", [era])
        .map_err(fault)?;
    let heads = heads(&transaction)?;
    transaction.commit().map_err(fault)?;
    Ok(heads)
}

/// Takes an export's records into a store that holds no ledger, in one `BEGIN IMMEDIATE`; a kind
/// the export's store did not keep is taken as none of it, and an export whose seat's head
/// advanced past the items it holds is refused before it.
pub(crate) fn imported(
    connection: &mut Connection,
    records: &[export::Record],
    era: i64,
) -> Result<Heads, Error> {
    export::complete(records, rows::keeps)?;
    let importing = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    let held: bool = importing
        .query_row("SELECT EXISTS (SELECT 1 FROM head)", [], |row| row.get(0))
        .map_err(fault)?;
    if held {
        return Err(Error::NotEmpty);
    }
    begun(&importing, era)?;
    importing
        .execute_batch("DELETE FROM signal; DELETE FROM last_able; DELETE FROM cursor;")
        .map_err(fault)?;
    rows::fill(&importing, records)?;
    ended(importing, era)
}
