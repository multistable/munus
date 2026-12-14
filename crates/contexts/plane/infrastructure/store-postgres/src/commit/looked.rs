// SPDX-License-Identifier: Apache-2.0
//! The first flight of a commit: the head moved, then what the checks read, each statement after
//! the move and so after any wait on it.
//!
//! Before it reads the signals it rests on, a step takes the lock keyed by each fact they name
//! (`beside::LOCKED`), which a keep over a value of one of them takes too, and holds it until it
//! commits: the keep then reads the fact as the step left it, and the step reads the value as the
//! keep left it, whichever came first, where a value read as none holds no row to wait on.
//!
//! A turn read as standing is taken `FOR UPDATE`, so that no pull moves it before the commit ends;
//! one read as none is written at its new value where none stands, so that a pull that would open
//! it waits on the commit, and finds it once the commit lands, or none where it is rolled back. A
//! turn one stands under, which the statement leaves as it is, is one that moved.

use std::collections::{BTreeMap, BTreeSet};

use kernel::shape::ledger::{Bookmark, Generation, Revision, Time};
use store::kept::form::{Head, places, standing};
use store::kept::keys::{self, natural, number};
use store::{Era, Error, Step};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

use super::turned::{Key, Keys};
use crate::Postgres;
use crate::beside::LOCKED;
use crate::fault::{column, fault};
use crate::flight::{all, fixed, typed};

/// The head of a space with no entry, from which a step moves the head by an insert.
const EMPTY: Bookmark = Bookmark {
    generation: Generation(0),
    revision: Revision(0),
};

/// Moves a space's head from the empty head: nothing where a head stands.
const FIRST: &str =
    "INSERT INTO {s}.head (space, generation, revision, time) VALUES ($1, $2, $3, $4)
    ON CONFLICT (space) DO NOTHING RETURNING 1";

/// Moves a space's head from the one a step expects, its generation and revision both.
const MOVE: &str = "UPDATE {s}.head SET generation = $2, revision = $3, time = $4
    WHERE space = $1 AND generation = $5 AND revision = $6 RETURNING 1";

/// The era, the space's head as it stands, and the time of the entry at the revision the step
/// follows.
const LOOK: &str = "SELECT era.era, head.generation, head.revision, head.time,
        (SELECT time FROM {s}.entry WHERE space = $1 AND revision = $2)
    FROM {s}.era LEFT JOIN {s}.head ON head.space = $1";

/// The last value of each signal a step rests on that has one, its time and its bytes, held until
/// the commit ends.
const SIGNALS: &str = "SELECT signal, about, at, value FROM {s}.signal
    WHERE space = $1 AND (signal, about) IN (SELECT * FROM unnest($2::bytea[], $3::bytea[]))
    FOR SHARE";

/// The bytes of each turn a step writes that stands, held until the commit ends.
const TURNS: &str = "SELECT registration, incarnation, name, written FROM {s}.turn
    WHERE space = $1 AND (registration, incarnation, name)
        IN (SELECT * FROM unnest($2::bytea[], $3::bigint[], $4::bytea[]))
    FOR UPDATE";

/// Writes each turn a step read as none at its new value, where none stands, and answers the key
/// of each it wrote.
const OPENED: &str = "INSERT INTO {s}.turn (space, registration, incarnation, name, open, written)
    SELECT $1, * FROM unnest($2::bytea[], $3::bigint[], $4::bytea[], $5::boolean[], $6::bytea[])
    ON CONFLICT DO NOTHING RETURNING registration, incarnation, name";

/// Whether an author already holds the id of an act a step opens.
const IDS: &str = "SELECT EXISTS (SELECT 1 FROM {s}.entry
    WHERE space = $1 AND (id, author) IN (SELECT * FROM unnest($2::bytea[], $3::bytea[])))";

/// Whether a fact a step makes is under an id that already names a fact of the space.
const MADE: &str =
    "SELECT EXISTS (SELECT 1 FROM {s}.fact WHERE space = $1 AND id = ANY($2::bytea[]))";

/// The time and the bytes of each signal's last value, by its kept signal and what it names.
type Values = BTreeMap<(Vec<u8>, Vec<u8>), (i64, Vec<u8>)>;

/// Holds what the first flight read: the era, the head as it stands, whether the head moved from
/// the one the step expects, the time of the entry the step follows, each signal's last value,
/// each turn that stands and each written where none stood, whether an id is recorded, and whether
/// a fact the step makes is held already.
pub(super) struct Looked {
    /// The store's era, read after the head's move.
    pub(super) era: Era,
    /// The space's head as it stands after the move.
    pub(super) now: Head,
    /// Whether the head was moved from the one the step expects; none for a step of no entry,
    /// which moves nothing.
    pub(super) moved_from: Option<bool>,
    /// The time of the entry at the expected revision, none for the empty head.
    pub(super) followed: Option<Time>,
    /// The time and the bytes of each signal's last value, by its kept signal and what it names.
    pub(super) signals: Values,
    /// The bytes of each turn that stands, by its key.
    pub(super) turns: BTreeMap<Key, Vec<u8>>,
    /// The key of each turn written where none stood.
    pub(super) opened: BTreeSet<Key>,
    /// Whether an author already holds the id of an act the step opens.
    pub(super) recorded: bool,
    /// Whether a fact the step makes is under an id that already names a fact of the space.
    pub(super) made_twice: bool,
}

/// Holds the keys of a step's first flight as the statements take them.
struct Named {
    /// The space.
    space: Vec<u8>,
    /// The head the step lands at: its last entry's generation, revision and time.
    landing: Option<(i64, i64, i64)>,
    /// The head it expects: its generation and revision.
    expected: (i64, i64),
    /// The signal of each guard and then of each value the step rests on, in its kept form.
    signals: Vec<Vec<u8>>,
    /// What each of those signals names.
    abouts: Vec<Vec<u8>>,
    /// The key of each turn the step writes.
    turns: Keys,
    /// Each turn the step read as none, at its new value.
    fresh: Keys,
    /// The id of each act the step opens: its first entry under its author and id.
    ids: Vec<Vec<u8>>,
    /// The author of each of those acts, in its kept form.
    authors: Vec<Vec<u8>>,
    /// The id of each fact the step makes.
    made: Vec<Vec<u8>>,
}

impl Named {
    /// Returns the keys of a step.
    fn of(step: &Step) -> Result<Self, Error> {
        let landing = step
            .entries
            .last()
            .map(|last| {
                Ok::<_, Error>((
                    number(last.at.generation.0)?,
                    number(last.at.revision.0)?,
                    number(last.time.0)?,
                ))
            })
            .transpose()?;
        let guards = step
            .signals
            .iter()
            .map(|guard| (guard.signal, &guard.about));
        let values = step.values.iter().map(|over| (over.signal, &over.about));
        let (signals, abouts) = guards
            .chain(values)
            .map(|(signal, about)| {
                (
                    keys::signal(signal).as_bytes().to_vec(),
                    about.0.as_bytes().to_vec(),
                )
            })
            .unzip();
        let opening: Vec<_> = (step.entries.iter().zip(places(&step.entries)))
            .filter(|(_, place)| *place == 0)
            .map(|(entry, _)| entry)
            .collect();
        let mut turns = Keys::default();
        let mut fresh = Keys::default();
        for over in &step.turns {
            turns.add(&over.turn)?;
            if over.read.is_none() {
                fresh.add(&over.turn)?;
            }
        }
        Ok(Self {
            space: keys::space(&step.space).as_bytes().to_vec(),
            landing,
            expected: (
                number(step.expected.generation.0)?,
                number(step.expected.revision.0)?,
            ),
            signals,
            abouts,
            turns,
            fresh,
            ids: (opening.iter())
                .map(|entry| entry.id.0.as_bytes().to_vec())
                .collect(),
            authors: (opening.iter())
                .map(|entry| keys::author(&entry.author).into_bytes())
                .collect(),
            made: (step.facts.iter())
                .filter(|fact| fact.made)
                .map(|fact| fact.id.0.as_bytes().to_vec())
                .collect(),
        })
    }
}

/// Opens the transaction by `opening` and reads, in one flight: the head moved where the step has
/// an entry, then the era and the head, the lock of each fact whose signal the step rests on, the
/// step's signals, its turns, whether the acts it opens are recorded and whether a fact it makes is
/// held already.
pub(super) async fn looked(
    store: &Postgres,
    client: &Client,
    step: &Step,
    opening: &'static str,
) -> Result<Looked, Error> {
    let named = Named::of(step)?;
    let (first, moving, look) = (store.sql(FIRST), store.sql(MOVE), store.sql(LOOK));
    let (signals, ids, made) = (store.sql(SIGNALS), store.sql(IDS), store.sql(MADE));
    let (turns, opened) = (store.sql(TURNS), store.sql(OPENED));
    let (generation, revision, time) = named.landing.unwrap_or_default();
    let (expected_generation, expected_revision) = named.expected;
    let space: &(dyn ToSql + Sync) = &named.space;
    let from_empty: [(&(dyn ToSql + Sync), Type); 4] = [
        (space, Type::BYTEA),
        (&generation, Type::INT8),
        (&revision, Type::INT8),
        (&time, Type::INT8),
    ];
    let from_expected: [(&(dyn ToSql + Sync), Type); 6] = [
        (space, Type::BYTEA),
        (&generation, Type::INT8),
        (&revision, Type::INT8),
        (&time, Type::INT8),
        (&expected_generation, Type::INT8),
        (&expected_revision, Type::INT8),
    ];
    let at_expected = [(space, Type::BYTEA), (&expected_revision, Type::INT8)];
    let by_signals = [
        (space, Type::BYTEA),
        (&named.signals, Type::BYTEA_ARRAY),
        (&named.abouts, Type::BYTEA_ARRAY),
    ];
    let by_abouts = store.locking(space, &named.abouts);
    let by_turns = named.turns.keyed(space);
    let fresh = named.fresh.valued(space);
    let by_ids = [
        (space, Type::BYTEA),
        (&named.ids, Type::BYTEA_ARRAY),
        (&named.authors, Type::BYTEA_ARRAY),
    ];
    let by_made = [(space, Type::BYTEA), (&named.made, Type::BYTEA_ARRAY)];
    let (lands, turned) = (named.landing.is_some(), !step.turns.is_empty());
    let mut flight = vec![fixed(client, opening)];
    if lands {
        flight.push(if step.expected == EMPTY {
            typed(client, &first, &from_empty)
        } else {
            typed(client, &moving, &from_expected)
        });
    }
    flight.push(typed(client, &look, &at_expected));
    flight.push(typed(client, LOCKED, &by_abouts));
    flight.push(typed(client, &signals, &by_signals));
    // A step that writes no turn reads nothing of the table of turns.
    if turned {
        flight.push(typed(client, &turns, &by_turns));
        flight.push(typed(client, &opened, &fresh));
    }
    if lands {
        flight.push(typed(client, &ids, &by_ids));
    }
    // A step that makes no fact reads nothing of the table of facts, as one that moves none writes
    // nothing to it.
    if lands && !named.made.is_empty() {
        flight.push(typed(client, &made, &by_made));
    }
    let answers = all(flight)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(fault)?;
    taken(answers, step)
}

/// Returns what the first flight's answers for `step` say, the opening's first: the head's move
/// where the step has an entry, the era and the head, the locks, which say nothing, the signals,
/// the turns where it writes one, the acts' ids where it has an entry and the facts made where it
/// makes one.
fn taken(answers: Vec<Vec<Row>>, step: &Step) -> Result<Looked, Error> {
    let (lands, turned) = (!step.entries.is_empty(), !step.turns.is_empty());
    let mut answers = answers.into_iter().skip(1);
    let moved_from = if lands {
        Some(!answers.next().unwrap_or_default().is_empty())
    } else {
        None
    };
    let look = answers.next().unwrap_or_default();
    let _locked = answers.next();
    let signals = answers.next().unwrap_or_default();
    let (turns, opened) = if turned {
        let turns = answers.next().unwrap_or_default();
        (turns, answers.next().unwrap_or_default())
    } else {
        (Vec::new(), Vec::new())
    };
    let recorded = answers.next().unwrap_or_default();
    let twice = answers.next().unwrap_or_default();
    let mut looked = read(&look, &signals, (&recorded, &twice), moved_from)?;
    for row in &turns {
        looked.turns.insert(Key::of(row)?, column(row, 3)?);
    }
    for row in &opened {
        looked.opened.insert(Key::of(row)?);
    }
    Ok(looked)
}

/// Returns what the first flight's answers say: the era, the head and the time it follows, each
/// signal's last value, whether an id is recorded, and whether a fact made is held already; and
/// no turn yet.
fn read(
    look: &[Row],
    signals: &[Row],
    (recorded, twice): (&[Row], &[Row]),
    moved_from: Option<bool>,
) -> Result<Looked, Error> {
    let Some(look) = look.first() else {
        return Err(Error::Unreadable);
    };
    let era = Era(natural(column(look, 0)?)?);
    let generation: Option<i64> = column(look, 1)?;
    let revision: Option<i64> = column(look, 2)?;
    let time: Option<i64> = column(look, 3)?;
    let kept = generation
        .zip(revision)
        .zip(time)
        .map(|((generation, revision), time)| (generation, revision, time));
    let followed: Option<i64> = column(look, 4)?;
    let mut last = BTreeMap::new();
    for row in signals {
        let key = (column(row, 0)?, column(row, 1)?);
        last.insert(key, (column(row, 2)?, column(row, 3)?));
    }
    let recorded = match recorded.first() {
        Some(row) => column(row, 0)?,
        None => false,
    };
    let made_twice = match twice.first() {
        Some(row) => column(row, 0)?,
        None => false,
    };
    Ok(Looked {
        era,
        now: standing(kept)?,
        moved_from,
        followed: followed.map(natural).transpose()?.map(Time),
        signals: last,
        turns: BTreeMap::new(),
        opened: BTreeSet::new(),
        recorded,
        made_twice,
    })
}
