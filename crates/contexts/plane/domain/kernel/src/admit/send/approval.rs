// SPDX-License-Identifier: Apache-2.0
//! An approval of a gated act (§5, §8.1): a witness's record, `approved`, that lets it pass. Its
//! checks in §8.1's order, caller first, then whose before what state, since only the act's author
//! and its witnesses may see a gated act (§5): the seat it is made as, attended, or none for the
//! scope's owner, with what falls due on its own chain recorded first (`not_holder`, step 4); then
//! an approval's own, in §8.1's table: its witness is not its author's principal
//! (`not_distinct`), and it is a witness the gate names, or the scope's owner where it names none
//! (`no_power`), which an id that names no gated act is too, refused alike and leaving alike;
//! then what falls due on the act, its expiry, and the act still waits (`closed`). Once admitted,
//! the act passes in the same step, read again as §5 says.

use alloc::vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, by_owner_or_seat, refused, stating};
use crate::admit::send::pass;
use crate::admit::task::Order;
use crate::shape::act::Gated;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;
use crate::time::{expiry, witness};

/// Names every read an approval of the gated act `gated` needs once its id is looked up: the
/// scope's owner, the chain at the seat it is made as with what falls due on its registration, the
/// revision and the gated act; then, while that act waits, what its pass reads.
pub fn reads(made: &Made, gated: &Id, principal: &Principal, now: Time, round: &mut Round<'_>) {
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    due::chained(made, principal, round);
    round.read::<kind::Revision>(());
    if let Some(Some(Gated::Waiting(waiting))) = round.read::<kind::Gated>(gated.clone()) {
        pass::reads(waiting, &made.space, now, round);
    }
}

/// Makes an approval's checks and returns its verdict (§5, §8.1): refused as the module says, with
/// what fell due on its way; or its entry, `witness` stating `approved` and naming the gated act,
/// followed by the act's pass, or by its end where it is read again and stopped.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an approval in a
/// capacity it names, and for what its pass meets that is not built; [`Stop::Fault`] for a chain at a seat whose role is not declared.
pub fn checks(
    made: &Made,
    gated: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an approval in a capacity it names",
        )));
    }
    let (author, attends) = match by_owner_or_seat(made, principal, round)? {
        Ok(authored) => authored,
        Err(refusal) => return Ok(refusal),
    };
    let (at, fallen) = match due::survived(attends.as_ref(), now, round)? {
        Ok(survived) => survived,
        Err(not_holder) => return Ok(not_holder),
    };
    let Some(found) = round.need::<kind::Gated>(gated.clone())?.clone() else {
        return Ok(fallen.carried(refused("no_power", None)));
    };
    let (by, waits) = match &found {
        Gated::Waiting(act) => (&act.author, &act.waits),
        Gated::Passed(act) => (&act.author, &act.waits),
        Gated::Ended(act) => (&act.author, &act.waits),
    };
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    if let Err(why) = witness::may(by, waits, principal, owner.as_ref()) {
        return Ok(fallen.carried(refused(why.code(), None)));
    }
    let (found, fallen) = expire(found, fallen, at, now, round)?;
    let waiting = match found {
        Gated::Waiting(waiting) => waiting,
        Gated::Passed(_) | Gated::Ended(_) => return Ok(fallen.carried(refused("closed", None))),
    };
    // From here nothing but the ends of its author's other registrations has fallen due on the
    // approval's way: the end of the last refused it `not_holder`, and the act's expiry `closed`.
    let mut order = Order(fallen.after(at));
    let approved = Declared {
        said: vec![Said::Name(Name("approved".into()))],
        ..Declared::default()
    };
    let entry = stating(made, author, approved, order.next(), now, &[gated]);
    let passing = pass::pass(waiting, &made.space, &[], &mut order, now, round)?;
    let mut verdict = admitted(entry, passing.facts, passing.heads, None);
    verdict.follows = passing.entries;
    verdict.budgets = passing.budgets;
    verdict.worked = passing.worked;
    verdict.measures = passing.measures;
    Ok(fallen.carried(verdict))
}

/// Returns `found` and what fell due, with its end at its expiry recorded where that has come by
/// `now` (§5; §8.1, step 4; §8.2, step 2): after the ends of holds, as §8.2 orders them, the
/// plane's `end`, `expired`, due at the expiry, at the place after what fell due before it; the act
/// ended at its expiry, its author told, and the draw it held released. An approval records it on
/// its way, and the courier at its pass.
///
/// # Errors
///
/// [`Stop::Ask`] where a budget the end moves is not known; [`Stop::Fault`] for a budget it holds
/// that the store does not keep.
pub(crate) fn expire(
    found: Gated,
    mut fallen: due::Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Gated, due::Fallen), Stop> {
    let waiting = match found {
        Gated::Waiting(waiting) => waiting,
        Gated::Passed(_) | Gated::Ended(_) => return Ok((found, fallen)),
    };
    let Some(when) = expiry::come(&waiting, now) else {
        return Ok((Gated::Waiting(waiting), fallen));
    };
    let mut order = Order(fallen.after(at));
    let moved = fallen.budgets.clone();
    let ended = pass::end(
        waiting,
        crate::shape::act::Ending::Expired,
        when,
        now,
        &moved,
        &mut order,
        round,
    )?;
    fallen.due.extend(ended.entries);
    fallen.expired.extend(ended.facts);
    fallen.served.extend(ended.heads);
    fallen.budgets.extend(ended.budgets);
    Ok((ended.gated, fallen))
}
