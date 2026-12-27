// SPDX-License-Identifier: Apache-2.0
//! The read by overlap of regions and the start of an id on Postgres: the searches of a read by
//! overlap (`cover`), each held to the ids that begin so before any fact is read.

use kernel::shape::seats::Region;
use store::Error;

use super::{Value, searches};

#[cfg(test)]
mod tests;

/// The ids of the facts found by one search: the head of every search of a read by overlap and the
/// start of an id.
const NAMED: &str = "SELECT covered.fact FROM {s}.{table} AS covered
    WHERE covered.space = $1 AND covered.role = $2";

/// Returns the body of the read by overlap of `region` and the start of an id, to follow its era
/// and head: the facts
/// [`overlapping`](super::overlapping) finds whose id begins with `start`, each once, in the order
/// of their ids; and its values after the space, in order.
///
/// Each search is held to the ids from the start up to the start followed by the byte 0xFF, which
/// no text in UTF-8 holds, before any fact is read: the primary key of each table opens with the
/// space and the fact, so that range is a range of the key. Each fact is then read by its own key,
/// a subquery for each, as the read by a party and a start does, so that no estimate has the
/// server read the space's facts whole.
///
/// # Errors
///
/// As [`overlapping`](super::overlapping).
pub(crate) fn overlapping_begins(
    region: &Region,
    start: &str,
) -> Result<(String, Vec<Value>), Error> {
    let (mut texts, mut values) = searches(region, NAMED)?;
    if texts.is_empty() {
        texts.push("SELECT NULL::bytea AS fact WHERE false".to_owned());
    } else {
        let at = values.len() + 2;
        let begins =
            format!(" AND covered.fact >= ${at} AND covered.fact < ${at} || '\\xff'::bytea");
        for text in &mut texts {
            text.push_str(&begins);
        }
        values.push(Value::Key(start.as_bytes().to_vec()));
    }
    let body = format!(
        "LEFT JOIN LATERAL (SELECT named.fact AS id,
            (SELECT fact.written FROM {{s}}.fact
                WHERE fact.space = $1 AND fact.id = named.fact) AS written
        FROM ({}) AS named) AS found ON true
    ORDER BY found.id",
        texts.join(" UNION ")
    );
    Ok((body, values))
}
