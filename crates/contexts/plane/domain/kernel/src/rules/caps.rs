// SPDX-License-Identifier: Apache-2.0
//! The caps on open tasks and each principal's share of them (§6.7, §8.1): what one address may
//! have unattended, and gated, counting each task a send opens there, each copy and each address of
//! a selection.
//!
//! Past the cap of unattended tasks, or its principal's share of it, a new task is `gated` (§4.5);
//! past the cap of gated tasks, or its principal's share of it, the send is refused whole. A send's
//! tasks are counted one by one, in the order of its addresses, each with those before it, each cap
//! before its share. A cap is a measure over live facts at the address, and a principal's share
//! reads the same measure at the address and the principal (`guards::counts`). The principal is
//! the one the act is made by: a charter's attribute of identity is not built.

use alloc::{collections::BTreeMap, vec, vec::Vec};

use crate::rules::guards::{self, Guard};
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Grouped, Measure, Time};
use crate::shape::parties::{Party, Principal};
use crate::shape::rules::{Bound, Clause, Share};
use crate::shape::seats::Seat;

/// The rule a refusal at a cap or a share names: the row of §6.7 the caps are on.
pub const RULE: &str = "open tasks";

/// The line a task is past at its address (§6.7): the cap itself, or its principal's share of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    /// The cap: `cap`.
    Cap,
    /// The principal's share of it: `share`.
    Share,
}

impl Past {
    /// Returns its word: the code of a refusal past the cap of gated tasks, and what the plane's
    /// `gate` of a task states.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Cap => "cap",
            Self::Share => "share",
        }
    }
}

/// The caps in force and the share of each: the count of each cap, where it has a line, and the
/// share, where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// The cap of unattended tasks.
    pub unattended: Option<u32>,
    /// The cap of gated tasks.
    pub gated: Option<u32>,
    /// A principal's share of each cap. A share of none of the cap is a share: its sends fill
    /// none of it (§6.7), so each of its tasks is past it.
    pub share: Option<Share>,
}

/// Returns the line of `guard`, a share of a cap, in force among `rules`; none where it has none.
///
/// # Errors
///
/// As `guards::line`; [`Stop::Fault`] for a share's line that is no share.
pub fn share(rules: &[Clause], guard: Guard) -> Result<Option<Share>, Stop> {
    match guards::line(rules, guard)?.map(|line| &line.bound) {
        None => Ok(None),
        Some(Bound::Share(share)) => Ok(Some(*share)),
        Some(
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Length(_)
            | Bound::Spend(_),
        ) => Err(Stop::Fault(Fault("a share's line that is no share"))),
    }
}

/// Returns the caps in force among `rules` and the share.
///
/// # Errors
///
/// As `guards::line` for each line; [`Stop::Fault`] for a share's line that is no share.
pub fn lines(rules: &[Clause]) -> Result<Lines, Stop> {
    let share = share(rules, Guard::Share)?;
    Ok(Lines {
        unattended: guards::count(rules, Guard::Unattended)?,
        gated: guards::count(rules, Guard::Gated)?,
        share,
    })
}

/// Returns the group of a cap at the address `to`.
#[must_use]
pub fn at(to: &Seat) -> Vec<Grouped> {
    vec![Grouped::Party(Party::Seat(to.clone()))]
}

/// Returns the group of `principal`'s share of a cap at the address `to`.
#[must_use]
pub fn mine(to: &Seat, principal: &Principal) -> Vec<Grouped> {
    vec![
        Grouped::Party(Party::Seat(to.clone())),
        Grouped::Principal(principal.clone()),
    ]
}

/// The counts a send's tasks are placed by at one address: its unattended and its gated tasks,
/// and the principal's own of each, with what the send's tasks before add.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    /// Its unattended tasks.
    unattended: i64,
    /// The principal's unattended tasks.
    mine: i64,
    /// Its gated tasks.
    gated: i64,
    /// The principal's gated tasks.
    gated_mine: i64,
}

/// Returns the key of each count `lines` read at the address `to` for `principal` at `now`: none
/// where there is no cap of unattended tasks, which alone gates a task; else its count, and the
/// count of gated tasks where that cap has a line, each with the principal's own where there is a
/// share, in [`Held`]'s order.
fn keys(
    lines: &Lines,
    principal: &Principal,
    to: &Seat,
    now: Time,
) -> Vec<(Measure, Vec<Grouped>, Time)> {
    if lines.unattended.is_none() {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for (guard, held) in [
        (Guard::Unattended, true),
        (Guard::Gated, lines.gated.is_some()),
    ] {
        if !held {
            continue;
        }
        keys.push((guards::measure(guard), at(to), now));
        if lines.share.is_some() {
            keys.push((guards::measure(guard), mine(to, principal), now));
        }
    }
    keys
}

/// Names the count of each cap in force, and of the share, at each address of `addresses` for
/// `principal` at `now`: every read a send's tasks are placed by.
pub fn reads(
    lines: &Lines,
    principal: &Principal,
    addresses: &[Seat],
    now: Time,
    round: &mut Round<'_>,
) {
    for to in addresses {
        for key in keys(lines, principal, to, now) {
            round.read::<kind::Measure>(key);
        }
    }
}

/// Returns where each task a send by `principal` opens at `now` is placed, its addresses in order,
/// one for each task (§6.7): none where it starts, or the line past which it is gated; or the line
/// past which the send is refused whole. Each is counted with those before it. Every count is read
/// before any is compared.
///
/// # Errors
///
/// [`Stop::Ask`] where a count it rests on is not known; [`Stop::Fault`] for a count below 0.
pub fn placed(
    lines: &Lines,
    principal: &Principal,
    tasks: &[&Seat],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Result<Vec<Option<Past>>, Past>, Stop> {
    let Some(cap) = lines.unattended else {
        return Ok(Ok(vec![None; tasks.len()]));
    };
    let mut held: BTreeMap<&Seat, Held> = BTreeMap::new();
    let mut known = true;
    for to in tasks {
        if held.contains_key(to) {
            continue;
        }
        let found: Vec<Option<i64>> = keys(lines, principal, to, now)
            .into_iter()
            .map(|key| round.read::<kind::Measure>(key).copied())
            .collect();
        known &= found.iter().all(Option::is_some);
        let mut counts = found.into_iter().map(Option::unwrap_or_default);
        let mut next = |read: bool| if read { counts.next().unwrap_or(0) } else { 0 };
        let share = lines.share.is_some();
        let unattended = next(true);
        let mine = next(share);
        let gated = next(lines.gated.is_some());
        let gated_mine = next(lines.gated.is_some() && share);
        held.insert(
            to,
            Held {
                unattended,
                mine,
                gated,
                gated_mine,
            },
        );
    }
    if !known {
        return Err(Stop::Ask);
    }
    let mut placed = Vec::with_capacity(tasks.len());
    for to in tasks {
        let at = held.entry(to).or_default();
        let gate = past(at.unattended, at.mine, cap, lines.share)?;
        let Some(why) = gate else {
            at.unattended += 1;
            at.mine += 1;
            placed.push(None);
            continue;
        };
        if let Some(gated) = lines.gated
            && let Some(refused) = past(at.gated, at.gated_mine, gated, lines.share)?
        {
            return Ok(Err(refused));
        }
        at.gated += 1;
        at.gated_mine += 1;
        placed.push(Some(why));
    }
    Ok(Ok(placed))
}

/// Returns whether a task gated at an address that has `all` unattended tasks, `mine` of them its
/// principal's where it has one, starts under `lines` (§6.7; §8.2, step 7): where starting it
/// brings neither the address past the cap of unattended tasks nor its principal past its share of
/// it, compared as a send's task is; always where that cap has no line.
///
/// # Errors
///
/// [`Stop::Fault`] for a count below 0.
pub fn room(lines: &Lines, all: i64, mine: Option<i64>) -> Result<bool, Stop> {
    let Some(cap) = lines.unattended else {
        return Ok(true);
    };
    let share = mine.and(lines.share);
    Ok(past(all, mine.unwrap_or_default(), cap, share)?.is_none())
}

/// Returns the line one more task is past where an address has `all` of a cap's tasks and the
/// principal `mine` of them, under the cap `cap` and `share` of it: the cap, where `all` with the
/// task is more than it; else the share, where `mine` with the task is more than the share of the
/// cap, compared exactly; else none (§6.2: a count is past a line when it is more than its number,
/// the act counted with itself).
///
/// # Errors
///
/// [`Stop::Fault`] for a count below 0.
fn past(all: i64, mine: i64, cap: u32, share: Option<Share>) -> Result<Option<Past>, Stop> {
    let with = |count: i64| {
        u64::try_from(count)
            .map(|count| count.saturating_add(1))
            .map_err(|_| Stop::Fault(Fault("a count of open tasks below 0")))
    };
    if with(all)? > u64::from(cap) {
        return Ok(Some(Past::Cap));
    }
    let Some(share) = share else {
        return Ok(None);
    };
    Ok(share
        .passed_by(with(mine)?, u64::from(cap))
        .then_some(Past::Share))
}
