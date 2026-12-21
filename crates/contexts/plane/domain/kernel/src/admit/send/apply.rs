// SPDX-License-Identifier: Apache-2.0
//! An `apply` of a plan (§5; §8.1): its author's own word on a plan's digest, which is the plan's
//! pass. Its checks in order, the seat before any lookup (§8.1, "Which refusal"): the seat it is
//! made as, which it names, or refused `not_holder`, recording nothing, and again after what fell
//! due on its author's own chain (`not_holder`, which leaves the plan waiting); the hold it says it
//! is made under, judged among the registrations that survive as a send's is (`not_holder`,
//! `superseded`, with what fell due; §3.3, rule 3), which leaves the plan waiting; then the plan that
//! seat last made under that digest, made by its own principal, or refused `plan_digest`, with
//! what fell due on its author's chain; then how the plan stands: one that passed, ended, or
//! whose expiry has come is refused `plan_ended`, with how it stopped waiting. An expiry come is
//! recorded by the courier alone, never on an apply's way, since a gated act is no fact of its
//! author's own.
//!
//! Then the pass: the plan read again as the selection it holds, under the turn and the parent its
//! making fixed, which are not read again; the lookups of its addresses, its shape, the repeats
//! guard with the plan itself left out, the rate, the burst and the limit for a pair read again and
//! counting nothing, and the caps on open tasks, as a send's (`send`, `opens`, `guarded`). A check
//! that fails there ends the plan with its code: the plane's `end` is all the apply records, its
//! author told, recorded under the apply's key so that its retry finds it (§8.1, step 2). A wake
//! owed at an address, which a card there says arrivals wake, is not built, as for a direct send to
//! the selection: it stops the apply before anything opens, the plan still waiting. Else the
//! apply's own entry is its author's `send` of what the plan holds, stating the plan, opening its
//! message and a task at each address, and the plan has passed. An apply in a capacity it names is
//! not built.

use alloc::vec::Vec;

use crate::acts::{Key, Made, Stated, recorded_for};
use crate::admit::due::{self, Fallen};
use crate::admit::entry::{admitted, by_seat, refusal, refused};
use crate::admit::send::guarded::{self, Reading};
use crate::admit::send::opens::{self, MESSAGE, TASK};
use crate::admit::send::{doors, looked_up, pass, undeclared, wake};
use crate::admit::task::Order;
use crate::parties::acting;
use crate::rules::caps;
use crate::rules::messages::Sent;
use crate::saying::send::{self as said, Send};
use crate::shape::act::{Act, Ending, Gated, Opens, Plan, Waiting};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Digest, Fact, Id, Name, Time};
use crate::shape::machine::{Refusal, Values};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;
use crate::shape::seats::{Live, Seat};
use crate::time::{expiry, gated};

/// The code of an apply of a digest that names no plan of its author's own as that seat (§5).
const UNPLANNED: &str = "plan_digest";

/// Names every read an apply of `digest` needs: the chain at the seat it is made as, with what
/// falls due on its author's registrations, the revision and the plan; then, where that plan still
/// waits, what its pass reads.
pub fn reads(
    made: &Made,
    digest: &Digest,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) {
    let Some(seat) = &made.seat else {
        return;
    };
    due::chained(made, principal, round);
    round.read::<kind::Revision>(());
    if let Some(Some(Gated::Waiting(waiting))) =
        round.read::<kind::Plan>((seat.clone(), digest.clone()))
        && let Opens::Plan(plan) = &waiting.opens
    {
        passing(
            made,
            seat,
            &gated::planned(plan),
            &waiting.id,
            principal,
            now,
            round,
        );
    }
}

/// Names what the pass of a plan, the send `send` made as `seat`, reads beyond the apply's own
/// reads: what `looked_up` names of its addresses, the caps at each, the repeats guard's count at
/// each with the plan's gated act, `id`, left out, the ids its send makes, and the door and the
/// card of each registration at each address.
fn passing(
    made: &Made,
    seat: &Seat,
    send: &Send,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) {
    let rules = looked_up(&made.space, send, round);
    let addresses = said::addresses(&send.to);
    if let Some(Ok(lines)) = rules.map(|rules| caps::lines(rules)) {
        caps::reads(&lines, principal, addresses, now, round);
    }
    for to in addresses {
        round.read::<kind::Without>(guarded::without(seat, to, send, now, id));
    }
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    for to in addresses {
        if let Some(holders) = round.read::<kind::Holders>(to.clone()) {
            doors::reads(to, holders, round);
        }
        wake::known(to, round);
    }
}

/// Makes an apply's checks and returns its verdict, as the module says: refused, with what fell
/// due on its author's chain where it got that far; or its plan's pass, opening what it holds, or
/// ending it with the code of the check that failed.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an apply in a
/// capacity it names, and for what its pass meets that is not built; [`Stop::Fault`] for an index
/// that names a gated act that is no plan.
pub fn checks(
    made: &Made,
    digest: &Digest,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an apply in a capacity it names (§2, §5)",
        )));
    }
    let Some(seat) = &made.seat else {
        return Ok(refused("not_holder", None));
    };
    let (author, registrations) = match by_seat(seat, principal, round)? {
        Ok(seated) => seated,
        Err(not_holder) => return Ok(not_holder),
    };
    let attends = (seat, registrations);
    let (at, fallen) = match due::survived(Some(&attends), now, round)? {
        Ok(survived) => survived,
        Err(not_holder) => return Ok(not_holder),
    };
    let lives: Vec<&Live> = (attends.1.iter())
        .filter(|live| !fallen.ended(&live.id))
        .collect();
    if let Err(code) = acting::held_under(&lives, made.under.as_ref()) {
        return Ok(fallen.carried(refused(code, None)));
    }
    let found = round.need::<kind::Plan>((seat.clone(), digest.clone()))?;
    let Some(found) = found
        .as_ref()
        .filter(|found| crate::parties::principal(gated::author(found)) == Some(principal))
    else {
        return Ok(fallen.carried(refused(UNPLANNED, None)));
    };
    let waiting = match found {
        Gated::Waiting(waiting) if expiry::come(waiting, now).is_none() => waiting.clone(),
        Gated::Waiting(_) => return Ok(fallen.carried(stopped("expired"))),
        Gated::Passed(_) => return Ok(fallen.carried(stopped("passed"))),
        Gated::Ended(ended) => return Ok(fallen.carried(stopped(gated::word(&ended.ending)))),
    };
    let plan = match &waiting.opens {
        Opens::Plan(plan) => plan.clone(),
        Opens::Send(_) => {
            return Err(Stop::Fault(Fault(
                "a plan's index that names a gated act that is no plan",
            )));
        }
    };
    let by = (seat, author, principal);
    let verdict = match pass(made, &plan, &waiting.id, by, &fallen, now, round)? {
        Ok(mut verdict) => {
            let passed = Gated::Passed(gated::passed(waiting, now));
            verdict.facts.insert(0, Fact::Gated(passed));
            verdict
        }
        Err(failed) => ended(
            waiting,
            failed,
            &made.key(principal),
            &fallen,
            (at, now),
            round,
        )?,
    };
    Ok(fallen.carried(verdict))
}

/// The refusal `plan_ended` of an apply of a plan that no longer waits, carrying how it stopped
/// waiting, `state` (§5).
fn stopped(state: &str) -> Verdict {
    refusal("plan_ended", None, Values::State(Name(state.into())))
}

/// Who makes a plan's pass: the seat it was made as, its author, and the author's principal.
type By<'b> = (&'b Seat, crate::shape::parties::Author, &'b Principal);

/// Returns the verdict of the pass of `plan`, whose gated act is `id`, by `by`, with what
/// fell due before it (§5): its author's `send` of what the plan holds, under the apply's id,
/// stating the plan's digest beside what a send to its selection states; or the refusal of the
/// first check of a send to that selection that fails, but the turn and `hops`, which its making
/// read, and the repeats guard, which leaves the plan out.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] as a send's checks;
/// [`Stop::Fault`] for a check's refusal that records an entry.
fn pass(
    made: &Made,
    plan: &Plan,
    id: &Id,
    (seat, author, principal): By<'_>,
    fallen: &Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Result<Verdict, Refusal>, Stop> {
    let send = gated::planned(plan);
    if let Some(refused) = undeclared(&send, round)? {
        return refusal_of(refused);
    }
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    if let Some(refused) = opens::shaped(&send, rules, round)? {
        return refusal_of(refused);
    }
    let to = said::addresses(&send.to);
    let counting = Sent {
        principal,
        from: seat,
        to,
        reach: 0,
    };
    let reading = Reading::Passing(id);
    if let Some(refused) = guarded::guarded(&counting, &send, reading, rules, now, round)? {
        return refusal_of(refused);
    }
    let placed = match caps::placed(
        &caps::lines(rules)?,
        principal,
        &opens::seats(&send),
        now,
        round,
    )? {
        Ok(placed) => placed,
        Err(past) => return refusal_of(refused(past.code(), Some(caps::RULE))),
    };
    // A plan is a selection's, so it owes no wake but where a card at an address says arrivals
    // wake it, which is not built: that stops the apply here, before anything opens.
    wake::owing(&send, round)?;
    let served = doors::served(to, now, round)?;
    let at = fallen.after(*round.need::<kind::Revision>(())?);
    let restated = Made {
        stated: Stated::Send(send.clone()),
        ..made.clone()
    };
    let under = (
        plan.parent.clone(),
        plan.stamp.clone(),
        Vec::new(),
        Vec::new(),
    );
    let verdict = opens::opened(
        &restated,
        &send,
        (seat, author),
        under,
        &placed,
        (at, now),
        round,
    )?;
    let mut verdict = doors::handed(verdict, &served, now);
    if let Ok(entry) = &mut verdict.act {
        entry.declared.fields.extend(made.stated.declared().fields);
        entry.declared.fields.sort();
    }
    Ok(Ok(verdict))
}

/// Returns the refusal a check's verdict holds.
///
/// # Errors
///
/// [`Stop::Fault`] for a verdict that records an entry.
fn refusal_of(verdict: Verdict) -> Result<Result<Verdict, Refusal>, Stop> {
    match verdict.act {
        Err(refusal) => Ok(Err(refusal)),
        Ok(_) => Err(Stop::Fault(Fault(
            "a check's refusal that records an entry",
        ))),
    }
}

/// Returns the verdict of an apply whose pass `failed`, after what fell due before it, read at
/// `at` (§5): its act the plane's `end` of the plan, stating the code, due at once, recorded under
/// the apply's `key`, by the id `recorded_for` derives from it, so that a retry finds it (§8.1,
/// step 2; §9, clause 3); the plan ended refused with it, its author told; and the draw it held
/// released, a plan holding none.
///
/// # Errors
///
/// As `pass::end`; [`Stop::Fault`] for an end that records no entry.
fn ended(
    waiting: Waiting,
    failed: Refusal,
    key: &Key,
    fallen: &Fallen,
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let mut order = Order(fallen.after(at));
    let moved = fallen.budgets.clone();
    let ending = Ending::Refused(failed);
    let ended = pass::end(waiting, ending, now, now, &moved, &mut order, round)?;
    let mut entries = ended.entries.into_iter();
    let Some(mut end) = entries.next() else {
        return Err(Stop::Fault(Fault(
            "a gated act's end that records no entry",
        )));
    };
    end.id = recorded_for(key);
    // No client made this entry, so no digest of what one said binds its id: its digest is its
    // id, as `reaction` makes a reaction's.
    end.digest = Digest(end.id.0.clone());
    let mut verdict = admitted(end, ended.facts, ended.heads, None);
    verdict.follows = entries.collect();
    verdict.budgets = ended.budgets;
    Ok(verdict)
}
