// SPDX-License-Identifier: Apache-2.0
//! The guards on messages that count what is said (§6.7, §8.1): the rate and the burst, which
//! count the messages one principal says, and the limit for a pair, which counts the exchanges
//! between the seat an act is made as and the party it is sent to, in either direction.
//!
//! Each is a measure over a window (§1.4), one for each guard, named for it. An act that leaves a
//! message appends what it says to each group it counts in when it is admitted, gated or not,
//! whatever lines are in force, so that a line set later counts what was said before it. An act
//! is past a line where what the line's window holds, with what the act would add, is more than
//! the line's count. An answer counts against none of them, and a gated act's pass adds nothing
//! (§5).

use alloc::vec;
use alloc::vec::Vec;

use crate::ledger::measure;
use crate::rules::guards::{self, Guard};
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Appended, Grouped, Time, Window};
use crate::shape::machine::Values;
use crate::shape::parties::{Party, Principal};
use crate::shape::rules::{Bound, Clause};
use crate::shape::seats::Seat;

/// A message as the guards on messages count it (§6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent<'a> {
    /// The principal that says it, whom the rate and the burst count.
    pub principal: &'a Principal,
    /// The seat it is said as, never a capacity it names: one party of each pair it counts in.
    pub from: &'a Seat,
    /// Each party it is sent to, once: the other party of each pair it counts in.
    pub to: &'a [Seat],
    /// How many times the rate and the burst count it: once for each party it reaches, so each
    /// address of a selection, each copy, and each member of an ask's expected set; none for a
    /// plan's send read again at its pass, which counted at its making and reaches no party anew,
    /// and so counts in no pair either (§5).
    pub reach: u32,
}

/// What a guard on messages groups the messages it counts by (§6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// The principal that says a message, counted once for each party it reaches.
    Principal,
    /// The seat it is said as and each party it is sent to, counted once.
    Pair,
}

/// Returns the code of the refusal of a message past `guard` and what it groups by, or none for a
/// guard that counts no message (§6.7, §8.1).
const fn counts(guard: Guard) -> Option<(&'static str, By)> {
    match guard {
        Guard::Rate => Some(("rate", By::Principal)),
        Guard::Burst => Some(("burst", By::Principal)),
        Guard::Pair => Some(("pair", By::Pair)),
        Guard::Hops
        | Guard::Repeats
        | Guard::Unattended
        | Guard::Gated
        | Guard::Share
        | Guard::Selections
        | Guard::Showings
        | Guard::Releases
        | Guard::Turns
        | Guard::Unfetched
        | Guard::Wakes
        | Guard::Fold
        | Guard::WakesShare
        | Guard::SpendOnWakes => None,
    }
}

/// Returns the code of the refusal of a message past `guard`, or none for a guard that counts no
/// message (§6.7, §8.1).
#[must_use]
pub const fn code(guard: Guard) -> Option<&'static str> {
    match counts(guard) {
        Some((code, _)) => Some(code),
        None => None,
    }
}

/// Returns what a refusal of `sent` says where it is past the line of `guard` in force among
/// `rules` at `now`, and none where it is not: for the rate and the burst, it is where what its
/// principal said in the line's window, with its reach, is more than the line's count; for the
/// limit for a pair, where what was exchanged in the line's window between the seat it is said as
/// and any party it is sent to, with it once, is (§6.7). It is past none where the guard has no
/// line. Every sum it rests on is read before any is compared, so a selection asks for each of its
/// pairs in one round.
///
/// It says the line, and, for the rate and the burst, from when that guard would admit `sent`:
/// once the window holds little enough, nothing more being said. Another guard may still refuse it
/// then. Their group holds its own principal's messages alone, which its author may read (§8.1). A
/// pair's refusal says no such second: its count holds a gated send to the author's seat by the
/// party it names from when it is admitted, which the author may not read while it waits (§6.7,
/// §8.3), and the second its window frees would tell when that party made it.
///
/// # Errors
///
/// As `guards::line` for the guard's line; [`Stop::Fault`] for a guard that counts no message, and
/// for a line of another shape than a count in a window; [`Stop::Ask`] where a sum it rests on is
/// not known.
pub fn past(
    sent: &Sent<'_>,
    guard: Guard,
    rules: &[Clause],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Values>, Stop> {
    let Some((count, window)) = per_window(rules, guard)? else {
        return Ok(None);
    };
    let groups = groups(sent, guard)?;
    let mut held = Vec::with_capacity(groups.len());
    for (group, adds) in groups {
        let measure = guards::measure(guard);
        let found = round.read::<kind::Sum>((measure, group, Window::Rolling(window), now));
        held.push((found, i64::from(count) - i64::from(adds)));
    }
    let mut past: Option<Option<Time>> = None;
    for (found, most) in held {
        let amounts = found.ok_or(Stop::Ask)?;
        if measure::summed(amounts) > most {
            past = Some(match counts(guard) {
                Some((_, By::Principal)) => measure::frees(amounts, window, most),
                Some((_, By::Pair)) | None => None,
            });
        }
    }
    Ok(past.map(|until| Values::Past {
        line: Bound::PerWindow { count, window },
        until,
    }))
}

/// Returns what `sent` appends to the guards on messages when its act is admitted, gated or not
/// (§6.7): its reach to its principal's group of the rate and of the burst, and one to its pair
/// with each party it is sent to.
#[must_use]
pub fn counted(sent: &Sent<'_>) -> Vec<Appended> {
    let reach = i64::from(sent.reach);
    let mut appended = vec![
        Appended {
            measure: guards::measure(Guard::Rate),
            group: by(sent.principal),
            amount: reach,
        },
        Appended {
            measure: guards::measure(Guard::Burst),
            group: by(sent.principal),
            amount: reach,
        },
    ];
    appended.extend(sent.to.iter().map(|to| Appended {
        measure: guards::measure(Guard::Pair),
        group: pair(sent.from, to),
        amount: 1,
    }));
    appended
}

/// Returns each group `sent` counts in under `guard`, with what it adds there.
///
/// # Errors
///
/// [`Stop::Fault`] for a guard that counts no message.
fn groups(sent: &Sent<'_>, guard: Guard) -> Result<Vec<(Vec<Grouped>, u32)>, Stop> {
    match counts(guard) {
        Some((_, By::Principal)) => Ok(vec![(by(sent.principal), sent.reach)]),
        Some((_, By::Pair)) => {
            let each = u32::from(sent.reach > 0);
            Ok(sent
                .to
                .iter()
                .map(|to| (pair(sent.from, to), each))
                .collect())
        }
        None => Err(Stop::Fault(Fault("a guard that counts no message"))),
    }
}

/// Returns the line of `guard` in force among `rules`, as a count and its window; none where it has
/// no line.
///
/// # Errors
///
/// As `guards::line`, and [`Stop::Fault`] for a bound that is no count in a window.
fn per_window(rules: &[Clause], guard: Guard) -> Result<Option<(u32, Time)>, Stop> {
    match guards::line(rules, guard)?.map(|line| &line.bound) {
        None => Ok(None),
        Some(Bound::PerWindow { count, window }) => Ok(Some((*count, *window))),
        Some(Bound::Count(_) | Bound::Length(_) | Bound::Share(_)) => Err(Stop::Fault(Fault(
            "a guard's line of another shape than its own",
        ))),
    }
}

/// Returns the group the rate and the burst count a principal's messages in (§6.7).
fn by(principal: &Principal) -> Vec<Grouped> {
    vec![Grouped::Principal(principal.clone())]
}

/// Returns the group the limit for a pair counts the exchanges between two seats in, the same in
/// either direction (§6.7): the two in their order, or the one where both are the same seat.
fn pair(from: &Seat, to: &Seat) -> Vec<Grouped> {
    let seat = |seat: &Seat| Grouped::Party(Party::Seat(seat.clone()));
    match from.cmp(to) {
        core::cmp::Ordering::Equal => vec![seat(from)],
        core::cmp::Ordering::Less => vec![seat(from), seat(to)],
        core::cmp::Ordering::Greater => vec![seat(to), seat(from)],
    }
}
