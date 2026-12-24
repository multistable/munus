// SPDX-License-Identifier: Apache-2.0
//! A connection the store opened ([`Connected`]), and the one a call holds ([`Held`]), through
//! which each statement of the call is sent. A statement whose failure ends the connection's
//! session marks the connection, so that the next call opens another in its place before it sends
//! anything: a failure of severity `FATAL` or `PANIC`, which the server, or a pooler in front of
//! it, answers as it ends the session; one whose SQLSTATE says the connection or the server ended,
//! whatever its severity; or the client's own finding that the connection closed. The server
//! closes the connection after such a failure, but its task may not have read the close by the
//! time the next call takes it, and that call would send on it and fail too. Held by
//! `tests/store-postgres/reopened.rs`.

use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::{MutexGuard, SemaphorePermit, watch};
use tokio::time::Instant;
use tokio_postgres::error::{DbError, Severity, SqlState};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Error, Row};

use crate::flight::{Answer, Open, Parameters, Sent};

/// A statement's parameters, each with its type.
type Typed<'a> = [(&'a (dyn ToSql + Sync), Type)];

/// A connection the store opened: its client, the deadline its task cuts it at, none while nothing
/// waits on the server, and whether a statement's failure ended its session.
#[derive(Debug)]
pub(crate) struct Connected {
    /// The client.
    client: Client,
    /// The deadline, as the connection's task reads it.
    deadline: watch::Sender<Option<Instant>>,
    /// Whether a statement sent on it failed in a way that ends its session.
    ended: AtomicBool,
}

impl Deref for Connected {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.client
    }
}

impl Connected {
    /// Returns the connection of `client`, whose task reads its deadline from `deadline`.
    pub(crate) const fn new(client: Client, deadline: watch::Sender<Option<Instant>>) -> Self {
        Self {
            client,
            deadline,
            ended: AtomicBool::new(false),
        }
    }

    /// Sets the deadline `bound` from now, or none where that is past what a time holds.
    pub(crate) fn arm(&self, bound: Duration) {
        self.deadline
            .send_replace(Instant::now().checked_add(bound));
    }

    /// Takes the deadline off.
    pub(crate) fn disarm(&self) {
        self.deadline.send_replace(None);
    }

    /// Whether a call opens another connection in this one's place before it sends anything: the
    /// client found it closed, or a statement an earlier call sent on it ended its session.
    pub(crate) fn lost(&self) -> bool {
        self.client.is_closed() || self.ended.load(Ordering::Acquire)
    }
}

/// A handle's connection, held for the length of one call, its deadline taken off as the call lets
/// it go. Its slot is let go before its permit, so that a call that has a permit finds a slot
/// free. The call sends its statements through it alone, so that a failure that ends the session
/// marks the connection.
#[derive(Debug)]
pub(crate) struct Held<'h> {
    /// The handle's slot, locked for the call.
    slot: MutexGuard<'h, Connected>,
    /// The permit the call holds while it holds the slot.
    _permit: SemaphorePermit<'h>,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.slot.disarm();
    }
}

impl<'h> Held<'h> {
    /// Returns the call's hold of the connection in `slot`, under `permit`.
    pub(crate) const fn new(slot: MutexGuard<'h, Connected>, permit: SemaphorePermit<'h>) -> Self {
        Self {
            slot,
            _permit: permit,
        }
    }

    /// Sends a typed statement, and returns its rows.
    ///
    /// # Errors
    ///
    /// The statement's failure, which marks the connection where it ends the session.
    pub(crate) async fn query_typed(
        &self,
        text: &str,
        parameters: &Typed<'_>,
    ) -> Result<Vec<Row>, Error> {
        self.marked(self.slot.client.query_typed(text, parameters).await)
    }

    /// Sends a typed statement, and returns its one row.
    ///
    /// # Errors
    ///
    /// The statement's failure, which marks the connection where it ends the session, and a
    /// failure where it answers no row or more than one.
    pub(crate) async fn query_typed_one(
        &self,
        text: &str,
        parameters: &Typed<'_>,
    ) -> Result<Row, Error> {
        self.marked(self.slot.client.query_typed_one(text, parameters).await)
    }

    /// Sends a typed statement, and returns its row where it answers one.
    ///
    /// # Errors
    ///
    /// The statement's failure, which marks the connection where it ends the session, and a
    /// failure where it answers more than one row.
    pub(crate) async fn query_typed_opt(
        &self,
        text: &str,
        parameters: &Typed<'_>,
    ) -> Result<Option<Row>, Error> {
        self.marked(self.slot.client.query_typed_opt(text, parameters).await)
    }

    /// Sends a typed statement, and returns how many rows it changed.
    ///
    /// # Errors
    ///
    /// The statement's failure, which marks the connection where it ends the session.
    pub(crate) async fn execute_typed(
        &self,
        text: &str,
        parameters: &Typed<'_>,
    ) -> Result<u64, Error> {
        self.marked(self.slot.client.execute_typed(text, parameters).await)
    }

    /// Sends statements of fixed text, no value in them.
    ///
    /// # Errors
    ///
    /// A statement's failure, which marks the connection where it ends the session.
    pub(crate) async fn batch_execute(&self, text: &str) -> Result<(), Error> {
        self.marked(self.slot.client.batch_execute(text).await)
    }

    /// Returns a typed statement's future in a flight, which sends it at its first poll.
    pub(crate) fn typed<'a>(
        &'a self,
        text: &'a str,
        parameters: &'a Typed<'a>,
    ) -> Sent<'a, Answer> {
        Box::pin(self.query_typed(text, parameters))
    }

    /// Returns the future of fixed text, no value in it, in a flight, which sends it at its first
    /// poll.
    pub(crate) fn fixed(&self, text: &'static str) -> Sent<'_, Answer> {
        Box::pin(async move { self.batch_execute(text).await.map(|()| Vec::new()) })
    }

    /// Returns the rest of a flight that ends its transaction: each of `statements`, typed, in
    /// their order, then `COMMIT`.
    pub(crate) fn committing<'a>(
        &'a self,
        statements: &'a [(String, Parameters<'a>)],
    ) -> Vec<Sent<'a, Answer>> {
        let mut flight: Vec<_> = (statements.iter())
            .map(|(text, parameters)| self.typed(text, parameters))
            .collect();
        flight.push(self.fixed("COMMIT"));
        flight
    }

    /// Returns the guard of a transaction a flight is about to open on the connection, which sends
    /// `ROLLBACK` as it is dropped before the transaction is ended. Nobody reads that answer, so it
    /// marks nothing; the call that dropped it has given the connection back.
    pub(crate) fn open(&self) -> Open<'_> {
        Open::on(&self.slot.client)
    }

    /// Returns `answered`, having marked the connection where its failure ends the session.
    fn marked<T>(&self, answered: Result<T, Error>) -> Result<T, Error> {
        if let Err(failure) = &answered
            && ends(failure)
        {
            self.slot.ended.store(true, Ordering::Release);
        }
        answered
    }
}

/// Whether `failure` ends its connection's session: the client found the connection closed, or the
/// server or a pooler answered an error that [`ended`] reads as the session's end.
pub(crate) fn ends(failure: &Error) -> bool {
    failure.is_closed() || failure.as_db_error().is_some_and(ended)
}

/// Whether `error` is the answer of a server or a pooler that ends the session: its severity is
/// `FATAL` or `PANIC`, read from the field never translated where it is sent, as a server since
/// 9.6 does, and from the other where it is not, as `PgBouncer` sends its own; or its SQLSTATE is
/// of class `08`, a connection's failure, or `57P01` to `57P03`, the server shutting down, so that
/// a severity in another language is read too. Marking a connection that would have lasted costs a
/// new one, no failure.
fn ended(error: &DbError) -> bool {
    let fatal = match error.parsed_severity() {
        Some(severity) => matches!(severity, Severity::Fatal | Severity::Panic),
        None => matches!(error.severity(), "FATAL" | "PANIC"),
    };
    let code = error.code();
    let shutting = [
        SqlState::ADMIN_SHUTDOWN,
        SqlState::CRASH_SHUTDOWN,
        SqlState::CANNOT_CONNECT_NOW,
    ];
    fatal || code.code().starts_with("08") || shutting.contains(code)
}
