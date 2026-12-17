// SPDX-License-Identifier: Apache-2.0
//! The place in memory: one named database of SQLite's `memdb`, the connection that keeps it for
//! the store's life, and the connections of the handles opened on it.
//!
//! Two connections that each open `:memory:` get two databases, so the database is opened by
//! name, as `file:/<name>?vfs=memdb`, and every connection on the name shares it. SQLite's
//! shared cache would share it too, but it locks by table and refuses a second writer with a
//! lock error that no busy timeout covers, so it is never used. A database in memory is gone
//! when its last connection closes: the keeper, a connection that [`Memory`] holds and never
//! reads, keeps it while the place or any handle on it stands.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::trace::{TraceEvent, TraceEventCodes};
use rusqlite::{Connection, OpenFlags};
use store::Error;

use crate::fault::fault;
use crate::handle::{BUSY, Kept, Shared};
use crate::{Clock, Embedded, schema};

/// Holds one store's database in memory under its name, with the connection that keeps it for
/// the store's life.
///
/// # Examples
///
/// ```
/// use std::pin::pin;
/// use std::task::{Context, Poll, Waker};
///
/// use kernel::shape::ledger::{Id, Name, Space, Time};
/// use munus_store_embedded::{Clock, Memory};
/// use store::{By, Ledger};
///
/// struct Noon;
///
/// impl Clock for Noon {
///     fn now(&self) -> Time {
///         Time(43_200)
///     }
/// }
///
/// let place = Memory::new("an example", Noon)?;
/// let store = place.open()?;
/// let space = Space(Name("a".to_owned()));
/// let mut read = pin!(store.read(&space, By::Facts(vec![Id("f".to_owned())])));
/// let Poll::Ready(Ok(found)) = read.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
///     panic!("a store in memory answers at the first poll");
/// };
/// assert!(found.rows.is_empty());
/// # Ok::<(), store::Error>(())
/// ```
#[derive(Debug)]
pub struct Memory<C> {
    /// What the place shares with its handles.
    shared: Arc<Shared<C>>,
    /// The database's name.
    name: String,
    /// What is told the text of every statement each connection on the place runs, where
    /// anything is: the test that holds that every statement seeks (`schema::priced::tests::plans`).
    heard: Option<Heard>,
}

/// The texts of the statements the connections on a place have run.
pub(crate) type Heard = Arc<Mutex<BTreeSet<String>>>;

impl<C: Clock> Memory<C> {
    /// Returns a new store in memory under `name`, its schema made, holding no ledger.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when SQLite cannot open the database, or when the name already
    /// holds a store: a name is one store's while the store or any handle on it stands.
    pub fn new(name: &str, clock: C) -> Result<Self, Error> {
        Self::made(name, clock, None)
    }

    /// Returns a new store as [`Memory::new`] does, each statement any connection on it runs told
    /// to `heard`.
    #[cfg(test)]
    pub(crate) fn heard(name: &str, clock: C, heard: Heard) -> Result<Self, Error> {
        Self::made(name, clock, Some(heard))
    }

    /// Returns a new store in memory under `name`, each statement told to `heard` where it is any.
    fn made(name: &str, clock: C, heard: Option<Heard>) -> Result<Self, Error> {
        let mut keeper = connect(name, heard.as_ref())?;
        schema::make(&mut keeper)?;
        let shared = Shared {
            kept: Kept::Memory(Mutex::new(keeper)),
            clock,
        };
        Ok(Self {
            shared: Arc::new(shared),
            name: name.to_owned(),
            heard,
        })
    }

    /// Returns a handle on the store, a connection of its own.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when SQLite cannot open the connection.
    pub fn open(&self) -> Result<Embedded<C>, Error> {
        Ok(Embedded::on(
            &self.shared,
            connect(&self.name, self.heard.as_ref())?,
        ))
    }
}

/// Returns a connection on the database in memory of the given name, with the settings every
/// connection takes: the busy timeout, and temporary data in memory; the text of each statement it
/// runs told to `heard`, where it is any.
pub(crate) fn connect(name: &str, heard: Option<&Heard>) -> Result<Connection, Error> {
    let uri = format!("file:/{name}?vfs=memdb");
    let mut connection = Connection::open_with_flags(uri, OpenFlags::default()).map_err(fault)?;
    if let Some(heard) = heard {
        let heard = Arc::clone(heard);
        let told = move |event: TraceEvent<'_>| {
            if let TraceEvent::Stmt(statement, _) = event {
                let text = statement.sql().trim().to_owned();
                heard
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(text);
            }
        };
        (connection.trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, Some(told))).map_err(fault)?;
    }
    connection.busy_timeout(BUSY).map_err(fault)?;
    connection
        .pragma_update(None, "temp_store", "MEMORY")
        .map_err(fault)?;
    Ok(connection)
}

#[cfg(test)]
mod tests {
    use super::connect;

    /// A connection keeps its temporary data in memory.
    ///
    /// Scenario: a connection opened on a database in memory, as every connection of the store
    /// is, asked where SQLite keeps its temporary tables and indexes.
    ///
    /// Expected behavior:
    /// - it answers 2, which is SQLite's `MEMORY`.
    #[test]
    fn a_connection_keeps_its_temporary_data_in_memory() {
        let connection = connect("temporary data", None).unwrap();

        let kept: i64 = connection
            .query_row("PRAGMA temp_store", [], |row| row.get(0))
            .unwrap();

        assert_eq!(kept, 2);
    }
}
