// SPDX-License-Identifier: Apache-2.0
//! A handle on a store on Postgres: its connections, one or a pool ([`connect::Connect`]), each
//! held under an asynchronous lock for the length of a call, how a connection is opened, what the
//! store lacks, and the store's time.
//!
//! A call takes a free connection of its handle's, and waits for one where every one is held. A
//! connection found lost as a call takes it is opened again first, as an opening opens one: one
//! the server or a pooler ended, or the network lost, whether the connection's task read the loss
//! while no call held it, as `Client::is_closed` says, or an earlier call's statement met it,
//! answered with the end of its session before the task read the close ([`held`]). A password given
//! apart from the address is read at each connection, a file's as it stands then. This is how
//! deadpool-postgres recycles a connection of `tokio-postgres`: a closed one is never handed out
//! again, and a new one is made in its place. A call that takes a closed connection has sent
//! nothing on it, so opening another first is safe; a call that met the loss answers
//! [`Error::Unavailable`], and no statement is ever sent again: a commit whose answer was lost may
//! have landed, and only its caller's retry under the act's id may make it again, which the ledger
//! then refuses or lands once. A fresh connection that is not opened answers its call, and the next
//! call tries once more. Held by `tests/store-postgres/reopened.rs`.
//!
//! No wait of a server's on its store is left without a bound, since a server that hangs, or a
//! network that drops what it carries, answers nothing and closes nothing; a migration's are, but
//! for its wait on another's lock ([`crate::Schema::migrate`]). An opening, a place's or one in a
//! lost connection's place, is bounded whole by the place's timeout ([`connect::TIMEOUT`] unless
//! its [`connect::Connect`] names another): the driver's handshake, then each statement it sends,
//! the user's rights read at a start among them, which the connection's task cuts once the
//! timeout has passed. A call waits for the server at
//! most the place's bound on an answer ([`connect::ANSWERED`] unless it names another): it sets a
//! deadline on its connection as it takes it, and takes it off as it lets it go; where the deadline
//! passes first, the connection's task ends, which closes it, so that the call answers
//! unavailable, and the next call that takes it opens another first, as for one the server ended.
//! A cut commit may have landed, as any whose answer was lost. The task cuts only under the
//! deadline's lock, where the deadline it read is still set and has passed, and closes the
//! connection before it lets the lock go (held by this module's tests); a call takes its deadline
//! off under the same lock as it lets the connection go, before its slot is free to the next call.
//! So a deadline that passes as a call lets its connection go either cut it first, before the call
//! could take the deadline off, and the next call finds the connection closed and opens another;
//! or was taken off by then, and cuts nothing: it never closes a connection a later call took.
//! Neither keepalives nor `tcp_user_timeout` would find a server that hangs while its host's
//! network answers. Held by `tests/store-postgres/hung.rs`.
//!
//! The store's time is the database's clock in whole seconds, held never to run back by the
//! latest time the store gave, which the table `clock` keeps: one statement reads the clock,
//! moves the kept time forward where the clock is past it, and answers the later of the two, so
//! that every handle and every process on one store shares it.

use std::future::{pending, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use kernel::shape::ledger::Time;
use store::kept::keys::natural;
use store::{Capability, Error, Store};
use tokio::runtime::Handle;
use tokio::sync::{Mutex, Semaphore, watch};
use tokio::time::{Instant, sleep_until};
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Config, NoTls};

pub(crate) mod connect;
mod held;
#[cfg(test)]
mod tests;
pub(crate) mod tls;

pub(crate) use held::{Connected, Held, ends};

use tls::{Transport, untrusted};

use crate::fault::{column, fault};
use crate::migration::{version, written};
use crate::unopened::{Settings, Unopened, opened, settled};

/// The settings a commit's durability rests on, as the connection answers them.
const SETTINGS: &str = "SELECT current_setting('server_version_num')::bigint,
    current_setting('fsync'), current_setting('synchronous_commit'),
    current_setting('full_page_writes')";

/// Whether the database holds the schema, and the first thing it holds but the store's table
/// `version`, its key and its types, by its kind and name.
pub(crate) const HELD: &str = "SELECT
    EXISTS (SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname = $1),
    (SELECT held.kind || ' `' || held.name || '`' FROM (
        SELECT 1 AS rank, 'the relation' AS kind, class.relname::text AS name
            FROM pg_catalog.pg_class AS class JOIN pg_catalog.pg_namespace AS named
                ON named.oid = class.relnamespace WHERE named.nspname = $1
                AND class.relname NOT IN ('version', 'version_pkey')
        UNION ALL SELECT 2, 'the function', proc.proname::text
            FROM pg_catalog.pg_proc AS proc JOIN pg_catalog.pg_namespace AS named
                ON named.oid = proc.pronamespace WHERE named.nspname = $1
        UNION ALL SELECT 3, 'the type', kind.typname::text
            FROM pg_catalog.pg_type AS kind JOIN pg_catalog.pg_namespace AS named
                ON named.oid = kind.typnamespace WHERE named.nspname = $1
                AND kind.typname NOT IN ('version', '_version')
    ) AS held ORDER BY held.rank, held.name LIMIT 1)";

/// The schema's version, as its table keeps it.
pub(crate) const READ_VERSION: &str = "SELECT version FROM {s}.version";

/// How long a statement of the store's waits for a lock, ten seconds: fixed text, no value in it,
/// said here alone so that every place that sets it takes it from one text, each transaction the
/// store opens for itself (`SET LOCAL`), and the session of a place opened at the database's own
/// address (`SET`, [`crate::Schema::direct`]).
macro_rules! lock_wait {
    () => {
        "lock_timeout = '10s'"
    };
}

pub(crate) use lock_wait;

/// How a place reaches the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reached {
    /// At an address a transaction pooler may stand at, so that no setting of a session is taken.
    Pooled,
    /// At the database's own address, where a setting of a connection's session stays with it.
    Direct,
}

/// The store's lock wait ([`lock_wait`]), for the whole session of a connection of a place opened at
/// the database's own address ([`crate::Schema::direct`]).
pub(crate) const WAITING: &str = concat!("SET ", lock_wait!());

/// What a store on Postgres lacks: it starts no era at the promotion of a replica. Every commit is
/// flushed before it is answered, as the settings read back at every connection hold, each handle
/// is a connection of its own, and a backup is the store's own, so it keeps what it commits, serves
/// several writers and gives a backup at one revision.
const LACKS: &[Capability] = &[Capability::Failover];

/// The store's time: the database's clock, or the latest time the store gave where the clock ran
/// back, moved forward in the same statement where the clock is past it.
const TIME: &str = "WITH now AS (
        SELECT floor(extract(epoch FROM clock_timestamp()))::bigint AS at
    ), moved AS (
        UPDATE {s}.clock SET latest = now.at FROM now WHERE clock.latest < now.at RETURNING latest
    )
    SELECT greatest((SELECT latest FROM moved), (SELECT latest FROM {s}.clock), (SELECT at FROM now))";

/// Holds what a place and every handle on it share: how to connect, the schema, and the runtime
/// each connection runs on.
#[derive(Debug)]
pub(crate) struct Shared {
    /// How a connection is made.
    pub(crate) config: Config,
    /// What a connection speaks over: TLS, verified, or none.
    pub(crate) transport: Transport,
    /// The password given apart from the address, read at each connection.
    pub(crate) password: Option<connect::Password>,
    /// How long a connection is waited for.
    pub(crate) timeout: Duration,
    /// How long a call's answer is waited for.
    pub(crate) answered: Duration,
    /// How the place reaches the database: at an address a transaction pooler may stand at, or at
    /// the database's own, where each connection's session waits for a lock as a commit does
    /// ([`WAITING`]).
    pub(crate) reached: Reached,
    /// The schema's name, as it was given.
    pub(crate) name: String,
    /// The schema's name as an identifier in a statement's text.
    pub(crate) quoted: String,
    /// The runtime each connection's task runs on.
    pub(crate) runtime: Handle,
}

/// Holds a store on Postgres's connections, one or a pool, and serves the port's groups of a step
/// and of what takes no revision through them.
#[derive(Debug)]
pub struct Postgres {
    /// What the handle shares with its place.
    shared: Arc<Shared>,
    /// The handle's own connections, each held by one call at a time.
    slots: Vec<Mutex<Connected>>,
    /// A permit for each connection, so that a call waits only where every one is held.
    free: Semaphore,
}

impl Postgres {
    /// Returns a handle on the store `shared` keeps, through the connections its place opened.
    pub(crate) fn on(shared: Arc<Shared>, clients: Vec<Connected>) -> Self {
        let free = Semaphore::new(clients.len());
        let slots = clients.into_iter().map(Mutex::new).collect();
        Self {
            shared,
            slots,
            free,
        }
    }

    /// Returns a connection of the handle's, for one call, once one is free, its deadline set at
    /// the place's bound on an answer: where it is found lost once that is set, closed or its
    /// session ended by an earlier call's statement, one fresh connection opened in its place first,
    /// within the place's timeout, its deadline set so too.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] where the fresh connection is not opened within the timeout or the
    /// server is not reached, and what an opening answers where a setting or the schema's version
    /// is not what the store needs; the closed connection stays, and the next call tries again.
    pub(crate) async fn client(&self) -> Result<Held<'_>, Error> {
        let permit = self.free.acquire().await.map_err(|_| Error::Unavailable)?;
        let mut slot = match self.slots.iter().find_map(|slot| slot.try_lock().ok()) {
            Some(slot) => slot,
            None => match self.slots.first() {
                Some(first) => first.lock().await,
                None => return Err(Error::Unavailable),
            },
        };
        slot.arm(self.shared.answered);
        if slot.lost() {
            *slot = connection(&self.shared).await?;
            slot.arm(self.shared.answered);
        }
        Ok(Held::new(slot, permit))
    }

    /// Returns a statement's text for the handle's schema.
    pub(crate) fn sql(&self, template: &str) -> String {
        written(template, &self.shared.quoted)
    }

    /// Returns the schema's name, as it was given.
    pub(crate) fn schema(&self) -> &String {
        &self.shared.name
    }

    /// Returns the store's time: the database's clock, or the latest the store gave where the
    /// clock ran back.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the server does not answer; [`Error::Unreadable`] when the
    /// time kept is below zero.
    pub(crate) async fn now(&self) -> Result<Time, Error> {
        let client = self.client().await?;
        let row = client
            .query_typed_one(&self.sql(TIME), &[])
            .await
            .map_err(fault)?;
        natural(column(&row, 0)?).map(Time)
    }
}

impl Store for Postgres {
    fn lacks(&self) -> &[Capability] {
        LACKS
    }
}

/// Returns a handle's connection once the schema's version is read back as the one the store
/// reads, within the place's timeout: the one its place opens, and each one opened again once it
/// was lost.
pub(crate) async fn connection(shared: &Shared) -> Result<Connected, Unopened> {
    let client = opening(shared).await?;
    let read = client
        .query_typed_opt(&written(READ_VERSION, &shared.quoted), &[])
        .await;
    let holds: Option<i64> = match read {
        Ok(Some(row)) => Some(opened(&row, 0)?),
        Ok(None) => None,
        Err(failure) if failure.code() == Some(&SqlState::UNDEFINED_TABLE) => {
            return Err(unmade(&client, shared).await);
        }
        Err(failure) => return Err(Unopened::Store(fault(failure))),
    };
    match holds {
        None => Err(Unopened::Unmade {
            schema: shared.name.clone(),
        }),
        Some(holds) if holds != version() => Err(Unopened::Version {
            holds,
            reads: version(),
        }),
        Some(_) => {
            if shared.reached == Reached::Direct {
                (client.batch_execute(WAITING).await)
                    .map_err(|failure| Unopened::Store(fault(failure)))?;
            }
            client.disarm();
            Ok(client)
        }
    }
}

/// Returns a connection to the database, its task running on the place's runtime, once its
/// settings are read back as the store needs them, its deadline still set at the place's timeout
/// from its start: the driver's handshake is bounded by it, and each statement after it by the
/// connection's task, which cuts it there, until its caller takes the deadline off. So what the
/// caller reads first, the version or the user's rights, is bounded with the opening.
pub(crate) async fn opening(shared: &Shared) -> Result<Connected, Unopened> {
    let at = Instant::now().checked_add(shared.timeout);
    let mut config = shared.config.clone();
    config.connect_timeout(shared.timeout);
    if let Some(password) = &shared.password {
        config.password(password.read()?);
    }
    let unanswered = |_| Unopened::Store(Error::Unavailable);
    let client = match &shared.transport {
        Transport::Plain => {
            let handshake = tokio::time::timeout(shared.timeout, config.connect(NoTls));
            let (client, connection) = (handshake.await.map_err(unanswered)?)
                .map_err(|failure| Unopened::Store(fault(failure)))?;
            watched(shared, client, connection, at)
        }
        Transport::Verified(verifying) => {
            let refused = |failure: tokio_postgres::Error| match untrusted(&failure) {
                Some(cause) => Unopened::Untrusted {
                    bundle: verifying.bundle.clone(),
                    cause,
                },
                None => Unopened::Store(fault(failure)),
            };
            let handshake = tokio::time::timeout(shared.timeout, config.connect(verifying.clone()));
            let (client, connection) = (handshake.await.map_err(unanswered)?).map_err(refused)?;
            watched(shared, client, connection, at)
        }
    };
    let found = client
        .query_typed_one(SETTINGS, &[])
        .await
        .map_err(|failure| Unopened::Store(fault(failure)))?;
    settled(Settings {
        server: opened(&found, 0)?,
        fsync: opened(&found, 1)?,
        synchronous_commit: opened(&found, 2)?,
        full_page_writes: opened(&found, 3)?,
    })?;
    Ok(client)
}

/// Returns the connection of `client`, its task, which runs `connection`, spawned on the place's
/// runtime under the deadline `at`.
fn watched<C>(shared: &Shared, client: Client, connection: C, at: Option<Instant>) -> Connected
where
    C: Future + Send + 'static,
{
    let (deadline, read) = watch::channel(at);
    // The connection's task ends when its client is dropped, or with the failure that ends it,
    // which each call of the client answers in its place, or once its deadline passes.
    drop(shared.runtime.spawn(cut(connection, read)));
    Connected::new(client, deadline)
}

/// What a connection's task woke to.
enum Woke {
    /// The connection ended.
    Ended,
    /// Its deadline was set again, or taken off.
    Moved,
    /// Its client was let go, and no deadline is set again.
    Gone,
    /// Its deadline passed, as it was read before.
    Passed,
}

/// Runs `connection` until it ends, or until the deadline `deadline` reads passes, which cuts it
/// where that deadline is still set, read again under its lock: the connection is dropped before
/// the lock is let go, its socket closed, and each statement in flight on it answers that it
/// closed. A deadline set again, or taken off, by then cuts nothing. Once its client is let go,
/// the last deadline set still stands.
async fn cut<C: Future>(connection: C, mut deadline: watch::Receiver<Option<Instant>>) {
    let mut connection = Box::pin(connection);
    let mut watching = true;
    loop {
        let woke = {
            let at = *deadline.borrow_and_update();
            let mut moved = pin!(deadline.changed());
            let mut passed = pin!(async move {
                match at {
                    Some(at) => sleep_until(at).await,
                    None => pending().await,
                }
            });
            poll_fn(|context| {
                if connection.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Woke::Ended);
                }
                if watching {
                    match moved.as_mut().poll(context) {
                        Poll::Ready(Ok(())) => return Poll::Ready(Woke::Moved),
                        Poll::Ready(Err(_)) => return Poll::Ready(Woke::Gone),
                        Poll::Pending => {}
                    }
                }
                if passed.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Woke::Passed);
                }
                Poll::Pending
            })
            .await
        };
        match woke {
            Woke::Ended => return,
            Woke::Passed => match kept(connection, &deadline) {
                Some(again) => connection = again,
                None => return,
            },
            Woke::Moved => {}
            Woke::Gone => watching = false,
        }
    }
}

/// Returns `connection` where the deadline `deadline` holds, read again under its lock, no longer
/// stands passed, as one a call set again or took off since it was read; else drops it before it
/// lets the lock go, which cuts it, so that a call that sets its deadline after reads it closed.
fn kept<C>(
    connection: Pin<Box<C>>,
    deadline: &watch::Receiver<Option<Instant>>,
) -> Option<Pin<Box<C>>> {
    let set = deadline.borrow();
    if set.is_some_and(|at| at <= Instant::now()) {
        drop(connection);
        drop(set);
        None
    } else {
        Some(connection)
    }
}

/// Returns why a schema whose table `version` was not found holds no store: the database holds
/// no such schema; it holds what is not the store's, which no migration takes; or it holds
/// nothing, which a migration makes the store in.
async fn unmade(client: &Client, shared: &Shared) -> Unopened {
    let named: [(&(dyn ToSql + Sync), Type); 1] = [(&shared.name, Type::TEXT)];
    let held = match client.query_typed_one(HELD, &named).await {
        Ok(row) => (opened::<bool>(&row, 0), opened::<Option<String>>(&row, 1)),
        Err(failure) => return Unopened::Store(fault(failure)),
    };
    let schema = shared.name.clone();
    match held {
        (Ok(false), _) => Unopened::Missing { schema },
        (Ok(true), Ok(Some(found))) => Unopened::Holds { schema, found },
        (Ok(true), Ok(None)) => Unopened::Unmade { schema },
        (Err(refused), _) | (_, Err(refused)) => refused,
    }
}
