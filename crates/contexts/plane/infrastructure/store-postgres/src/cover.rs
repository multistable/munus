// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions on Postgres (§3.1; §3.3, rule 2): the statements that write
//! the row each region of a fact covers, and those that run the searches by which a read finds
//! each fact one of whose regions overlaps the region asked. The rows, the tree an interval is
//! kept in and the searches are the port's `kept::cover`, which every store shares.
//!
//! A read by overlap is one statement, which sees one snapshot: the era and the head, joined to
//! the facts every search finds, the searches joined by `UNION`, so that each fact comes once and
//! all is of one revision, and the server plans the read once. A read by overlap and the start
//! of an id (`begins`) makes the same searches, each held to the ids that begin so. A commit clears
//! each fact's rows in the four tables and writes them again, a statement a table for the whole
//! step.

use kernel::shape::seats::Region;
use store::Error;
use store::kept::cover::{Cover, Seek, seeks};
use tokio_postgres::types::{ToSql, Type};

use crate::flight::Parameters;

mod begins;

pub(crate) use begins::overlapping_begins;

/// The facts found by one search, each with what was written of it: the head of every search of a
/// read by overlap.
const FOUND: &str = "SELECT fact.id, fact.written FROM {s}.{table} AS covered
    JOIN {s}.fact ON fact.space = covered.space AND fact.id = covered.fact
    WHERE covered.space = $1 AND covered.role = $2";

/// Holds one search: the table it reads, its condition past the space and the role, and its values
/// after them.
struct Search {
    /// The table, by its name.
    table: &'static str,
    /// The condition past the space and the role, its values numbered from `$3`.
    more: &'static str,
    /// The role, in its kept form.
    role: Vec<u8>,
    /// The values after the space and the role, each with its type.
    values: Vec<Value>,
}

/// Holds a value of a search: a key, or a number.
pub(crate) enum Value {
    /// A key, kept as its bytes.
    Key(Vec<u8>),
    /// Keys, each kept as its bytes.
    Keys(Vec<Vec<u8>>),
    /// A number below 2^63.
    Number(i64),
}

impl Value {
    /// Returns the value as a statement's parameter, with its type.
    pub(crate) fn parameter(&self) -> (&(dyn ToSql + Sync), Type) {
        match self {
            Self::Key(key) => (key, Type::BYTEA),
            Self::Keys(keys) => (keys, Type::BYTEA_ARRAY),
            Self::Number(number) => (number, Type::INT8),
        }
    }
}

/// Returns the statement of each search a read by `region` makes, for the schema's placeholder,
/// each opening with `head`; and their values after the space, in order. None for an interval that
/// holds no seat.
fn searches(region: &Region, head: &str) -> Result<(Vec<String>, Vec<Value>), Error> {
    let mut texts = Vec::new();
    let mut values = Vec::new();
    for search in seeks(region)?.iter().flat_map(search) {
        let text = format!("{} {}", head.replace("{table}", search.table), search.more);
        // `$1` is the space; each search's role and values follow those before it.
        texts.push(renumbered(&text, values.len() + 2));
        values.push(Value::Key(search.role));
        values.extend(search.values);
    }
    Ok((texts, values))
}

/// Returns the body of the read by overlap of `region`, to follow its era and head: every search's
/// facts, each once, in the order of their ids; and its values after the space, in order. An
/// interval that holds no seat finds nothing.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub(crate) fn overlapping(region: &Region) -> Result<(String, Vec<Value>), Error> {
    let (mut texts, values) = searches(region, FOUND)?;
    if texts.is_empty() {
        texts.push("SELECT NULL::bytea AS id, NULL::bytea AS written WHERE false".to_owned());
    }
    let body = format!(
        "LEFT JOIN LATERAL ({}) AS found ON true ORDER BY found.id",
        texts.join(" UNION ")
    );
    Ok((body, values))
}

/// Returns a search's text with its parameters from `$2` on, its role and its values, numbered
/// from `role` on; `$1`, the space, stays.
fn renumbered(text: &str, role: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        let after = after.get(1..).unwrap_or_default();
        let end = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        let (number, tail) = after.split_at(end);
        out.push('$');
        match number.parse::<usize>() {
            Ok(number) if number >= 2 => out.push_str(&(role + number - 2).to_string()),
            Ok(_) | Err(_) => out.push_str(number),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Returns the searches of one of the port's: one, or one for each kind for every seat of a role.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each search of the port's sum, each its table and condition, so the searches read as one list"
)]
fn search(seek: &Seek) -> Vec<Search> {
    let key = |text: &str| Value::Key(text.as_bytes().to_vec());
    let (table, more, role, values) = match seek {
        Seek::Every { role } => ("cover_every", "", role, Vec::new()),
        Seek::Seat { role, point } => (
            "cover_seat",
            "AND covered.point = $3",
            role,
            vec![key(point)],
        ),
        Seek::SeatsFrom { role, low, high } => {
            ("cover_seat", POINTS_FROM, role, vec![key(low), key(high)])
        }
        Seek::SeatsNumbered {
            role,
            within,
            first,
            last,
        } => (
            "cover_seat",
            NUMBERED,
            role,
            numbered(key(within), *first, *last),
        ),
        Seek::Prefix { role, prefix } => (
            "cover_prefix",
            "AND covered.prefix = $3",
            role,
            vec![key(prefix)],
        ),
        Seek::PrefixesFrom { role, low, high } => (
            "cover_prefix",
            PREFIXES_FROM,
            role,
            vec![key(low), key(high)],
        ),
        Seek::PrefixesNumbered {
            role,
            within,
            first,
            last,
        } => (
            "cover_prefix",
            NUMBERED,
            role,
            numbered(key(within), *first, *last),
        ),
        Seek::IntervalsOf { role, within } => (
            "cover_interval",
            "AND covered.within = $3",
            role,
            vec![key(within)],
        ),
        Seek::IntervalsFrom { role, low, high } => (
            "cover_interval",
            WITHIN_FROM,
            role,
            vec![key(low), key(high)],
        ),
        Seek::Forked {
            role,
            within,
            low,
            high,
        } => (
            "cover_interval",
            FORKED,
            role,
            numbered(key(within), *low, *high),
        ),
        Seek::Reaching {
            role,
            within,
            node,
            low,
        } => (
            "cover_interval",
            REACHING,
            role,
            numbered(key(within), *node, *low),
        ),
        Seek::Starting {
            role,
            within,
            node,
            high,
        } => (
            "cover_interval",
            STARTING,
            role,
            numbered(key(within), *node, *high),
        ),
        Seek::All { role } => {
            return ["cover_seat", "cover_prefix", "cover_interval"]
                .into_iter()
                .map(|table| one(table, "", role, Vec::new()))
                .collect();
        }
    };
    vec![one(table, more, role, values)]
}

/// Returns one search of the table given, by its condition past the space and the role.
fn one(table: &'static str, more: &'static str, role: &str, values: Vec<Value>) -> Search {
    Search {
        table,
        more,
        role: role.as_bytes().to_vec(),
        values,
    }
}

/// Returns the values of a search by a type and two numbers.
fn numbered(within: Value, low: i64, high: i64) -> Vec<Value> {
    vec![within, Value::Number(low), Value::Number(high)]
}

/// The condition of the seats whose point is in a range of texts.
const POINTS_FROM: &str = "AND covered.point >= $3 AND covered.point < $4";

/// The condition of the prefixes in a range of texts.
const PREFIXES_FROM: &str = "AND covered.prefix >= $3 AND covered.prefix < $4";

/// The condition of the intervals of a type in a range of texts.
const WITHIN_FROM: &str = "AND covered.within >= $3 AND covered.within < $4";

/// The condition of a seat or a prefix that is a number of a type in a range.
const NUMBERED: &str = "AND covered.within = $3 AND covered.number BETWEEN $4 AND $5";

/// The condition of the intervals of a type kept at a node within a range.
const FORKED: &str = "AND covered.within = $3 AND covered.fork BETWEEN $4 AND $5";

/// The condition of the intervals of a type kept at a node, whose last number reaches a number.
const REACHING: &str = "AND covered.within = $3 AND covered.fork = $4 AND covered.last >= $5";

/// The condition of the intervals of a type kept at a node, whose first number is at or before a
/// number.
const STARTING: &str = "AND covered.within = $3 AND covered.fork = $4 AND covered.first <= $5";

/// The statements that clear the rows of a step's facts, one for each kind of region.
pub(crate) const CLEARED: [&str; 4] = [
    "DELETE FROM {s}.cover_seat WHERE space = $1 AND fact = ANY($2)",
    "DELETE FROM {s}.cover_prefix WHERE space = $1 AND fact = ANY($2)",
    "DELETE FROM {s}.cover_interval WHERE space = $1 AND fact = ANY($2)",
    "DELETE FROM {s}.cover_every WHERE space = $1 AND fact = ANY($2)",
];

/// Writes the seats the facts of a step cover, a row each.
pub(crate) const SEATS: &str =
    "INSERT INTO {s}.cover_seat (space, fact, role, point, within, number)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[], $4::bytea[], $5::bytea[], $6::bigint[])
    ON CONFLICT DO NOTHING";

/// Writes the prefixes the facts of a step cover, a row each.
pub(crate) const PREFIXES: &str =
    "INSERT INTO {s}.cover_prefix (space, fact, role, prefix, within, number)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[], $4::bytea[], $5::bytea[], $6::bigint[])
    ON CONFLICT DO NOTHING";

/// Writes the intervals the facts of a step cover, a row each.
pub(crate) const INTERVALS: &str =
    "INSERT INTO {s}.cover_interval (space, fact, role, within, fork, first, last)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[], $4::bytea[], $5::bigint[], $6::bigint[],
        $7::bigint[])
    ON CONFLICT DO NOTHING";

/// Writes every seat of a role the facts of a step cover, a row each.
pub(crate) const EVERY: &str = "INSERT INTO {s}.cover_every (space, fact, role)
    SELECT $1, * FROM unnest($2::bytea[], $3::bytea[]) ON CONFLICT DO NOTHING";

/// Holds the rows of the seats, or of the prefixes, a step's facts cover, a column a list.
#[derive(Default)]
pub(crate) struct Points {
    /// Each row's fact.
    pub(crate) fact: Vec<Vec<u8>>,
    /// Each row's space and role, in their kept form.
    pub(crate) role: Vec<Vec<u8>>,
    /// Each row's point, or prefix.
    pub(crate) text: Vec<Vec<u8>>,
    /// The type each row's text names a number within, where it names one.
    pub(crate) within: Vec<Option<Vec<u8>>>,
    /// The number each row's text names, where it names one.
    pub(crate) number: Vec<Option<i64>>,
}

impl Points {
    /// Adds the row of a seat or a prefix.
    fn push(&mut self, fact: &[u8], role: &str, text: &str, numbered: Option<&(String, i64)>) {
        let (within, number) = numbered
            .map(|(within, at)| (within.as_bytes().to_vec(), *at))
            .unzip();
        self.fact.push(fact.to_vec());
        self.role.push(role.as_bytes().to_vec());
        self.text.push(text.as_bytes().to_vec());
        self.within.push(within);
        self.number.push(number);
    }
}

/// Holds the rows of the intervals a step's facts cover, a column a list.
#[derive(Default)]
pub(crate) struct Intervals {
    /// Each row's fact.
    pub(crate) fact: Vec<Vec<u8>>,
    /// Each row's space and role, in their kept form.
    pub(crate) role: Vec<Vec<u8>>,
    /// Each row's type.
    pub(crate) within: Vec<Vec<u8>>,
    /// The node each row is kept at.
    pub(crate) fork: Vec<i64>,
    /// Each row's first number.
    pub(crate) first: Vec<i64>,
    /// Each row's last number.
    pub(crate) last: Vec<i64>,
}

/// Holds the rows a step's facts cover, a table of columns for each kind of region.
#[derive(Default)]
pub(crate) struct Columns {
    /// The seats.
    pub(crate) seats: Points,
    /// The prefixes.
    pub(crate) prefixes: Points,
    /// The intervals.
    pub(crate) intervals: Intervals,
    /// Every seat of a role: each row's fact, and its space and role.
    pub(crate) every: (Vec<Vec<u8>>, Vec<Vec<u8>>),
}

impl Columns {
    /// Adds the rows of each region a fact covers.
    pub(crate) fn add(&mut self, fact: &[u8], covers: &[Cover]) {
        for row in covers {
            match row {
                Cover::Seat {
                    role,
                    point,
                    numbered,
                } => self.seats.push(fact, role, point, numbered.as_ref()),
                Cover::Prefix {
                    role,
                    prefix,
                    numbered,
                } => self.prefixes.push(fact, role, prefix, numbered.as_ref()),
                Cover::Interval {
                    role,
                    within,
                    fork,
                    first,
                    last,
                } => {
                    let intervals = &mut self.intervals;
                    intervals.fact.push(fact.to_vec());
                    intervals.role.push(role.as_bytes().to_vec());
                    intervals.within.push(within.as_bytes().to_vec());
                    intervals.fork.push(*fork);
                    intervals.first.push(*first);
                    intervals.last.push(*last);
                }
                Cover::Every { role } => {
                    self.every.0.push(fact.to_vec());
                    self.every.1.push(role.as_bytes().to_vec());
                }
            }
        }
    }
}

/// Returns the statements that write what a step's facts cover, a statement for each kind of
/// region a fact covers, each text in the schema `sql` writes it in: a commit's, an import's or a
/// restore's for each space, and the sixth migration's (`schema::within`).
pub(crate) fn written<'a>(
    sql: impl Fn(&str) -> String,
    space: &'a Vec<u8>,
    covers: &'a Columns,
) -> Vec<(String, Parameters<'a>)> {
    let mut statements = Vec::new();
    for (text, points) in [(SEATS, &covers.seats), (PREFIXES, &covers.prefixes)] {
        if !points.fact.is_empty() {
            statements.push((
                sql(text),
                vec![
                    (space as &(dyn ToSql + Sync), Type::BYTEA),
                    (&points.fact, Type::BYTEA_ARRAY),
                    (&points.role, Type::BYTEA_ARRAY),
                    (&points.text, Type::BYTEA_ARRAY),
                    (&points.within, Type::BYTEA_ARRAY),
                    (&points.number, Type::INT8_ARRAY),
                ],
            ));
        }
    }
    let intervals = &covers.intervals;
    if !intervals.fact.is_empty() {
        statements.push((
            sql(INTERVALS),
            vec![
                (space as &(dyn ToSql + Sync), Type::BYTEA),
                (&intervals.fact, Type::BYTEA_ARRAY),
                (&intervals.role, Type::BYTEA_ARRAY),
                (&intervals.within, Type::BYTEA_ARRAY),
                (&intervals.fork, Type::INT8_ARRAY),
                (&intervals.first, Type::INT8_ARRAY),
                (&intervals.last, Type::INT8_ARRAY),
            ],
        ));
    }
    if !covers.every.0.is_empty() {
        statements.push((
            sql(EVERY),
            vec![
                (space as &(dyn ToSql + Sync), Type::BYTEA),
                (&covers.every.0, Type::BYTEA_ARRAY),
                (&covers.every.1, Type::BYTEA_ARRAY),
            ],
        ));
    }
    statements
}

#[cfg(test)]
mod tests {
    use super::renumbered;

    /// A search's role and values are numbered after those before it, and its space stays.
    ///
    /// Scenario: a search's condition on its space `$1`, its role `$2` and three values `$3` to
    /// `$5`, renumbered to follow nothing and to follow twenty parameters, where a role at `$21`
    /// would rewrite values numbered `$22` and `$23` if they were renumbered one after another.
    ///
    /// Expected behavior:
    /// - following nothing, the text is as it was;
    /// - following twenty, the role is `$21` and the values `$22` to `$24`, and the space `$1`.
    #[test]
    fn a_search_s_role_and_values_are_numbered_after_those_before_it_and_its_space_stays() {
        let text = "space = $1 AND role = $2 AND a = $3 AND b BETWEEN $4 AND $5";

        let first = renumbered(text, 2);
        let later = renumbered(text, 21);

        assert_eq!(first, text);
        assert_eq!(
            later,
            "space = $1 AND role = $21 AND a = $22 AND b BETWEEN $23 AND $24"
        );
    }
}
