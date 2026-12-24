// SPDX-License-Identifier: Apache-2.0
//! The one write: a step committed in one short `READ COMMITTED` transaction of two flights, on the
//! row of the space's head.
//!
//! Before any statement, each number the step names is held below 2^63, the first and last point
//! of an interval a fact covers among them, and a step that names a greater one is refused whole.
//! The first flight (`looked`) opens the transaction and moves the head from the one the step
//! expects to the bookmark of its last entry: an update that matches only the expected generation
//! and revision, or, from the empty head, an insert that does nothing where a head stands. A second
//! writer on the same head waits on its row, finds no row to update once the first commits, and is
//! told the head moved; no lock of the session is taken. Then, each statement after the move and so
//! after any wait on it: the era, with the head as it stands and the time of the entry the step
//! follows; the lock keyed by each fact whose signal the step rests on, of the transaction's
//! ([`LOCKED`]), which a keep over a value of that fact takes too (`beside`); each signal the step
//! rests on, by its time or by its value, `FOR SHARE`, so that no keep changes it before the commit
//! ends; each turn the step writes, held so that no pull moves it before the commit ends; whether
//! an author already holds the id of an act the step opens, its first entry under that author and
//! id; and, where the step makes a fact, whether one is under an id that already names a fact.
//!
//! The checks are then made in the port's order on what the flight read: the era, the head, each
//! signal by its time and then by its value, every changed one named in the step's order, each
//! turn, every moved one named so too, and the step's form, one check at a time over the whole
//! step: an entry, each entry next, no time behind, no id recorded, no fact made twice (§1.1; §9,
//! clauses 2, 3 and 9). The bound, the rows a fact covers, the head as a store keeps it and the
//! checks of the step's form but the id recorded and the fact made twice are the port's
//! `kept::form`, which every store shares. On any answer but a landing the transaction is rolled
//! back, and nothing is written.
//!
//! The second flight (`written`) writes the step, a statement a table over arrays, and then
//! `COMMIT`. A statement that fails aborts the transaction, so its `COMMIT` rolls it back, and the
//! commit answers that the store is unavailable. A commit answers only once `COMMIT` has returned,
//! which the settings read back at every connection make once the step is flushed.

use kernel::shape::ledger::{Generation, Id, Name, Signal};
use store::kept::form::{self, Head, bounded};
use store::kept::keys;
use store::{Commit, Error, Moved, Recorded, Step};
use tokio_postgres::types::{ToSql, Type};

use self::looked::{Looked, looked};
use self::turned::Key;
use crate::Postgres;
use crate::fault::fault;
use crate::flight::{Open, Parameters};
use crate::handle::Held;

mod carried;
mod looked;
mod turned;
mod written;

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

/// The opening of a commit's transaction, with how long a statement waits for a lock
/// ([`lock_wait`]). A restore and an import open theirs so too.
pub(crate) const BEGIN: &str = concat!(
    "BEGIN ISOLATION LEVEL READ COMMITTED; SET LOCAL ",
    lock_wait!()
);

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

/// Commits a step if its numbers are below 2^63, its era is the store's, the space's head the one
/// it expects, each signal it rests on unchanged, by its time or by its value, and each turn it
/// writes still the one it was read over.
pub(crate) async fn commit(store: &Postgres, step: &Step) -> Result<Commit, Error> {
    committed(store, step, BEGIN, || ()).await
}

/// Commits a step as [`commit`] does, its first flight opened by `opening`, and runs `point`, a
/// point of the crate's tests, once that flight is answered and before the checks: where the kill
/// harness's pair holds its child, the head moved inside the transaction `opening` began, and
/// nothing else written. A commit answers only once `COMMIT` has returned.
pub(crate) async fn committed(
    store: &Postgres,
    step: &Step,
    opening: &'static str,
    point: impl FnOnce(),
) -> Result<Commit, Error> {
    bounded(step)?;
    let regions = form::regions(step)?;
    let client = store.client().await?;
    let mut open = client.open();
    let looked = looked(store, &client, step, opening).await;
    point();
    let decided = match looked {
        Ok(looked) => decided(step, &looked),
        Err(error) => Err(error),
    };
    match decided {
        Ok(Decided::Lands(last)) => {
            let answered = written::written(store, &client, step, last, &regions).await;
            open.ended();
            answered.map(|()| Commit::Landed(last.at))
        }
        Ok(Decided::Moved(moved)) => {
            rolled_back(&client, &mut open).await?;
            Ok(Commit::Moved(moved))
        }
        Err(error) => {
            rolled_back(&client, &mut open).await?;
            Err(error)
        }
    }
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
}

/// Ends the commit's transaction with nothing written.
///
/// # Errors
///
/// [`Error::Unavailable`] when the server does not answer, so that a transaction never stays open
/// unseen on a connection a call gave back.
pub(crate) async fn rolled_back(client: &Held<'_>, open: &mut Open<'_>) -> Result<(), Error> {
    let answered = client.batch_execute("ROLLBACK").await;
    open.ended();
    answered.map_err(fault)
}

/// Names what the checks decided: the step lands at its last entry, or something it rests on
/// moved.
enum Decided<'a> {
    /// The step lands; its last entry.
    Lands(&'a Recorded),
    /// What moved.
    Moved(Moved),
}

/// Checks in the port's order what the first flight read: the era, the head, each signal by its
/// time and then by its value, each turn, then the step's form, the acts it opens and the facts
/// it makes.
fn decided<'a>(step: &'a Step, looked: &Looked) -> Result<Decided<'a>, Error> {
    if looked.era != step.era {
        return Err(Error::StaleEra);
    }
    let held = looked.moved_from.unwrap_or(looked.now.at == step.expected);
    if !held {
        return Ok(Decided::Moved(Moved::Head { now: looked.now.at }));
    }
    let last = |signal: Signal, about: &Id| {
        let key = (
            keys::signal(signal).as_bytes().to_vec(),
            about.0.as_bytes().to_vec(),
        );
        looked.signals.get(&key)
    };
    let timed = (step.signals.iter())
        .filter(|guard| {
            let at = last(guard.signal, &guard.about).map(|(at, _)| *at);
            at != i64::try_from(guard.at.0).ok()
        })
        .map(|guard| (guard.signal, guard.about.clone()));
    let valued = (step.values.iter())
        .filter(|over| {
            let value = last(over.signal, &over.about).map(|(_, value)| value);
            value != over.read.as_ref()
        })
        .map(|over| (over.signal, over.about.clone()));
    let changed: Vec<(Signal, Id)> = timed.chain(valued).collect();
    if !changed.is_empty() {
        return Ok(Decided::Moved(Moved::Signal { changed }));
    }
    let mut turned: Vec<(Id, Generation, Name)> = Vec::new();
    for over in &step.turns {
        let key = Key::from(&over.turn)?;
        let stands = match &over.read {
            Some(read) => looked.turns.get(&key) == Some(read),
            None => looked.opened.contains(&key),
        };
        if !stands {
            let turn = &over.turn;
            turned.push((
                turn.registration.clone(),
                turn.incarnation,
                turn.name.clone(),
            ));
        }
    }
    if !turned.is_empty() {
        return Ok(Decided::Moved(Moved::Turn { changed: turned }));
    }
    let expected = Head {
        at: step.expected,
        time: looked.followed,
    };
    let last = form::checked(step, &expected)?;
    if looked.recorded {
        return Err(Error::IdRecorded);
    }
    if looked.made_twice {
        return Err(Error::MadeTwice);
    }
    Ok(Decided::Lands(last))
}
