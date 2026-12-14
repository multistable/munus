// SPDX-License-Identifier: Apache-2.0
//! The turns on Postgres written (§4.6, §10): each kept as a step or a pull gives it, in place of
//! the one before under its key, with each task it fetched. A turn is no fact: the store keeps its
//! bytes, whether it is open as written, and each task it fetched with the revision its pull saw,
//! in the order given, and decides nothing of it.
//!
//! A step writes its turns in its second flight (`commit`), once its first found each the turn it
//! was read over. A pull is one transaction of two flights of its own: the first keeps the turn
//! only where the one under its key is still the one read, by its bytes, in one statement that
//! waits on any writer of that turn, or only where none stands, where none was read; the second
//! writes the tasks it fetched and commits, or, where the turn moved, it is rolled back with
//! nothing written. A turn named twice in what is written is kept at its last; a task a turn
//! fetched twice, at its first place. How they are read is `ledger::turns`'.

use std::collections::{BTreeMap, BTreeSet};

use kernel::shape::ledger::Space;
use store::kept::form;
use store::kept::keys::{self, number};
use store::{Error, Keep, Turn};
use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use super::{BEGIN, rolled_back};
use crate::Postgres;
use crate::fault::{column, fault};
use crate::flight::{Open, Parameters, all, fixed, typed};

/// Writes each turn in place of the one before under its key.
const WRITTEN: &str = "INSERT INTO {s}.turn (space, registration, incarnation, name, open, written)
    SELECT $1, * FROM unnest($2::bytea[], $3::bigint[], $4::bytea[], $5::boolean[], $6::bytea[])
    ON CONFLICT (space, registration, incarnation, name)
    DO UPDATE SET open = excluded.open, written = excluded.written";

/// Clears the tasks each turn fetched before.
const CLEARED: &str = "DELETE FROM {s}.turn_fetched WHERE space = $1
    AND (registration, incarnation, name)
        IN (SELECT * FROM unnest($2::bytea[], $3::bigint[], $4::bytea[]))";

/// Writes the tasks each turn fetched, each at its place in the turn's list.
const FETCHED: &str =
    "INSERT INTO {s}.turn_fetched (space, registration, incarnation, name, task, revision, place)
    SELECT $1, * FROM unnest($2::bytea[], $3::bigint[], $4::bytea[], $5::bytea[], $6::bigint[],
        $7::bigint[])";

/// Keeps a pull's turn over the one read, by its bytes, and answers a row where it kept it.
const OVER: &str = "UPDATE {s}.turn SET open = $5, written = $6
    WHERE space = $1 AND registration = $2 AND incarnation = $3 AND name = $4 AND written = $7
    RETURNING 1";

/// Keeps a pull's turn where none stands, and answers a row where it kept it.
const OPENING: &str = "INSERT INTO {s}.turn (space, registration, incarnation, name, open, written)
    VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING RETURNING 1";

/// Names a turn by its key as the statements take it: its registration, that registration's
/// incarnation, and its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    /// The registration that pulled it.
    registration: Vec<u8>,
    /// That registration's incarnation.
    incarnation: i64,
    /// Its name.
    name: Vec<u8>,
}

impl Key {
    /// Returns a turn's key.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when its incarnation is not below 2^63.
    pub(crate) fn from(turn: &Turn) -> Result<Self, Error> {
        Ok(Self {
            registration: turn.registration.0.as_bytes().to_vec(),
            incarnation: number(turn.incarnation.0)?,
            name: turn.name.0.as_bytes().to_vec(),
        })
    }

    /// Returns the key a row's first three columns hold.
    ///
    /// # Errors
    ///
    /// [`Error::Unreadable`] when a column is missing or of another type.
    pub(crate) fn of(row: &Row) -> Result<Self, Error> {
        Ok(Self {
            registration: column(row, 0)?,
            incarnation: column(row, 1)?,
            name: column(row, 2)?,
        })
    }
}

/// Holds turns as the statements take them, a column a list.
#[derive(Default)]
pub(crate) struct Keys {
    /// Each turn's registration.
    registration: Vec<Vec<u8>>,
    /// Each turn's incarnation.
    incarnation: Vec<i64>,
    /// Each turn's name.
    name: Vec<Vec<u8>>,
    /// Whether each turn is open as written.
    open: Vec<bool>,
    /// The bytes of each turn.
    written: Vec<Vec<u8>>,
}

impl Keys {
    /// Adds a turn.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when its incarnation is not below 2^63.
    pub(crate) fn add(&mut self, turn: &Turn) -> Result<(), Error> {
        let key = Key::from(turn)?;
        self.registration.push(key.registration);
        self.incarnation.push(key.incarnation);
        self.name.push(key.name);
        self.open.push(turn.open);
        self.written.push(turn.written.clone());
        Ok(())
    }

    /// Returns the parameters that find the turns by their keys, in the space given.
    pub(crate) fn keyed<'a>(&'a self, space: &'a (dyn ToSql + Sync)) -> Parameters<'a> {
        vec![
            (space, Type::BYTEA),
            (&self.registration, Type::BYTEA_ARRAY),
            (&self.incarnation, Type::INT8_ARRAY),
            (&self.name, Type::BYTEA_ARRAY),
        ]
    }

    /// Returns the parameters that write the turns, in the space given.
    pub(crate) fn valued<'a>(&'a self, space: &'a (dyn ToSql + Sync)) -> Parameters<'a> {
        let mut parameters = self.keyed(space);
        parameters.push((&self.open, Type::BOOL_ARRAY));
        parameters.push((&self.written, Type::BYTEA_ARRAY));
        parameters
    }
}

/// Holds what turns write: each turn at its last in the order given, and the tasks it fetched.
#[derive(Default)]
pub(crate) struct Written {
    /// The turns.
    turns: Keys,
    /// The turn each task was fetched by.
    by: Keys,
    /// Each task fetched.
    task: Vec<Vec<u8>>,
    /// The revision its pull saw.
    revision: Vec<i64>,
    /// Its place in its turn's list.
    place: Vec<i64>,
}

impl Written {
    /// Returns what the turns given write: each turn at its last under its key, and each task it
    /// fetched at its first place in its list.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when an incarnation, a revision or a place is not below 2^63.
    pub(crate) fn of<'t>(turns: impl IntoIterator<Item = &'t Turn>) -> Result<Self, Error> {
        let mut last = BTreeMap::new();
        for turn in turns {
            last.insert(Key::from(turn)?, turn);
        }
        let mut written = Self::default();
        for turn in last.into_values() {
            written.turns.add(turn)?;
            let mut seen = BTreeSet::new();
            for (place, fetched) in turn.fetched.iter().enumerate() {
                if !seen.insert(fetched.task.0.as_str()) {
                    continue;
                }
                written.by.add(turn)?;
                written.task.push(fetched.task.0.as_bytes().to_vec());
                written.revision.push(number(fetched.revision.0)?);
                written
                    .place
                    .push(i64::try_from(place).map_err(|_| Error::TooLarge)?);
            }
        }
        Ok(written)
    }

    /// Returns the statements that write the turns in the space given, each its text and its
    /// parameters, the turns themselves and then the tasks each fetched: none where there is no
    /// turn.
    pub(crate) fn statements<'a>(
        &'a self,
        store: &Postgres,
        space: &'a (dyn ToSql + Sync),
    ) -> Vec<(String, Parameters<'a>)> {
        let mut statements = self.fetched(store, space);
        if !statements.is_empty() {
            statements.insert(0, (store.sql(WRITTEN), self.turns.valued(space)));
        }
        statements
    }

    /// Returns the statements that write the tasks each turn fetched in the space given, in place
    /// of those it fetched before, each its text and its parameters: none where there is no turn.
    pub(crate) fn fetched<'a>(
        &'a self,
        store: &Postgres,
        space: &'a (dyn ToSql + Sync),
    ) -> Vec<(String, Parameters<'a>)> {
        if self.turns.registration.is_empty() {
            return Vec::new();
        }
        let mut statements = vec![(store.sql(CLEARED), self.turns.keyed(space))];
        if !self.task.is_empty() {
            let mut fetched = self.by.keyed(space);
            fetched.push((&self.task, Type::BYTEA_ARRAY));
            fetched.push((&self.revision, Type::INT8_ARRAY));
            fetched.push((&self.place, Type::INT8_ARRAY));
            statements.push((store.sql(FETCHED), fetched));
        }
        statements
    }
}

impl Postgres {
    /// Keeps a pull's turn, in one transaction of its own, only where the turn under its key is
    /// still the one whose bytes `read` holds, or none stands where `read` is none.
    pub(crate) async fn pulled(
        &self,
        space: &Space,
        turn: &Turn,
        read: Option<&[u8]>,
    ) -> Result<Keep, Error> {
        form::turn(turn)?;
        let written = Written::of([turn])?;
        let kept = keys::space(space).as_bytes().to_vec();
        let key = Key::from(turn)?;
        let mut named: Parameters<'_> = vec![
            (&kept, Type::BYTEA),
            (&key.registration, Type::BYTEA),
            (&key.incarnation, Type::INT8),
            (&key.name, Type::BYTEA),
            (&turn.open, Type::BOOL),
            (&turn.written, Type::BYTEA),
        ];
        let template = match &read {
            Some(bytes) => {
                named.push((bytes, Type::BYTEA));
                OVER
            }
            None => OPENING,
        };
        let text = self.sql(template);
        let client = self.client().await?;
        let mut open = Open::on(&client);
        let answers = all(vec![fixed(&client, BEGIN), typed(&client, &text, &named)]).await;
        let kept_it = match answers.into_iter().collect::<Result<Vec<_>, _>>() {
            Ok(answers) => answers.last().is_some_and(|rows| !rows.is_empty()),
            Err(failure) => {
                rolled_back(&client, &mut open).await?;
                return Err(fault(failure));
            }
        };
        if !kept_it {
            rolled_back(&client, &mut open).await?;
            return Ok(Keep::Moved);
        }
        let statements = written.fetched(self, &kept);
        let mut flight: Vec<_> = statements
            .iter()
            .map(|(text, parameters)| typed(&client, text, parameters))
            .collect();
        flight.push(fixed(&client, "COMMIT"));
        let answered = all(flight).await;
        open.ended();
        answered
            .into_iter()
            .find_map(Result::err)
            .map_or(Ok(Keep::Kept), |failure| Err(fault(failure)))
    }
}
