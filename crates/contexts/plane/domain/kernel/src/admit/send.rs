// SPDX-License-Identifier: Apache-2.0
//! A `send`, to one seat or to a selection (§4.2, §4.7, §8.1): its checks in §8.1's order, the
//! seat it is made as, what falls due on its author's chain, its lookups, its shape, its parent and
//! turn, the guards, its budget, its wake, and the work it is under the binding it names (§3.2);
//! and what it opens, a task for each copy at its address or at each address of its selection
//! and, under a line, their set (`opens`). A send about a fact is first decided by `joined`, which
//! says whether it joins a task, and opens none, or opens its own.
//!
//! A send to a selection meets each check once for each address, in the order its seats are
//! stated, and the first address that refuses refuses it whole. It states no capacity, is about no
//! fact and is gated by no rule, which the reference model's send to a selection takes none of:
//! each stops it as not built.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{missed, refused};
use crate::admit::nearest::nearest;
use crate::admit::send::opens::{MESSAGE, SET, TASK};
use crate::ledger::meter;
use crate::parties::acting::{self, Attending};
use crate::parties::capacity::{self, InCapacity};
use crate::rules::guards::{self, Guard};
use crate::rules::messages::{self, Sent};
use crate::rules::unit;
use crate::rules::{caps, gate};
use crate::saying::send::{self as said, Addressed, Send};
use crate::saying::{copies, selection};
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Grouped, Id, Measure, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::rules::{Clause, Scope};
use crate::shape::seats::{Hold, Holder, Seat};
use crate::shape::task::Task;

pub mod approval;
pub mod ask;
mod doors;
mod gated;
mod joined;
mod lent;
pub(crate) mod opens;
mod pass;
pub(crate) mod sight;
mod under;

/// Names every read the send needs once its id is looked up: the chain at the seat it is made
/// as, in the capacity it names, the roles of that seat and of each address, the rules that may
/// match, the unit it is counted as, its group of the repeats guard at each address, each meter its budget names that is not
/// built in, the holds of each address, the revision and the ids it makes; then, from those
/// answers, the turn its registration has open at the seat, what its capacity needs, the door of
/// each registration at each address, and what `ahead` names; and, for a send about a fact to one
/// seat, what `joined` needs, and the count of tasks gated at the seat it is made as, which a join
/// made as a task's address may free a place at (`rules::room`).
pub fn reads(made: &Made, send: &Send, principal: &Principal, now: Time, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    if let (Some(about), Addressed::Seat(_)) = (&send.about, &send.to) {
        joined::reads(made, about, principal, round);
        crate::rules::room::reads(seat, now, round);
    }
    let chain = round.read::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()));
    let held = round.read::<kind::Role>(seat.role.clone());
    let attended = round.read::<kind::Holders>(seat.clone());
    if let (Some(chain), Some(Some(held)), Some(attended)) = (chain, held, attended) {
        due::registrations(principal, seat, chain.as_ref(), attended, held, round);
    }
    let opens = roles(send, round);
    let rules = round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    let unit = unit::read(made, principal, round);
    if opens {
        opened(send, rules, round);
    }
    gated::reads(rules, round);
    if let (Some(Ok(lines)), Some(unit)) = (rules.map(|rules| caps::lines(rules)), unit) {
        caps::reads(&lines, &unit, apart(&send.to, rules), now, round);
    }
    for to in apart(&send.to, rules) {
        round.read::<kind::Measure>(repeats(seat, to, send, now));
    }
    for (named, _) in send
        .budget
        .iter()
        .filter(|(named, _)| !meter::built_in(named))
    {
        round.read::<kind::Meter>(named.clone());
    }
    let holders: Vec<_> = apart(&send.to, rules)
        .iter()
        .map(|to| (to, round.read::<kind::Holders>(to.clone())))
        .collect();
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    if let Some(Some(chain)) = chain {
        let made_under = attended
            .and_then(|attended| acting::made_as(principal, seat, Some(chain), attended).ok())
            .flatten()
            .map_or(&chain.registration, |acting| acting.registration());
        round.read::<kind::OpenTurn>((made_under.id.clone(), seat.clone()));
        lent::lent(made, seat, chain, round);
    }
    for (to, holders) in holders {
        if let Some(holders) = holders {
            doors::reads(to, holders, round);
        }
    }
}

/// Returns the addresses whose own reads a send names in its first half: its one seat, or each
/// seat of a selection that names none twice and is not past the line on its size among `rules`;
/// none of a selection that is refused, or stops, before any address's own check (§4.7, §8.1).
/// While the rules are not known, a selection that names no seat twice, of no more seats than the
/// grammar's line on its size ([`guards::READ_AHEAD`]), names every seat, so that the round that
/// names the rules names the addresses' own reads beside them: waiting for the rules would add a
/// round to every send to a selection. A larger one waits for them, so that reading ahead costs
/// at most that many reads, for a selection an owner's narrower line refuses.
fn apart<'s>(to: &'s Addressed, rules: Option<&Vec<Clause>>) -> &'s [Seat] {
    match to {
        Addressed::Seat(seat) => core::slice::from_ref(seat),
        Addressed::Selection(seats) if selection::repeated(seats) => &[],
        Addressed::Selection(seats) => match rules.map(|rules| guards::selections(rules)) {
            None if seats.len() > guards::READ_AHEAD => &[],
            None | Some(Ok(None)) => seats,
            Some(Ok(Some(line))) if !guards::past_selections(seats.len(), line) => seats,
            Some(Ok(Some(_)) | Err(_)) => &[],
        },
    }
}

/// Names the read of each role whom a send is to, and every role's name where one is not
/// declared; returns whether each is declared and lets the send open its tasks, its copies within
/// the places of its address.
fn roles(send: &Send, round: &mut Round<'_>) -> bool {
    let mut opens = true;
    for to in said::addresses(&send.to) {
        match round.read::<kind::Role>(to.role.clone()) {
            Some(None) => {
                round.read::<kind::Roles>(());
                opens = false;
            }
            Some(Some(addressed)) => {
                opens &= !copies::more_than_places(send.copies, addressed.places);
            }
            None => opens = false,
        }
    }
    opens
}

/// Names, for a send whose roles let it open its tasks, where its shape names an address under
/// `rules`, the id of each task past the first, the id of its set where it states a line, and a
/// selection's digest.
fn opened(send: &Send, rules: Option<&Vec<Clause>>, round: &mut Round<'_>) {
    if apart(&send.to, rules).is_empty() {
        return;
    }
    for n in 2..=said::tasks(send) {
        round.read::<kind::Made>((Name(TASK.into()), n));
    }
    if send.set.is_some() {
        round.read::<kind::Made>((Name(SET.into()), 1));
    }
    match &send.to {
        Addressed::Seat(_) => {}
        Addressed::Selection(seats) => {
            round.read::<kind::Digest>(seats.clone());
        }
    }
}

/// Makes the send's checks and returns its verdict: the seat it is made as, attended (§2, step
/// 3); what falls due on its author's chain, recorded first and carried whatever follows, an
/// author whose registration ended on the way refused `not_holder` (step 4); each address's role
/// (§3.1); the capacity it names, a live hold of its seat, or refused with the nearest of those it
/// holds (§2; step 5); its shape, a selection's repeated seats and then its size, its copies
/// against the places of its address, then its line (§4.7); its parent and turn by §10's table,
/// and the hold of its parent where it states a budget; the guards in force, of which repeats
/// refuses a message said again to an address while the first is unattended there, a message
/// counting once whatever its copies, and the caps on open tasks gate a task or refuse the send
/// whole (§6.7); what its budget draws, for every task, from the nearest budget at or above its
/// parent (§1.5); and no wake owed at any address (§8.4, rule 7). Each of its tasks is stamped with
/// its depth and its nearest budgets, and each that a cap gates waits there. Admitted in the
/// capacity of a binding, it is work under it, which its verdict keeps (§3.2). A send about a fact
/// is first decided by `joined`, and goes on here only where it opens a task of its own.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] at each check of
/// §8.1 that a send meets and that is not built here, and for a send to a selection in a capacity
/// it names or about a fact.
pub fn checks(
    made: &Made,
    send: &Send,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    unbuilt(made, send)?;
    let sight = match (&send.about, &send.to) {
        (Some(about), Addressed::Seat(to)) => {
            match joined::checks(made, send, to, about, principal, now, round)? {
                joined::Decided::Verdict(decided) => return Ok(*decided),
                joined::Decided::Opens(fallen) => Some(fallen),
            }
        }
        (Some(_) | None, Addressed::Seat(_) | Addressed::Selection(_)) => None,
    };
    let Some(seat) = made.seat.as_ref() else {
        return Ok(refused("not_holder", None));
    };
    let found =
        round.need::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()))?;
    let holders = round.need::<kind::Holders>(seat.clone())?;
    let Some(acting) = acting::made_as(principal, seat, found.as_ref(), holders)? else {
        return Ok(refused("not_holder", None));
    };
    let lent = capacity::held(&acting, made.capacity.as_ref())?;
    let fallen = match sight {
        Some(fallen) => fallen,
        None => lent::due(&acting, lent.as_ref(), now, round)?,
    };
    let Some(acting) = acting.standing(|id| fallen.ended(id)) else {
        return Ok(fallen.carried(refused("not_holder", None)));
    };
    let lent = lent.filter(|lent| match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat: _,
        } => !fallen.ended(&binding.id),
        InCapacity::Alone => true,
    });
    let decided = decided(made, send, &acting, lent, &fallen, now, round)?;
    Ok(fallen.carried(decided))
}

/// Stops a send to a selection that names a capacity, or that is about a fact, as not built: the
/// reference model's send to a selection takes neither (§4.7).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for each.
fn unbuilt(made: &Made, send: &Send) -> Result<(), Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    match (&send.to, &made.capacity, &send.about) {
        (Addressed::Selection(_), Some(_), _) => {
            not_built("a send to a selection in a capacity it names (§4.7)")
        }
        (Addressed::Selection(_), None, Some(_)) => {
            not_built("a send to a selection about a fact (§4.7)")
        }
        (Addressed::Selection(_), None, None) | (Addressed::Seat(_), _, _) => Ok(()),
    }
}

/// Makes the send's checks after what fell due on its chain, and returns its verdict: the rest of
/// [`checks`], a capacity whose binding ended on the way being no live hold (`capacity_ended`). Its
/// entry takes the place after what fell due: the ends of its author's other registrations, where
/// one survives, and what sight of the fact it is about brought up to date (`joined`).
///
/// # Errors
///
/// As [`checks`].
fn decided(
    made: &Made,
    send: &Send,
    acting: &Attending<'_>,
    lent: Option<InCapacity<'_>>,
    fallen: &due::Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let seat = acting.seat();
    if let Some(refusal) = undeclared(send, round)? {
        return Ok(refusal);
    }
    let Some(lent) = lent else {
        return lent::not_held(made, seat, fallen, round);
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    if let Some(refusal) = opens::shaped(send, rules, round)? {
        return Ok(refusal);
    }
    let parent = match under::parent(send, acting, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(refusal),
    };
    let counting = Sent {
        unit: unit::need(made, acting.principal(), round)?,
        from: seat,
        to: said::addresses(&send.to),
        reach: said::tasks(send),
    };
    if let Some(refusal) = guarded(&counting, send, parent, rules, now, round)? {
        return Ok(refusal);
    }
    let tasks = opens::seats(send);
    let placed = match caps::placed(&caps::lines(rules)?, &counting.unit, &tasks, now, round)? {
        Ok(placed) => placed,
        Err(past) => return Ok(refused(past.code(), Some(caps::RULE))),
    };
    let (given, drawn) = match under::drawn(send, parent, round)? {
        Ok(drawn) => drawn,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(waits) = gate::waits(rules).map_err(Stop::NotBuilt)? {
        let to = match &send.to {
            Addressed::Seat(to) => to,
            Addressed::Selection(_) => {
                return not_built(
                    "a gated send to a selection, whose pass opens a task at each seat",
                );
            }
        };
        if send.about.is_some() {
            return not_built("a gated send about a fact, whose pass opens a task about it");
        }
        if send.copies != 1 {
            return not_built("a gated send of several copies, whose pass opens a task for each");
        }
        let author = acting.author(&lent);
        let gating = gated::Gating {
            to,
            author,
            unit: counting.unit,
            waits,
            parent,
            given,
            drawn,
        };
        let at = fallen.after(*round.need::<kind::Revision>(())?);
        let mut verdict = gated::admitted_gated(made, send, gating, (at, now), round)?;
        verdict.measures = messages::counted(&counting);
        return Ok(verdict);
    }
    let served = doors::served(said::addresses(&send.to), now, round)?;
    let author = acting.author(&lent);
    let at = fallen.after(*round.need::<kind::Revision>(())?);
    let under = (parent, given, drawn);
    let by = (seat, author, counting.unit);
    let verdict = opens::opened(made, send, by, under, &placed, (at, now), round)?;
    let mut verdict = doors::handed(verdict, &served, now);
    verdict.measures = messages::counted(&counting);
    verdict.worked = lent::worked(&lent, now, round)?;
    Ok(verdict)
}

/// Returns the refusal of a send, said as `counting`, under `parent` by the guards in force among
/// `rules`, in admission's order (§6.7, §8.1): `hops` where the task it would open is past the
/// line, then `repeat`, then the rate, the burst and the limit for a pair; none where it meets
/// none of them.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a rule that may match it and for a guard with a line that is not built;
/// as `guards::line` for a guard's line; [`Stop::Ask`] where a count or a sum it rests on is not
/// known.
fn guarded(
    counting: &Sent<'_>,
    send: &Send,
    parent: Option<&Task>,
    rules: &[Clause],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = guards::not_built(guard) {
            return Err(Stop::NotBuilt(why));
        }
        if guard == Guard::Hops
            && let Some(refusal) = hops(rules, parent)?
        {
            return Ok(Some(refusal));
        }
        if guard == Guard::Repeats && repeated(counting.from, send, now, round)? {
            return Ok(Some(refused("repeat", Some(Guard::Repeats.name()))));
        }
        if let Some(refusal) = on_messages(counting, guard, rules, now, round)? {
            return Ok(Some(refusal));
        }
    }
    Ok(None)
}

/// Returns the refusal of a message, said as `counting`, past `guard` among `rules` at `now`, where
/// `guard` is one of the guards on messages that count what is said: `rate`, `burst` or `pair`,
/// under the guard by its name (§6.7, §8.1); none where it is not past it, and for any other guard.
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
        .then(|| refused(code, Some(guard.name()))))
}

/// Returns the refusal `hops`, under the guard `hops`, of a send or an ask whose task, opened under
/// `parent`, is past the line on hops among `rules` (§6.7, §10); none where it is not, or where hops
/// has no line.
///
/// # Errors
///
/// As `guards::line` for the line on hops.
fn hops(rules: &[Clause], parent: Option<&Task>) -> Result<Option<Verdict>, Stop> {
    Ok(guards::hops(rules)?
        .is_some_and(|line| guards::past_hops(parent, line))
        .then(|| refused("hops", Some(Guard::Hops.name()))))
}

/// Returns the refusal of a send to an address whose role is not declared, with the nearest
/// declared roles, at the first such address in the order stated (§3.1, §8.1); none where each is.
///
/// # Errors
///
/// [`Stop::Ask`] where a role, or every role's name, is not known.
fn undeclared(send: &Send, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    for to in said::addresses(&send.to) {
        if round.need::<kind::Role>(to.role.clone())?.is_none() {
            let roles = round.need::<kind::Roles>(())?;
            return Ok(Some(missed("undeclared", nearest(&to.role, roles))));
        }
    }
    Ok(None)
}

/// Returns whether the send is past the repeats guard at any of its addresses: the same message,
/// from the seat it is made as to that address, still unattended there (§6.7).
///
/// # Errors
///
/// [`Stop::Ask`] where a count it rests on is not known.
fn repeated(seat: &Seat, send: &Send, now: Time, round: &mut Round<'_>) -> Result<bool, Stop> {
    for to in said::addresses(&send.to) {
        if guards::past(*round.need::<kind::Measure>(repeats(seat, to, send, now))?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The key of the send's group of the repeats guard at the address `to`, at `now`: what it says,
/// about what (§6.7).
fn repeats(seat: &Seat, to: &Seat, send: &Send, now: Time) -> (Measure, Vec<Grouped>, Time) {
    (
        guards::repeats(),
        guards::group(seat, to, &send.content, send.about.as_ref()),
        now,
    )
}

/// Returns the id of a live registration among the holds of an address.
fn registration(hold: &Hold) -> Option<&Id> {
    match hold {
        Hold::Live(live) => match live.holder {
            Holder::Principal(_) => Some(&live.id),
            Holder::Seat(_) => None,
        },
        Hold::Ended(_) => None,
    }
}
