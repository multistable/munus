// SPDX-License-Identifier: Apache-2.0
//! The measures (§1.4): the closed list as summaries that combine, which window holds an entry or
//! a fact, the read of one group of a measure over a window, and the count of one group of a
//! measure over live facts.
//!
//! A summary is what a measure holds over a run of entries or facts. Two runs joined, the earlier
//! first, have the summary of the two combined, and the empty summary changes nothing it is
//! combined with: that is each measure's law. A measure over a window is appended to by verdicts,
//! one amount for each group a step moves, and read as the sum of what the window holds. A
//! measure over live facts is kept by an index, which counts the facts it selects by their keys
//! (`ledger::keys`); no verdict appends to it. Its window is [`within`], which every store and
//! the replayer read by, so that the rule is said once.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::shape::ledger::{Grouped, Id, Keys, Measure, Time, Window};
use crate::shape::parties::Principal;

/// A kind of measure, one of §1.4's closed list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Exists: a witness's record of a kind over a state.
    Exists,
    /// A count.
    Count,
    /// A count of distinct principals.
    Distinct,
    /// A sum of a number field.
    Sum,
    /// A ratio of two counts.
    Ratio,
    /// A depth: how long a chain is.
    Depth,
    /// An age: how long ago the earliest began.
    Age,
    /// The time spent in a position.
    Position,
}

/// What a measure holds over a run of entries or facts, of one kind (§1.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Summary {
    /// How many of the records there are; read as whether there is one.
    Exists(i64),
    /// A count.
    Count(i64),
    /// The principals counted, each once.
    Distinct(BTreeSet<Principal>),
    /// A sum.
    Sum(i64),
    /// Two counts: those that passed, and all.
    Ratio {
        /// Those that passed.
        passed: i64,
        /// All.
        all: i64,
    },
    /// The deepest seen, where one was.
    Depth(Option<i64>),
    /// The earliest start seen, where one was.
    Age(Option<Time>),
    /// The time spent in a position, as `since + open × now`: each entry into it adds the
    /// negated time of the entry and one to `open`, each leaving adds its time and takes one
    /// from `open`, so a closed stay counts its length and an open one the time up to now.
    Position {
        /// The sum of the times of the leavings, less those of the entries.
        since: i64,
        /// How many stays are open.
        open: i64,
    },
}

/// A number read off a measure, compared with no rounding (§6.2): the first part over the
/// second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fraction {
    /// The part above the line.
    pub over: i64,
    /// The part below it, at least 1.
    pub under: i64,
}

impl Summary {
    /// Returns the summary of no entries of `kind`, which changes nothing it is combined with.
    #[must_use]
    pub const fn empty(kind: Kind) -> Self {
        match kind {
            Kind::Exists => Self::Exists(0),
            Kind::Count => Self::Count(0),
            Kind::Distinct => Self::Distinct(BTreeSet::new()),
            Kind::Sum => Self::Sum(0),
            Kind::Ratio => Self::Ratio { passed: 0, all: 0 },
            Kind::Depth => Self::Depth(None),
            Kind::Age => Self::Age(None),
            Kind::Position => Self::Position { since: 0, open: 0 },
        }
    }

    /// Returns the kind of the measure this summary is of.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Exists(_) => Kind::Exists,
            Self::Count(_) => Kind::Count,
            Self::Distinct(_) => Kind::Distinct,
            Self::Sum(_) => Kind::Sum,
            Self::Ratio { passed: _, all: _ } => Kind::Ratio,
            Self::Depth(_) => Kind::Depth,
            Self::Age(_) => Kind::Age,
            Self::Position { since: _, open: _ } => Kind::Position,
        }
    }

    /// Returns the summary of an entry into a position at `at`.
    #[must_use]
    pub fn entered(at: Time) -> Self {
        Self::Position {
            since: number(at).saturating_neg(),
            open: 1,
        }
    }

    /// Returns the summary of a leaving of a position at `at`.
    #[must_use]
    pub fn left(at: Time) -> Self {
        Self::Position {
            since: number(at),
            open: -1,
        }
    }

    /// Returns the summary of this run joined by `later`; none where the two are of different
    /// kinds, and so of no one measure.
    #[must_use]
    pub fn combine(&self, later: &Self) -> Option<Self> {
        Some(match (self, later) {
            (Self::Exists(a), Self::Exists(b)) => Self::Exists(a.saturating_add(*b)),
            (Self::Count(a), Self::Count(b)) => Self::Count(a.saturating_add(*b)),
            (Self::Distinct(a), Self::Distinct(b)) => Self::Distinct(a.union(b).cloned().collect()),
            (Self::Sum(a), Self::Sum(b)) => Self::Sum(a.saturating_add(*b)),
            (
                Self::Ratio { passed, all },
                Self::Ratio {
                    passed: more,
                    all: of,
                },
            ) => Self::Ratio {
                passed: passed.saturating_add(*more),
                all: all.saturating_add(*of),
            },
            (Self::Depth(a), Self::Depth(b)) => Self::Depth(match (a, b) {
                (Some(a), Some(b)) => Some(*a.max(b)),
                (Some(one), None) | (None, Some(one)) => Some(*one),
                (None, None) => None,
            }),
            (Self::Age(a), Self::Age(b)) => Self::Age(match (a, b) {
                (Some(a), Some(b)) => Some(*a.min(b)),
                (Some(one), None) | (None, Some(one)) => Some(*one),
                (None, None) => None,
            }),
            (
                Self::Position { since, open },
                Self::Position {
                    since: later_since,
                    open: later_open,
                },
            ) => Self::Position {
                since: since.saturating_add(*later_since),
                open: open.saturating_add(*later_open),
            },
            // jscpd:ignore-start: each side of the last arm names every kind, so that a kind added later stops the build here
            (
                Self::Exists(_)
                | Self::Count(_)
                | Self::Distinct(_)
                | Self::Sum(_)
                | Self::Ratio { passed: _, all: _ }
                | Self::Depth(_)
                | Self::Age(_)
                | Self::Position { since: _, open: _ },
                Self::Exists(_)
                | Self::Count(_)
                | Self::Distinct(_)
                | Self::Sum(_)
                | Self::Ratio { passed: _, all: _ }
                | Self::Depth(_)
                | Self::Age(_)
                | Self::Position { since: _, open: _ },
            ) => return None,
            // jscpd:ignore-end
        })
    }

    /// Returns what the measure reads at `now`: whether one exists, as 1 or 0; a count, a sum
    /// or the principals counted; a ratio, with none counted read as 0; the deepest, or 0; how
    /// long ago the earliest began, or 0; the time spent in the position.
    #[must_use]
    pub fn read(&self, now: Time) -> Fraction {
        let whole = |over| Fraction { over, under: 1 };
        match self {
            Self::Exists(records) => whole(i64::from(*records > 0)),
            Self::Count(counted) | Self::Sum(counted) => whole(*counted),
            Self::Distinct(principals) => {
                whole(i64::try_from(principals.len()).unwrap_or(i64::MAX))
            }
            Self::Ratio { passed, all } => {
                if *all > 0 {
                    Fraction {
                        over: *passed,
                        under: *all,
                    }
                } else {
                    whole(0)
                }
            }
            Self::Depth(deepest) => whole(deepest.unwrap_or(0)),
            Self::Age(earliest) => {
                whole(earliest.map_or(0, |began| number(Time(now.0.saturating_sub(began.0)))))
            }
            Self::Position { since, open } => {
                whole(since.saturating_add(open.saturating_mul(number(now))))
            }
        }
    }
}

/// Returns the summary of a run, the parts in order, from the empty summary of `kind`; none
/// where a part is of another kind.
#[must_use]
pub fn folded<'a>(kind: Kind, parts: impl IntoIterator<Item = &'a Summary>) -> Option<Summary> {
    parts
        .into_iter()
        .try_fold(Summary::empty(kind), |run, part| run.combine(part))
}

/// Returns whether `window`, read at `now`, holds what was recorded at `at` (§6.2): a rolling
/// one what was recorded less than its length before `now`; a fixed one what was recorded from
/// its start and before its end. Neither holds what was recorded after `now`: a read can stand
/// behind a row, where a replay or a decider is given an earlier time than a row's step, and it
/// counts what was recorded up to the time it is read at.
#[must_use]
pub const fn holds(window: Window, now: Time, at: Time) -> bool {
    at.0 <= now.0 && within(window, now, at)
}

/// Returns whether a fact that began to count at `since` counts in `window`, read at `now`, as
/// the reference model counts a measure over live facts: a rolling window holds what began less
/// than its length before `now`, and a fixed one what began from its start and before its end.
/// Neither is bounded at `now`: a fact that began after it counts, as the model counts it
/// (`models/reference/kernel/tasks.py`, `_repeats`: `t["opened"] > w.now - window`). That is
/// where it differs from [`holds`], which a measure over a window reads.
#[must_use]
pub const fn within(window: Window, now: Time, since: Time) -> bool {
    match window {
        Window::Rolling(length) => since.0.saturating_add(length.0) > now.0,
        Window::Fixed { from, to } => since.0 >= from.0 && since.0 < to.0,
    }
}

/// Returns the count of one group of a measure over live facts at `now` (§1.4): how many ids the
/// facts of `keyed`, each by its id and its keys, count once in the group, each where `window`
/// holds the time it began to count ([`within`]), and every one where no window is given. What
/// the fact `without` counts is left out, and another fact that counts the same id still counts
/// it.
#[must_use]
pub fn counted<'k>(
    keyed: impl IntoIterator<Item = (&'k Id, &'k Keys)>,
    (measure, group): (&Measure, &[Grouped]),
    window: Option<Window>,
    now: Time,
    without: Option<&Id>,
) -> usize {
    keyed
        .into_iter()
        .filter(|(id, _)| Some(*id) != without)
        .flat_map(|(_, keys)| keys.counts.iter())
        .filter(|counts| counts.measure == *measure && counts.group == group)
        .filter(|counts| window.is_none_or(|window| within(window, now, counts.since)))
        .map(|counts| &counts.once)
        .collect::<BTreeSet<&Id>>()
        .len()
}

/// Returns the amounts appended to one group of a measure, each at the time of its step, that
/// `window` holds at `now`, in the order of `rows`: the read of one group over a window (§1.4).
#[must_use]
pub fn held(rows: &[(Time, i64)], window: Window, now: Time) -> Vec<(Time, i64)> {
    rows.iter()
        .filter(|(at, _)| holds(window, now, *at))
        .copied()
        .collect()
}

/// Returns the sum of `amounts`, in their order: what a measure over a window reads of one group
/// is the sum of what the window holds (§1.4).
#[must_use]
pub fn summed(amounts: &[(Time, i64)]) -> i64 {
    amounts
        .iter()
        .fold(0, |sum, (_, amount)| sum.saturating_add(*amount))
}

/// Returns from when a rolling window of `length` sums no more than `most` of `amounts`, none of
/// them below 0 and nothing more being appended: when the newest amount that has to leave it does,
/// since [`holds`] drops an amount once its length has passed. None where it never does, `most`
/// being below 0, and none where the amounts sum no more than it already.
#[must_use]
pub fn frees(amounts: &[(Time, i64)], length: Time, most: i64) -> Option<Time> {
    if most < 0 {
        return None;
    }
    let mut newest = amounts.to_vec();
    newest.sort_unstable_by(|(one, _), (other, _)| other.cmp(one));
    let mut sum = 0_i64;
    newest.into_iter().find_map(|(at, amount)| {
        sum = sum.saturating_add(amount);
        (sum > most).then(|| Time(at.0.saturating_add(length.0)))
    })
}

/// Returns a time as a signed number, as large as one holds where it is larger.
fn number(time: Time) -> i64 {
    i64::try_from(time.0).unwrap_or(i64::MAX)
}
