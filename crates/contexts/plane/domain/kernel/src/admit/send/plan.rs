// SPDX-License-Identifier: Apache-2.0
//! A plan of a send (`--plan`, §5): recorded gated, it changes nothing, and waits for its author's
//! own `apply` of its digest. Its making reads the seat it is made as and what fell due on its
//! author's chain, as any send's (§8.1, steps 3 and 4), its parent and its turn (§10), and the
//! guards on messages, in admission's order: `hops`, then `repeats` at each of its addresses, about
//! nothing, then the rate, the burst and the limit for a pair, which count it now, once for each
//! address (§6.7). There are no lookups at its making: its addresses, its shape and the caps are
//! decided at its pass. A plan of a send to one seat is a plan of a selection of that seat.
//!
//! Its digest covers the seat it is made as, its seats in their order, its content, the epoch it is
//! made against and what else it states that a selection takes ([`Form`]); the plane asks for it,
//! and for its selection's, and makes neither. Its entry names no fact; the gated act it waits as is
//! kept under the id the plane makes for it, and its index under its seat and its digest, which a
//! plan made again under them replaces. A plan in a capacity it names, stating a budget, a time to
//! reply by or a wake, or that a rule gates, is not built.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::Fallen;
use crate::admit::entry::{admitted, stating};
use crate::admit::send::gated::GATED;
use crate::admit::send::guarded::Reading;
use crate::admit::send::{guarded, under};
use crate::parties::acting::Attending;
use crate::parties::capacity::InCapacity;
use crate::rules::gate;
use crate::rules::messages::{self, Sent};
use crate::saying::send::{self as said, Send, Topic};
use crate::saying::{stamp, task};
use crate::shape::act::{self, Act, Form, Gated, Opens, Plan, PlanIndex, Waiting, Waits};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::Said;
use crate::shape::ledger::{Fact, Generation, Name, Outcome, Time};
use crate::shape::machine::{Planned, Receipt, Referred};
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;
use crate::time::{expiry, gated};

/// The epoch of its scope's rulebook a plan is made against, which its answer holds: the first,
/// since neither `rule` that starts an epoch is built, one that applies a plan and one that makes a
/// kind's field required (§6.6). It gives way to the epoch in force in the act's scope once one is
/// (§6.1, law 3; §9, clause 11).
pub const EPOCH: Generation = Generation(1);

/// Names the reads a plan's making needs once the chain at the seat it is made as is named: the
/// rules that may match it, its group of the repeats guard at each address, about nothing, the
/// revision, the id the plane makes for its gated act, its digest and its selection's.
pub fn reads(made: &Made, send: &Send, seat: &Seat, now: Time, round: &mut Round<'_>) {
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    for to in said::addresses(&send.to) {
        round.read::<kind::Measure>(guarded::repeats(seat, to, send, now));
    }
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(GATED.into()), 1));
    round.read::<kind::PlanDigest>(form(seat, send));
    round.read::<kind::Digest>(said::addresses(&send.to).to_vec());
}

/// Stops a plan that states what its making does not build: a capacity it names, a budget, a time
/// to reply by or a wake.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for each of them.
pub fn unbuilt(made: &Made, send: &Send) -> Result<(), Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    if made.capacity.is_some() {
        return not_built("a plan in a capacity it names (§5)");
    }
    if !send.budget.is_empty() {
        return not_built("a plan that states a budget, which it draws when it is made (§1.5)");
    }
    if send.reply_by.is_some() {
        return not_built("a plan that states a time to reply by (§4.3, §5)");
    }
    if send.wake {
        return not_built("a plan that asks for a wake (§8.4, rule 7)");
    }
    Ok(())
}

/// Makes a plan's checks after what fell due on its author's chain, and returns its verdict: its
/// parent and its turn by §10's table; the guards on messages in force, `hops`, `repeats` at each
/// address about nothing, and the rate, the burst and the limit for a pair; then its entry, `send`,
/// `gated`, stating `plan`, its digest and `[waits, apply]`, at the place after what fell due, and
/// naming no fact; the gated act, waiting from `now` until it expires, and its index; what it
/// appends to the guards on messages; and its answer.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a plan that a
/// rule gates, and for a guard in force that is not built.
pub fn made(
    made: &Made,
    send: &Send,
    acting: &Attending<'_>,
    fallen: &Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    if gate::waits(rules).map_err(Stop::NotBuilt)?.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("a plan that a rule gates (§5)")));
    }
    let parent = match under::parent(send, acting, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(refusal),
    };
    let seat = acting.seat();
    let to = said::addresses(&send.to);
    let counting = Sent {
        principal: acting.principal(),
        from: seat,
        to,
        reach: u32::try_from(to.len()).unwrap_or(u32::MAX),
    };
    let reading = Reading::Made(parent);
    if let Some(refusal) = guarded::guarded(&counting, send, reading, rules, now, round)? {
        return Ok(refusal);
    }
    let id = round.need::<kind::Made>((Name(GATED.into()), 1))?.clone();
    let form = form(seat, send);
    let digest = round.need::<kind::PlanDigest>(form.clone())?.clone();
    let selection = round.need::<kind::Digest>(to.to_vec())?.clone();
    let at = crate::ledger::order::next(fallen.after(*round.need::<kind::Revision>(())?));
    let mut declared = made.stated.declared();
    declared.fields.extend([
        (Name("plan".into()), Said::Digest(digest.clone())),
        (Name("waits".into()), Said::Waits(Waits::Apply)),
    ]);
    declared.fields.sort_by(|one, other| one.0.cmp(&other.0));
    let author = acting.author(&InCapacity::Alone);
    let mut entry = stating(made, author.clone(), declared, at, now, &[]);
    entry.outcome = Outcome::Gated;
    let planned = Planned {
        digest: digest.clone(),
        count: counting.reach,
        epoch: EPOCH,
        selection: selection.clone(),
    };
    let plan = Plan {
        form,
        digest: digest.clone(),
        selection,
        deadline: send
            .deadline
            .unwrap_or(Time(now.0.saturating_add(said::DEADLINE.0))),
        parent: parent.map(|parent| task::id(parent).clone()),
        stamp: stamp::stamped(parent),
        turn: send.turn.as_ref().map(gated::turned),
    };
    let waiting = Waiting {
        id: id.clone(),
        act: made.id.clone(),
        author,
        digest: made.digest.clone(),
        waits: Waits::Apply,
        expires: expiry::expires(send.expires, send.deadline, now),
        admitted: now,
        opens: Opens::Plan(plan),
    };
    let index = PlanIndex {
        seat: seat.clone(),
        digest,
        gated: id,
    };
    let mut verdict = admitted(
        entry,
        vec![Fact::Gated(Gated::Waiting(waiting)), Fact::PlanIndex(index)],
        Vec::new(),
        Some(Receipt {
            refers: Referred::Plan(planned),
            outcome: None,
            wake: None,
            incarnation: None,
        }),
    );
    verdict.measures = messages::counted(&counting);
    Ok(verdict)
}

/// What the digest of `send`, a plan made as `seat`, covers (§5): the seat, its seats in their
/// order, its content, the epoch it is made against, and its deadline, its copies, what it is
/// about, its line and the name of its conversation, as it states them.
fn form(seat: &Seat, send: &Send) -> Form {
    Form {
        seat: seat.clone(),
        to: said::addresses(&send.to).to_vec(),
        content: send.content.clone(),
        epoch: EPOCH,
        deadline: send.deadline,
        copies: send.copies,
        about: send.about.as_ref().map(Topic::id).cloned(),
        set: send.set.map(|closing| act::Closing {
            line: closing.line,
            rest: closing.rest,
            default: closing.default,
        }),
        context: send.context.clone(),
    }
}
