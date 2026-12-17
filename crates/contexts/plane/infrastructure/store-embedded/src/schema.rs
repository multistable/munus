// SPDX-License-Identifier: Apache-2.0
//! The schema: the list of migrations, each applied once and in order, and the schema's version,
//! which SQLite keeps in the database's header as `user_version`: the number of migrations
//! applied.
//!
//! A migration on `main` never changes, because a file keeps what it made; a change to the schema
//! is a migration added at the end of the list. The first one makes:
//!
//! | Table | What it serves |
//! |---|---|
//! | `era` | the store's era, in one row: every read gives it, and a commit checks it first |
//! | `head` | each space's head, with the time of its last entry |
//! | `entry` | each entry: its keys and what the plane wrote of it; the index on the space, the id and the author, the author kept with the entry's place among its act's entries, is the record of an act's id, and serves the read by id; an entry is never updated or removed |
//! | `content` | each entry's content, kept apart |
//! | `fact` | each fact's present state |
//! | `fact_party` | the index by party: one row for each party a fact's envelope names |
//! | `measure` | what each step adds to a measure, which no call reads back yet |
//! | `seat_head` | how far each seat's head has advanced, the place of the last item served to it |
//!
//! The second adds what a fact is found by beside its parties, and what takes no revision:
//!
//! | Table | What it serves |
//! |---|---|
//! | `fact`, its column `due` | a fact's next due time, or none; the read by due time is not built |
//! | `fact_region` | the read by overlap of regions: one row for each region a fact covers, by its space and role and its point, or every seat of the role |
//! | `signal` | each signal's last value for what it names: the call that reads it, and the guards of a step |
//! | `refusal` | each count of refusals, by code, rule and author |
//! | `last_able` | the last time the plane could admit anything, for each space |
//!
//! The third keeps what a step appends to a measure by the time of its step's last entry and by
//! the kernel's values of a group, for the read of one group over a window:
//!
//! | Table | What it serves |
//! |---|---|
//! | `appended` | each amount a step adds to one group of a measure, at the time of the step's last entry; the index on the space, the measure and the group, in the order of the steps, serves the read of one group |
//!
//! It drops the first migration's `measure`, whose group held parties alone: until it, the store
//! had only ever been opened in memory, so no database held a row of it. From the store on a file
//! onward, a migration never drops what may hold data.
//!
//! The fourth keeps the store's time in the database, so that every connection and every process
//! on one file shares it:
//!
//! | Table | What it serves |
//! |---|---|
//! | `clock` | the latest time the store gave, in one row: the store's time is never before it |
//!
//! The fifth keeps each follower's saved cursor:
//!
//! | Table | What it serves |
//! |---|---|
//! | `cursor` | each follower's cursor in each space, kept in place of the one before |
//!
//! The sixth keeps what each fact covers, a table for each kind of region, each keyed first by its
//! space and its fact so that a fact's rows are replaced by its key, and each with the index its
//! reads seek by (`cover` says what each read seeks):
//!
//! | Table | What it serves |
//! |---|---|
//! | `cover_seat` | a seat a fact covers: its point, and the type and number it names |
//! | `cover_prefix` | a prefix a fact covers: its text, and the type and number it names |
//! | `cover_interval` | an interval a fact covers: its type, its first and last numbers, and its fork |
//! | `cover_every` | every seat of a role, which a fact covers |
//!
//! It replaces what the second's `fact_region` served, which nothing writes any more.
//!
//! The seventh is the due list's index, in the two orders its two reads need; each holds only the
//! facts whose column `due` holds a time, the fact's one due time, which a step writes and a signal
//! may move (`courier`):
//!
//! | Index | What it serves |
//! |---|---|
//! | `fact_due` | what falls due by a time in every space, the earliest first |
//! | `fact_space_due` | the read by due time, in one space |
//!
//! A file at the sixth version holds each fact's due time as its last step stated it; the
//! seventh builds the index over that column and moves no due time, whatever signals were kept.
//!
//! The eighth keeps what each step serves to a seat's head, item by item:
//!
//! | Table | What it serves |
//! |---|---|
//! | `served` | each item served to a seat's head, at its place on the head from 1, which `seat_head`'s count gives as the step advances it: the read of a seat's head |
//!
//! A file at the seventh version holds the count of each seat's head and no item served, which no
//! read gave back; the eighth serves those heads from the first item served after it.
//!
//! The ninth keeps the last work under each hold, which the commit of the step that is the work
//! writes:
//!
//! | Table | What it serves |
//! |---|---|
//! | `worked` | when the last work under each hold came: the read of a hold's work |
//!
//! The tenth keeps each fact ever keyed at a region, each once, by the region's exact kept form:
//!
//! | Table | What it serves |
//! |---|---|
//! | `begun` | each fact ever keyed at a region, its key the space, the region and the fact, so that the count of a region reads the facts begun there and never every fact |
//!
//! A file at the seventh version moved forward would undercount: it holds no fact keyed before, and
//! the count cannot be rebuilt, since a hold that ended keeps no region, so a hold taken after would
//! be numbered as one before it. So no file of an older version is ever opened, by any path, and one
//! that is moved forward some day must not be moved past the seventh by these migrations alone.
//!
//! The eleventh keeps what each fact counts in, of the measures over live facts:
//!
//! | Table | What it serves |
//! |---|---|
//! | `counted` | each group a fact counts in, the id it counts once there and since when, its key the space, the measure and the group first, so that the count of a group reads what counts in it alone; its index by fact serves a step that states again what a fact counts in |
//!
//! A row stands until its fact's next step, whatever window a read gives: a store ends nothing by
//! itself. A file at the tenth version moved forward would hold no row of a fact written before.
//!
//! The twelfth keeps the turns, which a step or a pull writes (§4.6):
//!
//! | Table | What it serves |
//! |---|---|
//! | `turn` | each turn by its key, whether it is open as written and its bytes; its index on the open turns serves the read of a registration's |
//! | `turn_fetched` | each task a turn fetched, the revision its pull saw and its place in the turn's list; its index by task serves the read of the turns that fetched one |
//!
//! The thirteenth makes no table: it writes, for each task still waiting, the row that finds it
//! within its seat (`file::within`). A file holds the schema at the version it was made at, and a store
//! opens only a file at the version it reads, but for a file at the twelfth, which its opening
//! moves forward by the thirteenth; moving a file further is a command of the host's.

use rusqlite::{Connection, TransactionBehavior};
use store::Error;

use crate::fault::{Unopened, opening};

pub(crate) mod priced;

/// The first migration: the ledger, its index rows, and what a step writes that no call reads.
const LEDGER: &str = "
CREATE TABLE era (one INTEGER PRIMARY KEY CHECK (one = 1), era INTEGER NOT NULL) STRICT;
INSERT INTO era (one, era) VALUES (1, 0);
CREATE TABLE head (
    space TEXT PRIMARY KEY, generation INTEGER NOT NULL, revision INTEGER NOT NULL,
    time INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE TABLE entry (
    space TEXT NOT NULL, revision INTEGER NOT NULL, generation INTEGER NOT NULL,
    time INTEGER NOT NULL, author TEXT NOT NULL, id TEXT NOT NULL, written BLOB NOT NULL,
    PRIMARY KEY (space, revision)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX entry_id ON entry (space, id, author);
CREATE TRIGGER entry_never_changes BEFORE UPDATE ON entry
    BEGIN SELECT RAISE(ABORT, 'an entry never changes'); END;
CREATE TRIGGER entry_never_removed BEFORE DELETE ON entry
    BEGIN SELECT RAISE(ABORT, 'an entry is never removed'); END;
CREATE TABLE content (
    space TEXT NOT NULL, revision INTEGER NOT NULL, content BLOB NOT NULL,
    PRIMARY KEY (space, revision)
) STRICT, WITHOUT ROWID;
CREATE TABLE fact (
    space TEXT NOT NULL, id TEXT NOT NULL, written BLOB NOT NULL, revision INTEGER NOT NULL,
    PRIMARY KEY (space, id)
) STRICT, WITHOUT ROWID;
CREATE TABLE fact_party (
    space TEXT NOT NULL, party TEXT NOT NULL, fact TEXT NOT NULL,
    PRIMARY KEY (space, party, fact)
) STRICT, WITHOUT ROWID;
CREATE INDEX fact_party_fact ON fact_party (space, fact);
CREATE TABLE measure (
    space TEXT NOT NULL, revision INTEGER NOT NULL, place INTEGER NOT NULL,
    measure TEXT NOT NULL, party_group TEXT NOT NULL, amount INTEGER NOT NULL,
    PRIMARY KEY (space, revision, place)
) STRICT, WITHOUT ROWID;
CREATE TABLE seat_head (
    space TEXT NOT NULL, seat TEXT NOT NULL, advanced INTEGER NOT NULL,
    PRIMARY KEY (space, seat)
) STRICT, WITHOUT ROWID;
";

/// The second migration: a fact's due time and its regions, and what takes no revision.
const BESIDE: &str = "
ALTER TABLE fact ADD COLUMN due INTEGER;
CREATE TABLE fact_region (
    space TEXT NOT NULL, role TEXT NOT NULL, point TEXT NOT NULL, fact TEXT NOT NULL,
    PRIMARY KEY (space, role, point, fact)
) STRICT, WITHOUT ROWID;
CREATE INDEX fact_region_fact ON fact_region (space, fact);
CREATE TABLE signal (
    space TEXT NOT NULL, signal TEXT NOT NULL, about TEXT NOT NULL, at INTEGER NOT NULL,
    value BLOB NOT NULL, due INTEGER,
    PRIMARY KEY (space, signal, about)
) STRICT, WITHOUT ROWID;
CREATE TABLE refusal (
    space TEXT NOT NULL, code TEXT NOT NULL, rule TEXT NOT NULL, author TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (space, code, rule, author)
) STRICT, WITHOUT ROWID;
CREATE TABLE last_able (space TEXT PRIMARY KEY, at INTEGER NOT NULL) STRICT, WITHOUT ROWID;
";

/// The third migration: what a step appends to a measure, by its time and its group.
const APPENDED: &str = "
DROP TABLE measure;
CREATE TABLE appended (
    space TEXT NOT NULL, revision INTEGER NOT NULL, place INTEGER NOT NULL,
    measure TEXT NOT NULL, grouped TEXT NOT NULL, time INTEGER NOT NULL, amount INTEGER NOT NULL,
    PRIMARY KEY (space, revision, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX appended_group ON appended (space, measure, grouped, revision, place);
";

/// The fourth migration: the store's time, shared by every connection on the database.
const CLOCK: &str = "
CREATE TABLE clock (one INTEGER PRIMARY KEY CHECK (one = 1), latest INTEGER NOT NULL) STRICT;
INSERT INTO clock (one, latest) VALUES (1, 0);
";

/// The fifth migration: each follower's saved cursor.
const CURSOR: &str = "
CREATE TABLE cursor (
    space TEXT NOT NULL, follower TEXT NOT NULL, generation INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY (space, follower)
) STRICT, WITHOUT ROWID;
";

/// The sixth migration: what each fact covers, a table for each kind of region.
const COVER: &str = "
CREATE TABLE cover_seat (
    space TEXT NOT NULL, fact TEXT NOT NULL, role TEXT NOT NULL, point TEXT NOT NULL,
    within TEXT, number INTEGER,
    PRIMARY KEY (space, fact, role, point)
) STRICT, WITHOUT ROWID;
CREATE INDEX cover_seat_point ON cover_seat (space, role, point);
CREATE INDEX cover_seat_number ON cover_seat (space, role, within, number)
    WHERE number IS NOT NULL;
CREATE TABLE cover_prefix (
    space TEXT NOT NULL, fact TEXT NOT NULL, role TEXT NOT NULL, prefix TEXT NOT NULL,
    within TEXT, number INTEGER,
    PRIMARY KEY (space, fact, role, prefix)
) STRICT, WITHOUT ROWID;
CREATE INDEX cover_prefix_prefix ON cover_prefix (space, role, prefix);
CREATE INDEX cover_prefix_number ON cover_prefix (space, role, within, number)
    WHERE number IS NOT NULL;
CREATE TABLE cover_interval (
    space TEXT NOT NULL, fact TEXT NOT NULL, role TEXT NOT NULL, within TEXT NOT NULL,
    fork INTEGER NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL,
    PRIMARY KEY (space, fact, role, within, first, last)
) STRICT, WITHOUT ROWID;
CREATE INDEX cover_interval_last ON cover_interval (space, role, within, fork, last);
CREATE INDEX cover_interval_first ON cover_interval (space, role, within, fork, first);
CREATE TABLE cover_every (
    space TEXT NOT NULL, fact TEXT NOT NULL, role TEXT NOT NULL,
    PRIMARY KEY (space, fact, role)
) STRICT, WITHOUT ROWID;
CREATE INDEX cover_every_role ON cover_every (space, role);
";

/// The seventh migration: the due list's index, in the order of its read in every space and in
/// the order of its read in one space. The two are one thing, since each read needs its own order.
const DUE: &str = "
CREATE INDEX fact_due ON fact (due) WHERE due IS NOT NULL;
CREATE INDEX fact_space_due ON fact (space, due) WHERE due IS NOT NULL;
";

/// The eighth migration: each item served to a seat's head, at its place on the head.
const SERVED: &str = "
CREATE TABLE served (
    space TEXT NOT NULL, seat TEXT NOT NULL, place INTEGER NOT NULL, word TEXT NOT NULL,
    fact TEXT NOT NULL,
    PRIMARY KEY (space, seat, place)
) STRICT, WITHOUT ROWID;
";

/// The ninth migration: the last work under each hold.
const WORKED: &str = "
CREATE TABLE worked (
    space TEXT NOT NULL, hold TEXT NOT NULL, at INTEGER NOT NULL,
    PRIMARY KEY (space, hold)
) STRICT, WITHOUT ROWID;
";

/// The tenth migration: each fact ever keyed at a region, by the region's exact kept form.
const BEGUN: &str = "
CREATE TABLE begun (
    space TEXT NOT NULL, region TEXT NOT NULL, fact TEXT NOT NULL,
    PRIMARY KEY (space, region, fact)
) STRICT, WITHOUT ROWID;
";

/// The eleventh migration: what each fact counts in, of the measures over live facts.
const COUNTED: &str = "
CREATE TABLE counted (
    space TEXT NOT NULL, measure TEXT NOT NULL, grouped TEXT NOT NULL, fact TEXT NOT NULL,
    once TEXT NOT NULL, since INTEGER NOT NULL,
    PRIMARY KEY (space, measure, grouped, fact, once)
) STRICT, WITHOUT ROWID;
CREATE INDEX counted_fact ON counted (space, fact);
";

/// The twelfth migration: the turns, and the tasks each fetched.
const TURN: &str = "
CREATE TABLE turn (
    space TEXT NOT NULL, registration TEXT NOT NULL, incarnation INTEGER NOT NULL,
    name TEXT NOT NULL, open INTEGER NOT NULL, written BLOB NOT NULL,
    PRIMARY KEY (space, registration, incarnation, name)
) STRICT, WITHOUT ROWID;
CREATE INDEX turn_open ON turn (space, registration) WHERE open = 1;
CREATE TABLE turn_fetched (
    space TEXT NOT NULL, registration TEXT NOT NULL, incarnation INTEGER NOT NULL,
    name TEXT NOT NULL, task TEXT NOT NULL, revision INTEGER NOT NULL, place INTEGER NOT NULL,
    PRIMARY KEY (space, registration, incarnation, name, task)
) STRICT, WITHOUT ROWID;
CREATE INDEX turn_fetched_task ON turn_fetched (space, task, revision);
";

/// The thirteenth migration: no table; its rows are `file::within`'s.
const WITHIN: &str = "";

/// Every migration, in the order it is applied.
const MIGRATIONS: [&str; 13] = [
    LEDGER, BESIDE, APPENDED, CLOCK, CURSOR, COVER, DUE, SERVED, WORKED, BEGUN, COUNTED, TURN,
    WITHIN,
];

/// Returns the version of the schema the store reads: the number of its migrations.
pub(crate) fn version() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// Makes the schema in a database that holds none: applies every migration, sets the schema's
/// version and writes the planner's statistics (`priced`), in one transaction.
///
/// # Errors
///
/// [`Unopened::Store`] with [`Error::Unavailable`] when the database already holds a schema,
/// which is a store's, or when SQLite fails; [`Unopened::Full`] when SQLite answers that the
/// volume has no room; nothing is made then.
pub(crate) fn make(connection: &mut Connection) -> Result<(), Unopened> {
    let made = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(opening)?;
    let holds: i64 = made
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(opening)?;
    if holds != 0 {
        return Err(Unopened::Store(Error::Unavailable));
    }
    for migration in MIGRATIONS {
        made.execute_batch(migration).map_err(opening)?;
    }
    made.pragma_update(None, "user_version", version())
        .map_err(opening)?;
    priced::write(&made).map_err(opening)?;
    made.commit().map_err(opening)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use store::Error;

    use super::{MIGRATIONS, Unopened, make};

    /// The 64-bit FNV-1a hash of each migration that has landed, in the order of the list.
    ///
    /// A file keeps what its migrations made, so a migration that has landed never changes: a
    /// change to its text, a space or a comment included, changes its hash here and fails the
    /// test that holds it. A migration added at the end of the list adds its hash here.
    const LANDED: [u64; 13] = [
        0x3636_16c9_c39b_01a5,
        0x1e41_0348_3bf9_ef81,
        0xb41e_309e_616f_44bf,
        0x1015_ef38_4f84_d0bb,
        0xe705_84a6_59a5_6c0e,
        0x1eca_2071_c627_52f3,
        0xa14a_d2db_2f5d_b07a,
        0x66b6_99b1_3696_2b6c,
        0x3638_3661_bf1e_31f4,
        0x209e_428f_6730_19dd,
        0x51d6_f563_8f9d_ddc0,
        0xf746_d821_a784_b003,
        0xcbf2_9ce4_8422_2325,
    ];

    /// How many migrations landed while the store had only been opened in memory; each after
    /// them drops nothing.
    const IN_MEMORY_ALONE: usize = 3;

    /// Returns the 64-bit FNV-1a hash of a text, a hash no dependency is needed for.
    fn hashed(text: &str) -> u64 {
        text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }

    /// Every migration that has landed keeps its text.
    ///
    /// Scenario: the store's list of migrations, each hashed whole and compared with the hash
    /// it had when it landed.
    ///
    /// Expected behavior:
    /// - the list holds a hash for every migration and no more;
    /// - each migration's hash is the one it landed with.
    #[test]
    fn every_migration_that_has_landed_keeps_its_text() {
        let found: Vec<u64> = MIGRATIONS
            .iter()
            .map(|migration| hashed(migration))
            .collect();

        assert_eq!(found.len(), LANDED.len());
        assert_eq!(found, LANDED);
    }

    /// No migration after those of the store in memory alone drops anything.
    ///
    /// Scenario: every migration after the third, the last made while no file had held a store,
    /// read for the word that drops a table, a column, an index or a trigger, in any case.
    ///
    /// Expected behavior:
    /// - none of them holds it.
    #[test]
    fn no_migration_after_those_of_the_store_in_memory_alone_drops_anything() {
        let dropping: Vec<usize> = MIGRATIONS
            .iter()
            .enumerate()
            .skip(IN_MEMORY_ALONE)
            .filter(|(_, migration)| migration.to_uppercase().contains("DROP"))
            .map(|(place, _)| place + 1)
            .collect();

        assert_eq!(dropping, Vec::<usize>::new());
    }

    /// The schema's version is the number of migrations, and a schema is made once.
    ///
    /// Scenario: a database in memory that holds nothing has the schema made, and then is asked
    /// to make it again.
    ///
    /// Expected behavior:
    /// - after the first, `user_version` is 13, the number of migrations;
    /// - the second answers `unavailable`, and the version is still 13.
    #[test]
    fn the_schema_s_version_is_the_number_of_migrations_and_a_schema_is_made_once() {
        let mut connection = Connection::open_in_memory().unwrap();
        let version = |connection: &Connection| -> i64 {
            connection
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap()
        };

        let first = make(&mut connection);
        let after_first = version(&connection);
        let second = make(&mut connection);

        assert_eq!((first, after_first), (Ok(()), 13));
        assert_eq!(
            (second, version(&connection)),
            (Err(Unopened::Store(Error::Unavailable)), 13)
        );
    }

    /// An entry is never updated nor removed, whatever asks it of the database.
    ///
    /// Scenario: a connection on a database in memory with the store's schema made holds one
    /// entry, and is then asked in SQL to change what was written of it and to remove it, as no
    /// call of the port can (§1.1).
    ///
    /// Expected behavior:
    /// - the update is refused, saying that an entry never changes;
    /// - the removal is refused, saying that an entry is never removed;
    /// - the entry reads back as it was written.
    #[test]
    fn an_entry_is_never_updated_nor_removed_whatever_asks_it_of_the_database() {
        let mut connection = Connection::open_in_memory().unwrap();
        make(&mut connection).unwrap();
        connection
            .execute(
                "INSERT INTO entry (space, revision, generation, time, author, id, written)
                 VALUES ('a', 1, 1, 1, 'plane()', 'x', CAST('as written' AS BLOB))",
                [],
            )
            .unwrap();

        let updated = connection
            .execute("UPDATE entry SET written = CAST('changed' AS BLOB)", [])
            .map_err(|refused| refused.to_string());
        let removed = connection
            .execute("DELETE FROM entry", [])
            .map_err(|refused| refused.to_string());
        let kept: Vec<u8> = connection
            .query_row("SELECT written FROM entry WHERE id = 'x'", [], |row| {
                row.get(0)
            })
            .unwrap();

        assert_eq!(updated, Err("an entry never changes".to_owned()));
        assert_eq!(removed, Err("an entry is never removed".to_owned()));
        assert_eq!(kept, b"as written");
    }

    /// Making the schema where the database has no room answers a full volume, and makes nothing.
    ///
    /// Scenario: a connection on a database in memory that may hold two pages at most, as a
    /// volume with no room left holds no more; the schema made on it.
    ///
    /// Expected behavior:
    /// - the making answers `Unopened::Full`, SQLite's `SQLITE_FULL` named;
    /// - the database is still at version 0.
    #[test]
    fn making_the_schema_with_no_room_answers_a_full_volume_and_makes_nothing() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.pragma_update(None, "max_page_count", 2).unwrap();

        let made = make(&mut connection);

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!((made, version), (Err(Unopened::Full), 0));
    }
}
