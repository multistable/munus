// SPDX-License-Identifier: Apache-2.0
//! The guard on wakes (§6.7; §8.4, rule 7): how many wakes an address is granted in a day, the fold
//! within which a wake asked is folded into the one already granted, and each principal's share of
//! the day's wakes at the address.
//!
//! A wake is decided where its card lets it be woken: folded where one was granted at its address
//! less than a fold before; else deferred by the guard where the address's wakes of the last day,
//! with it, are past the line on wakes; else deferred by the share where its principal's wakes
//! there, with it, are past its share of that line, compared exactly (§6.2); else granted. Each
//! wake granted is counted, over a window, at its address and at its address and its principal,
//! as the caps' groups are (`caps::at`, `caps::mine`). A line set to none holds nothing: without a
//! line on wakes, neither the guard nor the share holds; without a fold, nothing folds. The
//! principal is the one the send is made by: a charter's attribute of identity, and a grant's
//! grantor, are not built.

use alloc::vec;
use alloc::vec::Vec;

use crate::ledger::measure::summed;
use crate::rules::caps;
use crate::rules::guards::{self, Guard};
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Appended, Grouped, Measure, Time, Window};
use crate::shape::parties::Principal;
use crate::shape::rules::{Bound, Clause, Share};
use crate::shape::seats::Seat;
use crate::shape::task::{Deferral, Granted, Owed, Wake};

/// The day the line on wakes and each share of it count over (§6.7).
pub const DAY: Time = Time(86_400);

/// The lines on wakes in force: the line on an address's wakes in a day, the fold, and a
/// principal's share of the first, each where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// How many wakes an address is granted in a day.
    pub wakes: Option<u32>,
    /// How close after a granted wake another is folded into it.
    pub fold: Option<Time>,
    /// A principal's share of an address's wakes in a day.
    pub share: Option<Share>,
}

/// Returns the lines on wakes in force among `rules`.
///
/// # Errors
///
/// As `guards::line` for each line; [`Stop::Fault`] for a line of another shape than its guard's.
pub fn lines(rules: &[Clause]) -> Result<Lines, Stop> {
    let fold = match guards::line(rules, Guard::Fold)?.map(|line| &line.bound) {
        None => None,
        Some(Bound::Length(length)) => Some(*length),
        Some(
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Share(_),
        ) => {
            return Err(Stop::Fault(Fault(
                "a guard's line of another shape than its own",
            )));
        }
    };
    Ok(Lines {
        wakes: guards::count(rules, Guard::Wakes)?,
        fold,
        share: caps::share(rules, Guard::WakesShare)?,
    })
}

/// Returns the key of each sum a wake at `to` asked by `principal` at `now` is decided by under
/// `lines`: the address's wakes within the fold, where there is one; its wakes in the day, where
/// there is a line on wakes; and the principal's there, where there is also a share.
fn keys(
    lines: &Lines,
    to: &Seat,
    principal: &Principal,
    now: Time,
) -> Vec<(Measure, Vec<Grouped>, Window, Time)> {
    let measure = || guards::measure(Guard::Wakes);
    let mut keys = Vec::new();
    if let Some(fold) = lines.fold.filter(|fold| fold.0 > 0) {
        let within = Window::Rolling(fold.min(DAY));
        keys.push((measure(), caps::at(to), within, now));
    }
    if lines.wakes.is_some() {
        keys.push((measure(), caps::at(to), Window::Rolling(DAY), now));
        if lines.share.is_some() {
            keys.push((
                measure(),
                caps::mine(to, principal),
                Window::Rolling(DAY),
                now,
            ));
        }
    }
    keys
}

/// Names the reads a wake at `to` asked by `principal` at `now` rests on under the lines in force
/// among `rules`, where they are known: each sum it is decided by.
pub fn reads(rules: &[Clause], to: &Seat, principal: &Principal, now: Time, round: &mut Round<'_>) {
    if let Ok(lines) = lines(rules) {
        for key in keys(&lines, to, principal, now) {
            round.read::<kind::Sum>(key);
        }
    }
}

/// Returns what the plane decides of a wake at `to`, asked by `principal` at `now`, whose card lets
/// it be woken, under `lines` (§6.7; §8.4, rule 7): folded, deferred by the guard or by the share,
/// or granted at `now`, its fold ending a fold later, owed and not yet called, its next call for
/// the caller to set.
///
/// # Errors
///
/// [`Stop::Ask`] where a sum it rests on is not known.
pub fn decide(
    lines: &Lines,
    to: &Seat,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Wake, Stop> {
    let mut sums = Vec::new();
    for key in keys(lines, to, principal, now) {
        sums.push(summed(round.need::<kind::Sum>(key)?));
    }
    let mut sums = sums.into_iter();
    if lines.fold.is_some_and(|fold| fold.0 > 0) && sums.next().is_some_and(|folded| folded > 0) {
        return Ok(Wake::Folded);
    }
    if let Some(line) = lines.wakes {
        let day = sums.next().unwrap_or(0);
        if with_itself(day) > u64::from(line) {
            return Ok(Wake::Deferred(Deferral::Guard));
        }
        if let (Some(share), Some(mine)) = (lines.share, sums.next())
            && share.passed_by(with_itself(mine), u64::from(line))
        {
            return Ok(Wake::Deferred(Deferral::Share));
        }
    }
    let fold = lines.fold.unwrap_or(Time(0));
    Ok(Wake::Granted(Granted {
        at: now,
        ends: Time(now.0.saturating_add(fold.0)),
        owed: Owed {
            to: to.clone(),
            calls: 0,
            next: None,
        },
    }))
}

/// Returns a count with the wake counted in it (§6.2): one more, none below 0.
fn with_itself(count: i64) -> u64 {
    u64::try_from(count).unwrap_or(0).saturating_add(1)
}

/// Returns what a wake granted at `to`, asked by `principal`, appends: one in the day's count at
/// the address, and one at the address and the principal.
#[must_use]
pub fn counted(to: &Seat, principal: &Principal) -> Vec<Appended> {
    vec![
        Appended {
            measure: guards::measure(Guard::Wakes),
            group: caps::at(to),
            amount: 1,
        },
        Appended {
            measure: guards::measure(Guard::Wakes),
            group: caps::mine(to, principal),
            amount: 1,
        },
    ]
}
