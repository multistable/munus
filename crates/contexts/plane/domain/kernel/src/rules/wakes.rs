// SPDX-License-Identifier: Apache-2.0
//! The guard on wakes (§6.7; §8.4, rule 7): how many wakes an address is granted in a day, the fold
//! within which a wake asked is folded into the one already granted, each principal's share of
//! the day's wakes at the address, and the spend on wakes.
//!
//! A wake is decided where its card lets it be woken: folded where one was granted at its address
//! less than a fold before; else deferred by the spend where its estimate, the price its card
//! states, is past the owner's line for a send, or where the estimates of the wakes granted in the
//! space over the day before, with it, are past the line for a day, on a meter both state; else
//! deferred by the guard where the address's wakes of the last day, with it, are past the line on
//! wakes; else deferred by the share where its principal's wakes there, with it, are past its
//! share of that line, each compared exactly (§6.2); else granted. Each wake granted is counted,
//! over a window, at its address and at its address and its principal, as the caps' groups are
//! (`caps::at`, `caps::mine`), and its estimate is summed on each meter its card prices, whether
//! or not a line is set, so that a line set later counts the wakes before it. A wake deferred or
//! folded adds nothing, and no cost reported is read. A line set to none holds nothing: without a
//! line on wakes, neither the guard nor the share holds; without a fold, nothing folds; and there
//! is no spend on wakes until an owner sets one. A card that states no price adds no estimate, and
//! no spend defers its wakes. The principal is the one the send is made by: a charter's attribute
//! of identity, and a grant's grantor, are not built.

use alloc::vec;
use alloc::vec::Vec;

use crate::ledger::meter;
use crate::rules::caps;
use crate::rules::guards::{self, Guard};
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Appended, Estimate, Exact, Grouped, Measure, Meter, Time, Window};
use crate::shape::parties::Principal;
use crate::shape::rules::{Bound, Clause, Share, Spend};
use crate::shape::seats::Seat;
use crate::shape::task::{Deferral, Granted, Owed, Wake};

/// The day the line on wakes and each share of it count over (§6.7).
pub const DAY: Time = Time(86_400);

/// The lines on wakes in force: the line on an address's wakes in a day, the fold, a principal's
/// share of the first, and the spend on wakes, each where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// How many wakes an address is granted in a day.
    pub wakes: Option<u32>,
    /// How close after a granted wake another is folded into it.
    pub fold: Option<Time>,
    /// A principal's share of an address's wakes in a day.
    pub share: Option<Share>,
    /// The owner's lines on a wake's estimate, for a send and for the space in a day.
    pub spend: Option<Spend>,
}

/// Returns the lines on wakes in force among `rules`.
///
/// # Errors
///
/// As `guards::line` for each line; [`Stop::Fault`] for a line of another shape than its guard's.
pub fn lines(rules: &[Clause]) -> Result<Lines, Stop> {
    let shape = || Stop::Fault(Fault("a guard's line of another shape than its own"));
    let fold = match guards::line(rules, Guard::Fold)?.map(|line| &line.bound) {
        None => None,
        Some(Bound::Length(length)) => Some(*length),
        Some(
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Share(_)
            | Bound::Spend(_),
        ) => return Err(shape()),
    };
    let spend = match guards::line(rules, Guard::SpendOnWakes)?.map(|line| &line.bound) {
        None => None,
        Some(Bound::Spend(spend)) => Some(*spend),
        Some(
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Length(_)
            | Bound::Share(_),
        ) => return Err(shape()),
    };
    Ok(Lines {
        wakes: guards::count(rules, Guard::Wakes)?,
        fold,
        share: caps::share(rules, Guard::WakesShare)?,
        spend,
    })
}

/// Returns the key of each sum a wake at `to` asked by `principal` at `now` is decided by under
/// `lines`: the address's wakes within the fold, where there is one; its wakes in the day, where
/// there is a line on wakes; the principal's there, where there is also a share; and the space's
/// estimates of the day, on each meter of the spend's line for a day.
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
    for (meter, _) in per_day(lines) {
        keys.push((spent(), vec![Grouped::Meter(meter)], Window::Rolling(DAY), now));
    }
    keys
}

/// The measure the spend on wakes sums each estimate in.
fn spent() -> Measure {
    guards::measure(Guard::SpendOnWakes)
}

/// Returns the spend's line for a day on each meter it states, where there is a spend.
fn per_day(lines: &Lines) -> Vec<(Meter, Exact)> {
    lines
        .spend
        .map(|spend| meter::stated(&spend.per_day))
        .unwrap_or_default()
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
/// it be woken and states `price`, under `lines` (§6.7; §8.4, rule 7): folded, deferred by the
/// spend, the guard or the share, in that order, or granted at `now`, its fold ending a fold later,
/// owed and not yet called, its next call for the caller to set.
///
/// # Errors
///
/// [`Stop::Ask`] where a sum it rests on is not known.
pub fn decide(
    lines: &Lines,
    (to, price): (&Seat, &Estimate),
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Wake, Stop> {
    let mut sums = Vec::new();
    for key in keys(lines, to, principal, now) {
        sums.push(*round.need::<kind::Sum>(key)?);
    }
    let mut sums = sums.into_iter();
    let folded = lines.fold.is_some_and(|fold| fold.0 > 0) && sums.next().is_some_and(|n| n > 0);
    let day = lines.wakes.map(|line| (line, sums.next().unwrap_or(0)));
    let mine = match (lines.wakes, lines.share) {
        (Some(_), Some(share)) => sums.next().map(|mine| (share, mine)),
        (Some(_) | None, None) | (None, Some(_)) => None,
    };
    let spent: Vec<(Meter, i64)> = per_day(lines)
        .into_iter()
        .map(|(meter, _)| meter)
        .zip(sums)
        .collect();
    if folded {
        return Ok(Wake::Folded);
    }
    if lines.spend.is_some_and(|spend| past_spend(&spend, price, &spent)) {
        return Ok(Wake::Deferred(Deferral::Spend(*price)));
    }
    if let Some((line, day)) = day {
        if with_itself(day) > u64::from(line) {
            return Ok(Wake::Deferred(Deferral::Guard));
        }
        if let Some((share, mine)) = mine
            && share.passed_by(with_itself(mine), u64::from(line))
        {
            return Ok(Wake::Deferred(Deferral::Share));
        }
    }
    let fold = lines.fold.unwrap_or(Time(0));
    Ok(Wake::Granted(Granted {
        at: now,
        ends: Time(now.0.saturating_add(fold.0)),
        owed: Some(Owed::default()),
    }))
}

/// Returns whether a wake estimated at `price` is past `spend`, the space's estimates of the day
/// before summing to `spent` on each meter of its line for a day: where, on a meter both state,
/// its estimate is more than the line for a send, or the day's sum with it is more than the line
/// for a day. Reaching a line is not passing it (§6.2), and a price that states no meter of a
/// line is never past it.
fn past_spend(spend: &Spend, price: &Estimate, spent: &[(Meter, i64)]) -> bool {
    let per_send = meter::stated(&spend.per_send);
    let per_day = meter::stated(&spend.per_day);
    meter::stated(price).iter().any(|(on, amount)| {
        let sent = per_send.iter().any(|(at, line)| at == on && amount > line);
        let before = (spent.iter().find(|(at, _)| at == on))
            .map_or(0, |(_, sum)| u64::try_from(*sum).unwrap_or(0));
        let with_it = u128::from(before) + u128::from(amount.0);
        let day = (per_day.iter()).any(|(at, line)| at == on && with_it > u128::from(line.0));
        sent || day
    })
}

/// Returns a count with the wake counted in it (§6.2): one more, none below 0.
fn with_itself(count: i64) -> u64 {
    u64::try_from(count).unwrap_or(0).saturating_add(1)
}

/// Returns what a wake granted at `to`, asked by `principal`, whose card states `price`, appends:
/// one in the day's count at the address, and one at the address and the principal; and its
/// estimate on each meter `price` states, which the spend on wakes sums over the space. The price
/// is the card's word, and no cost reported for the wake is counted (§6.7).
#[must_use]
pub fn counted(to: &Seat, principal: &Principal, price: &Estimate) -> Vec<Appended> {
    let mut appended = vec![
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
    ];
    for (meter, amount) in meter::stated(price) {
        appended.push(Appended {
            measure: spent(),
            group: vec![Grouped::Meter(meter)],
            amount: i64::try_from(amount.0).unwrap_or(i64::MAX),
        });
    }
    appended
}
