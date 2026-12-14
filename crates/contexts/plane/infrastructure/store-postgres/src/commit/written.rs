// SPDX-License-Identifier: Apache-2.0
//! The second flight of a commit: what a landing step writes, a statement a table over arrays,
//! and `COMMIT` after them: its entries and their content, each under its author with its place
//! among the entries of its act (`keys::entry_author`), the facts with their due times, their rows
//! by party and what each covers, what the step adds to each measure, and what it carries
//! (`carried`).
//!
//! A fact the step names twice is written once, at its last state in the step, with the rows by
//! party and by region of that state alone, as a store that writes each in turn leaves it. A
//! statement whose arrays are empty is not sent.

use std::collections::BTreeMap;

use store::kept::cover::Cover;
use store::kept::form::places;
use store::kept::keys::{self, number};
use store::{Error, Recorded, Step};
use tokio_postgres::Client;
use tokio_postgres::types::{ToSql, Type};

use super::carried::Carried;
use crate::Postgres;
use crate::cover::{self, Columns};
use crate::fault::fault;
use crate::flight::{Parameters, all, fixed, typed};

/// Writes a step's entries.
const ENTRIES: &str =
    "INSERT INTO {s}.entry (space, revision, generation, time, author, id, written)
    SELECT $1, * FROM unnest($2::bigint[], $3::bigint[], $4::bigint[], $5::bytea[], $6::bytea[],
        $7::bytea[])";

/// Writes each entry's content, apart.
const CONTENT: &str = "INSERT INTO {s}.content (space, revision, content)
    SELECT $1, * FROM unnest($2::bigint[], $3::bytea[])";

/// Writes each fact a step moved at its new state, its last step and its due time.
const FACTS: &str = "INSERT INTO {s}.fact (space, id, written, revision, due)
    SELECT $1, moved.id, moved.written, $2, moved.due
        FROM unnest($3::bytea[], $4::bytea[], $5::bigint[]) AS moved (id, written, due)
    ON CONFLICT (space, id) DO UPDATE SET written = excluded.written,
        revision = excluded.revision, due = excluded.due";

/// Clears the rows by party of the facts a step moved.
const CLEAR_PARTIES: &str = "DELETE FROM {s}.fact_party WHERE space = $1 AND fact = ANY($2)";

/// Writes the rows by party of the facts a step moved.
const PARTIES: &str = "INSERT INTO {s}.fact_party (space, party, fact)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[]) ON CONFLICT DO NOTHING";

/// Writes what a step adds to each group of a measure, under the revision and at the time of its
/// last entry, in the order the step names them.
const APPENDED: &str =
    "INSERT INTO {s}.appended (space, revision, place, measure, grouped, time, amount)
    SELECT $1, $2, added.place, added.measure, added.grouped, $3, added.amount
        FROM unnest($4::bigint[], $5::bytea[], $6::bytea[], $7::bigint[])
            AS added (place, measure, grouped, amount)";

/// Holds a step's entries as the statements take them, a column a list.
#[derive(Default)]
struct Entries {
    /// Each entry's revision.
    revision: Vec<i64>,
    /// Each entry's generation.
    generation: Vec<i64>,
    /// Each entry's time.
    time: Vec<i64>,
    /// Each entry's author, in its kept form, with its place among the entries of its act.
    author: Vec<Vec<u8>>,
    /// Each entry's id.
    id: Vec<Vec<u8>>,
    /// What was written of each entry.
    written: Vec<Vec<u8>>,
    /// Each entry's content.
    content: Vec<Vec<u8>>,
}

/// Holds the facts a step moved as the statements take them, a column a list.
#[derive(Default)]
struct Facts {
    /// Each fact's id.
    id: Vec<Vec<u8>>,
    /// What was written of its state.
    written: Vec<Vec<u8>>,
    /// Its due time, or none.
    due: Vec<Option<i64>>,
    /// Each party a fact's envelope names.
    party: Vec<Vec<u8>>,
    /// The fact each party is of.
    named: Vec<Vec<u8>>,
    /// What each fact covers.
    covers: Columns,
}

/// Holds what a step adds to measures, a column a list.
#[derive(Default)]
struct Rest {
    /// Each amount's place in the step.
    place: Vec<i64>,
    /// Each amount's measure.
    measure: Vec<Vec<u8>>,
    /// Each amount's group, in its kept form.
    group: Vec<Vec<u8>>,
    /// Each amount.
    amount: Vec<i64>,
}

/// Holds everything a landing step writes, and the keys every statement shares.
struct Writes {
    /// The space.
    space: Vec<u8>,
    /// The revision of the step's last entry: each fact's last step.
    revision: i64,
    /// The time of the step's last entry: each amount's time.
    time: i64,
    /// The entries.
    entries: Entries,
    /// The facts, each named twice at its last state in the step.
    facts: Facts,
    /// The measures.
    rest: Rest,
    /// What the step carries.
    carried: Carried,
}

impl Writes {
    /// Returns what a step writes.
    fn of(step: &Step, last: &Recorded, regions: &[Vec<Cover>]) -> Result<Self, Error> {
        let mut entries = Entries::default();
        for (made, place) in step.entries.iter().zip(places(&step.entries)) {
            entries.revision.push(number(made.at.revision.0)?);
            entries.generation.push(number(made.at.generation.0)?);
            entries.time.push(number(made.time.0)?);
            let author = keys::entry_author(&made.author, place);
            entries.author.push(author.into_bytes());
            entries.id.push(made.id.0.as_bytes().to_vec());
            entries.written.push(made.written.clone());
            entries.content.push(made.content.clone());
        }
        let mut facts = Facts::default();
        let mut at_last = BTreeMap::new();
        for (place, moved) in step.facts.iter().enumerate() {
            at_last.insert(moved.id.0.as_str(), place);
        }
        for place in at_last.into_values() {
            let (Some(moved), Some(covers)) = (step.facts.get(place), regions.get(place)) else {
                continue;
            };
            let id = moved.id.0.as_bytes();
            facts.id.push(id.to_vec());
            facts.written.push(moved.written.clone());
            facts
                .due
                .push(moved.keys.due.map(|due| number(due.0)).transpose()?);
            for party in &moved.keys.parties {
                facts.party.push(keys::party(party).into_bytes());
                facts.named.push(id.to_vec());
            }
            facts.covers.add(id, covers);
        }
        let mut rest = Rest::default();
        for (place, added) in step.measures.iter().enumerate() {
            rest.place
                .push(i64::try_from(place).map_err(|_| Error::TooLarge)?);
            rest.measure.push(added.measure.name.0.as_bytes().to_vec());
            rest.group.push(keys::group(&added.group).into_bytes());
            rest.amount.push(added.amount);
        }
        Ok(Self {
            space: keys::space(&step.space).as_bytes().to_vec(),
            revision: number(last.at.revision.0)?,
            time: number(last.time.0)?,
            entries,
            facts,
            rest,
            carried: Carried::of(step)?,
        })
    }

    /// Returns the statements of the entries, each its text and its parameters.
    fn entries(&self, store: &Postgres) -> Vec<(String, Parameters<'_>)> {
        let (space, entries) = (&self.space, &self.entries);
        vec![
            (
                store.sql(ENTRIES),
                vec![
                    (space, Type::BYTEA),
                    (&entries.revision, Type::INT8_ARRAY),
                    (&entries.generation, Type::INT8_ARRAY),
                    (&entries.time, Type::INT8_ARRAY),
                    (&entries.author, Type::BYTEA_ARRAY),
                    (&entries.id, Type::BYTEA_ARRAY),
                    (&entries.written, Type::BYTEA_ARRAY),
                ],
            ),
            (
                store.sql(CONTENT),
                vec![
                    (space, Type::BYTEA),
                    (&entries.revision, Type::INT8_ARRAY),
                    (&entries.content, Type::BYTEA_ARRAY),
                ],
            ),
        ]
    }

    /// Returns the statements of the facts, each its text and its parameters: none for a step
    /// that moves no fact.
    fn facts(&self, store: &Postgres) -> Vec<(String, Parameters<'_>)> {
        let (space, facts) = (&self.space, &self.facts);
        if facts.id.is_empty() {
            return Vec::new();
        }
        let cleared =
            || -> Parameters<'_> { vec![(space, Type::BYTEA), (&facts.id, Type::BYTEA_ARRAY)] };
        let mut statements = vec![(
            store.sql(FACTS),
            vec![
                (space as &(dyn ToSql + Sync), Type::BYTEA),
                (&self.revision, Type::INT8),
                (&facts.id, Type::BYTEA_ARRAY),
                (&facts.written, Type::BYTEA_ARRAY),
                (&facts.due, Type::INT8_ARRAY),
            ],
        )];
        statements.push((store.sql(CLEAR_PARTIES), cleared()));
        statements.extend(cover::CLEARED.map(|text| (store.sql(text), cleared())));
        if !facts.party.is_empty() {
            statements.push((
                store.sql(PARTIES),
                vec![
                    (space, Type::BYTEA),
                    (&facts.party, Type::BYTEA_ARRAY),
                    (&facts.named, Type::BYTEA_ARRAY),
                ],
            ));
        }
        statements.extend(cover::written(|text| store.sql(text), space, &facts.covers));
        statements
    }

    /// Returns the statements of the measures, each its text and its
    /// parameters: none for what the step does not name.
    fn rest(&self, store: &Postgres) -> Vec<(String, Parameters<'_>)> {
        let (space, rest) = (&self.space, &self.rest);
        let mut statements = Vec::new();
        if !rest.place.is_empty() {
            statements.push((
                store.sql(APPENDED),
                vec![
                    (space as &(dyn ToSql + Sync), Type::BYTEA),
                    (&self.revision, Type::INT8),
                    (&self.time, Type::INT8),
                    (&rest.place, Type::INT8_ARRAY),
                    (&rest.measure, Type::BYTEA_ARRAY),
                    (&rest.group, Type::BYTEA_ARRAY),
                    (&rest.amount, Type::INT8_ARRAY),
                ],
            ));
        }
        statements
    }
}

/// Writes a landing step in the second flight, and commits it.
///
/// # Errors
///
/// [`Error::TooLarge`] when the step names more measures, or a turn more tasks, than a store's
/// integer counts;
/// [`Error::Unavailable`] when a statement fails, which rolls the step back, or when `COMMIT`
/// does not answer, in which case the step may or may not have landed.
pub(crate) async fn written(
    store: &Postgres,
    client: &Client,
    step: &Step,
    last: &Recorded,
    regions: &[Vec<Cover>],
) -> Result<(), Error> {
    let writes = Writes::of(step, last, regions)?;
    let mut statements = writes.entries(store);
    statements.extend(writes.facts(store));
    statements.extend(writes.rest(store));
    let carried = writes
        .carried
        .statements(store, &writes.space, &writes.revision);
    statements.extend(carried);
    let mut flight: Vec<_> = statements
        .iter()
        .map(|(text, parameters)| typed(client, text, parameters))
        .collect();
    flight.push(fixed(client, "COMMIT"));
    all(flight)
        .await
        .into_iter()
        .find_map(Result::err)
        .map_or(Ok(()), |failure| Err(fault(failure)))
}
