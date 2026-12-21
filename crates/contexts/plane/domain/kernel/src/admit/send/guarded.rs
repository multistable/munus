// SPDX-License-Identifier: Apache-2.0
//! The guards a send meets in admission's order (§6.7, §8.1): `hops`, then `repeats`, at each of its
//! addresses, then the rate, the burst and the limit for a pair, which count what is said; and at a
//! plan's pass the same but `hops`, repeats leaving the plan out (§5).

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::admit::entry::{refusal, refused};
use crate::rules::guards::{self, Guard};
use crate::rules::messages::{self, Sent};
use crate::saying::send::{self as said, Send, Topic};
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Grouped, Id, Measure, Time};
use crate::shape::machine::Values;
use crate::shape::rules::Clause;
use crate::shape::seats::Seat;
use crate::shape::task::Task;

/// What the guards a send meets read beside what it says (§5, §6.7): at its admission, or a plan's
/// making, the parent its turn gives it, which `hops` reads; at a plan's pass, the id the plane made
/// for the plan's gated act, which the repeats guard leaves out, `hops` having been read at its
/// making with the parent it fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading<'a> {
    /// At its admission, under the parent its turn gives it, where it gives one.
    Made(Option<&'a Task>),
    /// At a plan's pass.
    Passing(&'a Id),
}

/// Returns the refusal of a send, said as `counting`, read as `reading` by the guards in force
/// among `rules`, in admission's order (§6.7, §8.1): `hops` where the task it would open is past
/// the line, then `repeat`, then the rate, the burst and the limit for a pair; none where it meets
/// none of them.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a rule that may match it and for a guard with a line that is not built;
/// as `guards::line` for a guard's line; [`Stop::Ask`] where a count or a sum it rests on is not
/// known.
pub fn guarded(
    counting: &Sent<'_>,
    send: &Send,
    reading: Reading<'_>,
    rules: &[Clause],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = guards::not_built(guard) {
            return Err(Stop::NotBuilt(why));
        }
        if guard == Guard::Hops
            && let Reading::Made(parent) = reading
            && let Some(refusal) = hops(rules, parent)?
        {
            return Ok(Some(refusal));
        }
        if guard == Guard::Repeats
            && let Some(values) = repeated(counting.from, send, reading, now, round)?
        {
            return Ok(Some(refusal("repeat", Some(Guard::Repeats.name()), values)));
        }
        if let Some(refusal) = on_messages(counting, guard, rules, now, round)? {
            return Ok(Some(refusal));
        }
    }
    Ok(None)
}

/// Returns the refusal of a message, said as `counting`, past `guard` among `rules` at `now`, where
/// `guard` is one of the guards on messages that count what is said: `rate`, `burst` or `pair`,
/// under the guard by its name (§6.7, §8.1), with the line it is past and from when the guard admits
/// it; none where it is not past it, and for any other guard.
///
/// # Errors
///
/// As `messages::past`.
pub(crate) fn on_messages(
    counting: &Sent<'_>,
    guard: Guard,
    rules: &[Clause],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    let Some(code) = messages::code(guard) else {
        return Ok(None);
    };
    Ok(messages::past(counting, guard, rules, now, round)?
        .map(|values| refusal(code, Some(guard.name()), values)))
}

/// Returns the refusal `hops`, under the guard `hops`, of a send or an ask whose task, opened under
/// `parent`, is past the line on hops among `rules` (§6.7, §10); none where it is not, or where hops
/// has no line.
///
/// # Errors
///
/// As `guards::line` for the line on hops.
pub fn hops(rules: &[Clause], parent: Option<&Task>) -> Result<Option<Verdict>, Stop> {
    Ok(guards::hops(rules)?
        .is_some_and(|line| guards::past_hops(parent, line))
        .then(|| refused("hops", Some(Guard::Hops.name()))))
}

/// Returns what a send past the repeats guard names, where it is past it at any of its addresses:
/// the same message, from the seat it is made as to that address, still unattended there (§6.7);
/// at a plan's pass, the plan itself left out (§5). It names the first such address in the order
/// stated, and how many of its addresses are past it, each count one the send's reads name; none
/// where none is.
///
/// # Errors
///
/// [`Stop::Ask`] where a count it rests on is not known.
fn repeated(
    seat: &Seat,
    send: &Send,
    reading: Reading<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Values>, Stop> {
    let mut first = None;
    let mut count: u32 = 0;
    for to in said::addresses(&send.to) {
        let counted = match reading {
            Reading::Made(_) => *round.need::<kind::Measure>(repeats(seat, to, send, now))?,
            Reading::Passing(gated) => {
                *round.need::<kind::Without>(without(seat, to, send, now, gated))?
            }
        };
        if guards::past(counted) {
            first.get_or_insert(to);
            count = count.saturating_add(1);
        }
    }
    Ok(first.map(|address| Values::Unattended {
        address: Box::new(address.clone()),
        count,
    }))
}

/// The key of the send's group of the repeats guard at the address `to`, at `now`: what it says,
/// about what (§6.7); a plan's about nothing, since what it is about is decided at its pass (§5).
pub fn repeats(seat: &Seat, to: &Seat, send: &Send, now: Time) -> (Measure, Vec<Grouped>, Time) {
    let about = if send.plan {
        None
    } else {
        send.about.as_ref().map(Topic::id)
    };
    (
        guards::repeats(),
        guards::group(seat, to, &send.content, about),
        now,
    )
}

/// The key of that group at a plan's pass, with the plan's gated act `gated` left out (§5, §6.7).
pub fn without(
    seat: &Seat,
    to: &Seat,
    send: &Send,
    now: Time,
    gated: &Id,
) -> (Measure, Vec<Grouped>, Time, Id) {
    let (measure, group, now) = repeats(seat, to, send, now);
    (measure, group, now, gated.clone())
}
