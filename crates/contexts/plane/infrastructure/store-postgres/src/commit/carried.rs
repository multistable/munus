// SPDX-License-Identifier: Apache-2.0
//! What a landing step carries beside its entries and facts, written in its second flight after
//! them, a statement a table over arrays: what each fact counts in, in place of what it counted in
//! before; what the step serves to each seat's head; the work under a hold it is, which moves the
//! hold's due time and makes the step its last move; the regions its facts are first keyed at; and
//! its turns (`turned`). A statement whose arrays are empty is not sent.
//!
//! A fact the step names twice counts in what its last state counts in, as a store that writes
//! each in turn leaves it, an id it counts in twice in one group from the later time it began to;
//! each region any state of it is keyed at begins once. Each item a step serves takes the next
//! place of its seat's head, from 1, in the order served.

use std::collections::BTreeMap;

use store::kept::keys::{self, number};
use store::{Error, Step};
use tokio_postgres::types::{ToSql, Type};

use super::turned::Written;
use crate::Postgres;
use crate::flight::Parameters;

/// Clears what the facts a step moved counted in.
const UNCOUNTED: &str = "DELETE FROM {s}.counted WHERE space = $1 AND fact = ANY($2)";

/// Writes what the facts a step moved count in.
const COUNTED: &str = "INSERT INTO {s}.counted (space, fact, measure, grouped, once, since)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[], $4::bytea[], $5::bytea[], $6::bigint[])";

/// Writes what a step serves, each item at the next place of its seat's head, which the head's
/// count gives as the step advances it, in the order served.
const SERVED: &str = "WITH given AS (
        SELECT * FROM unnest($2::bytea[], $3::bytea[], $4::bytea[]) WITH ORDINALITY
            AS given (seat, word, fact, at)
    ), many AS (
        SELECT seat, count(*) AS many FROM given GROUP BY seat
    ), advanced AS (
        INSERT INTO {s}.seat_head (space, seat, advanced) SELECT $1, seat, many FROM many
        ON CONFLICT (space, seat) DO UPDATE SET advanced = seat_head.advanced + excluded.advanced
        RETURNING seat, advanced
    )
    INSERT INTO {s}.served (space, seat, place, word, fact)
    SELECT $1, given.seat,
        advanced.advanced - many.many + row_number() OVER (PARTITION BY given.seat ORDER BY given.at),
        given.word, given.fact
    FROM given JOIN many ON many.seat = given.seat JOIN advanced ON advanced.seat = given.seat";

/// Writes the work a step is, in place of the last under its hold.
const WORKED: &str = "INSERT INTO {s}.worked (space, hold, at) VALUES ($1, $2, $3)
    ON CONFLICT (space, hold) DO UPDATE SET at = excluded.at";

/// Moves the due time of the hold a step works under to the work's, and makes the step its last
/// move, where the space holds it.
const MOVED: &str = "UPDATE {s}.fact SET due = $3, revision = $4 WHERE space = $1 AND id = $2";

/// Writes each region a fact of a step is keyed at, for that fact, once.
const BEGUN: &str = "INSERT INTO {s}.begun (space, region, fact)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[]) ON CONFLICT DO NOTHING";

/// Holds what a step carries as the statements take it, a column a list.
#[derive(Default)]
pub(super) struct Carried {
    /// The id of each fact the step moves, once.
    moved: Vec<Vec<u8>>,
    /// The fact of each id counted.
    fact: Vec<Vec<u8>>,
    /// The measure it counts in.
    measure: Vec<Vec<u8>>,
    /// Its group, in its kept form.
    group: Vec<Vec<u8>>,
    /// The id counted.
    once: Vec<Vec<u8>>,
    /// When it began to count.
    since: Vec<i64>,
    /// The seat of each item served, in its kept form.
    seat: Vec<Vec<u8>>,
    /// The word of each item served.
    word: Vec<Vec<u8>>,
    /// The fact each item served is of.
    served: Vec<Vec<u8>>,
    /// The hold the step works under, when its work came, and its due time.
    worked: Option<(Vec<u8>, i64, Option<i64>)>,
    /// Each region a fact is keyed at, in its kept form.
    region: Vec<Vec<u8>>,
    /// The fact keyed at each.
    keyed: Vec<Vec<u8>>,
    /// The turns.
    turns: Written,
}

impl Carried {
    /// Returns what a step carries.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when a time, an incarnation, a revision or a place is not below 2^63.
    pub(super) fn of(step: &Step) -> Result<Self, Error> {
        let mut carried = Self::default();
        let mut last = BTreeMap::new();
        for fact in &step.facts {
            last.insert(fact.id.0.as_str(), fact);
            for region in &fact.keys.regions {
                carried.region.push(keys::region(region).into_bytes());
                carried.keyed.push(fact.id.0.as_bytes().to_vec());
            }
        }
        for (id, fact) in last {
            carried.moved.push(id.as_bytes().to_vec());
            let mut counts = BTreeMap::new();
            for each in &fact.keys.counts {
                let key = (
                    each.measure.name.0.as_bytes().to_vec(),
                    keys::group(&each.group).into_bytes(),
                    each.once.0.as_bytes().to_vec(),
                );
                let since = number(each.since.0)?;
                let kept = counts.entry(key).or_insert(since);
                *kept = since.max(*kept);
            }
            for ((measure, group, once), since) in counts {
                carried.fact.push(id.as_bytes().to_vec());
                carried.measure.push(measure);
                carried.group.push(group);
                carried.once.push(once);
                carried.since.push(since);
            }
        }
        for given in &step.heads {
            carried.seat.push(keys::seat(&given.seat).into_bytes());
            carried
                .word
                .push(keys::item(given.word).as_bytes().to_vec());
            carried.served.push(given.fact.0.as_bytes().to_vec());
        }
        carried.worked = step
            .worked
            .as_ref()
            .map(|work| {
                let due = work.due.map(|due| number(due.0)).transpose()?;
                Ok::<_, Error>((work.hold.0.as_bytes().to_vec(), number(work.at.0)?, due))
            })
            .transpose()?;
        carried.turns = Written::of(step.turns.iter().map(|over| &over.turn))?;
        Ok(carried)
    }

    /// Returns the statements of what the step carries, each its text and its parameters, in the
    /// space given, the step's last revision the hold's last move.
    pub(super) fn statements<'a>(
        &'a self,
        store: &Postgres,
        space: &'a (dyn ToSql + Sync),
        revision: &'a i64,
    ) -> Vec<(String, Parameters<'a>)> {
        let mut statements = Vec::new();
        if !self.moved.is_empty() {
            let cleared = vec![(space, Type::BYTEA), (&self.moved as _, Type::BYTEA_ARRAY)];
            statements.push((store.sql(UNCOUNTED), cleared));
        }
        if !self.once.is_empty() {
            let counts = vec![
                (space, Type::BYTEA),
                (&self.fact as &(dyn ToSql + Sync), Type::BYTEA_ARRAY),
                (&self.measure, Type::BYTEA_ARRAY),
                (&self.group, Type::BYTEA_ARRAY),
                (&self.once, Type::BYTEA_ARRAY),
                (&self.since, Type::INT8_ARRAY),
            ];
            statements.push((store.sql(COUNTED), counts));
        }
        if !self.seat.is_empty() {
            let served = vec![
                (space, Type::BYTEA),
                (&self.seat as &(dyn ToSql + Sync), Type::BYTEA_ARRAY),
                (&self.word, Type::BYTEA_ARRAY),
                (&self.served, Type::BYTEA_ARRAY),
            ];
            statements.push((store.sql(SERVED), served));
        }
        if let Some((hold, at, due)) = &self.worked {
            let worked = vec![
                (space, Type::BYTEA),
                (hold as &(dyn ToSql + Sync), Type::BYTEA),
                (at, Type::INT8),
            ];
            statements.push((store.sql(WORKED), worked));
            let moved = vec![
                (space, Type::BYTEA),
                (hold as &(dyn ToSql + Sync), Type::BYTEA),
                (due, Type::INT8),
                (revision, Type::INT8),
            ];
            statements.push((store.sql(MOVED), moved));
        }
        if !self.region.is_empty() {
            let begun = vec![
                (space, Type::BYTEA),
                (&self.region as &(dyn ToSql + Sync), Type::BYTEA_ARRAY),
                (&self.keyed, Type::BYTEA_ARRAY),
            ];
            statements.push((store.sql(BEGUN), begun));
        }
        statements.extend(self.turns.statements(store, space));
        statements
    }
}
