// SPDX-License-Identifier: Apache-2.0
//! The highest count of each kind of id the plane makes, among the ids a backup's facts hold: what
//! an anchor must hold at least for the plane to make no id twice after a restore of it (§9,
//! clause 3). The kinds are the kernel's, `kernel::admit::MADE`, and an id is one of a kind as
//! `kernel::shape::ledger::Id::count_of` reads it: so a count is the highest id made, never how
//! many ids there are, which a store that skipped some at a restart holds fewer of.

use std::collections::BTreeMap;

use kernel::admit::MADE;
use kernel::shape::ledger::{Id, Name, Space};

use crate::{Count, Error};

/// Returns, for each space and each kind of id the plane makes, the highest count among the ids
/// of that kind that `ids` holds in the space, whatever their order, by space and then in
/// `MADE`'s order; none for a kind a space holds no id of.
///
/// # Errors
///
/// [`Error::Unreadable`] when an id of a kind holds a count that is not below 2^63: no id the
/// plane made, since no anchor holds such a count, so what holds it was not written by a store.
///
/// # Examples
///
/// ```
/// use kernel::shape::ledger::{Id, Name, Space};
/// use munus_store::kept::made::counted;
///
/// let a = Space(Name("a".to_owned()));
/// let ids = ["task-1", "task-66", "task-9", "set-1", "steps"]
///     .map(|id| (a.clone(), Id(id.to_owned())));
///
/// let counts: Vec<(String, u64)> = counted(ids)
///     .unwrap()
///     .into_iter()
///     .map(|count| (count.kind.0, count.next))
///     .collect();
/// assert_eq!(counts, [("set".to_owned(), 1), ("task".to_owned(), 66)]);
/// ```
pub fn counted(ids: impl IntoIterator<Item = (Space, Id)>) -> Result<Vec<Count>, Error> {
    let mut highest: BTreeMap<(Space, usize), (Name, u64)> = BTreeMap::new();
    let words = MADE.map(|word| Name(word.to_owned()));
    for (space, id) in ids {
        for (place, word) in words.iter().enumerate() {
            if let Some(count) = id.count_of(word) {
                if i64::try_from(count).is_err() {
                    return Err(Error::Unreadable);
                }
                let held = highest
                    .entry((space.clone(), place))
                    .or_insert_with(|| (word.clone(), 0));
                held.1 = held.1.max(count);
            }
        }
    }
    Ok(highest
        .into_iter()
        .map(|((space, _), (kind, next))| Count { space, kind, next })
        .collect())
}
