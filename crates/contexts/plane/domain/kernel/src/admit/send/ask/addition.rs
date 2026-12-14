// SPDX-License-Identifier: Apache-2.0
//! An addition to an ask, by an `ask` naming its set (§4.7, §8.1): its asker adds members to the
//! expected set until the close. The set is a fact it names, so its close at its deadline is
//! recorded first (step 4); then it is its asker's, as the seat it asked as, and the set must be
//! open; its members are seats, each once among those it adds, and no role of theirs is looked up,
//! as the reference model has it. Each member it adds counts against the rate and the burst when
//! it is added (§6.7), and the addition counts once against the limit for a pair of the asker's
//! seat with itself, as the reference model counts it. Its entry states `add` and names the set,
//! and its receipt is the set.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, missed, refused, stating};
use crate::admit::nearest::nearest;
use crate::admit::owed::{self, set::Named, set::Sight};
use crate::admit::send::ask::guarded;
use crate::ledger::order::next;
use crate::parties::capacity::InCapacity;
use crate::rules::messages::{self, Sent};
use crate::rules::unit;
use crate::saying::ask::{self, Addition, Member};
use crate::saying::selection;
use crate::saying::set as owing;
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::machine::{Receipt, Referred};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;

/// Names every read an addition needs once its id is looked up: what every act that names a set
/// needs, the rules that may match, and the unit it is counted as.
pub fn reads(made: &Made, addition: &Addition, principal: &Principal, round: &mut Round<'_>) {
    owed::set::reads(made, principal, &addition.set, round);
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Ask));
    unit::read(made, principal, round);
}

/// Names the reads of an addition's lookups, as [`lookups`] makes them: the role of each member
/// that is a seat, and every role's name where one of them is not declared.
pub fn looked_up(addition: &Addition, round: &mut Round<'_>) {
    for member in &addition.members {
        let role = match member {
            Member::Seat(seat) => round.read::<kind::Role>(seat.role.clone()),
            Member::Name(_) => continue,
        };
        if let Some(None) = role {
            round.read::<kind::Roles>(());
        }
    }
}

/// Returns the refusal of an addition's lookups, where one refuses it, in the reference model's
/// order, which makes them before whose the ask is (§6.6, §8.1): each member in turn, one that is
/// no seat `undeclared` with no nearest value, and a seat whose role is not declared `undeclared`
/// with the nearest declared roles. The scope's owner's addition made as no seat makes them
/// (`owed::owner`).
///
/// # Errors
///
/// [`Stop::Ask`] where a role it looks up is not known.
pub fn lookups(addition: &Addition, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    for member in &addition.members {
        let seat = match member {
            Member::Seat(seat) => seat,
            Member::Name(_) => return Ok(Some(missed("undeclared", Vec::new()))),
        };
        if round.need::<kind::Role>(seat.role.clone())?.is_none() {
            let roles = round.need::<kind::Roles>(())?;
            return Ok(Some(missed("undeclared", nearest(&seat.role, roles))));
        }
    }
    Ok(None)
}

/// Makes an addition's checks and returns its verdict (§4.7, §8.1): the seat it is made as,
/// attended (`not_holder`); what falls due on its registration, and the set's close at its deadline
/// where that has come (step 4), an author whose registration ended on the way refused
/// `not_holder`; a set another principal asked, `not_owed`; one that has closed, `closed`; a member
/// that is no seat, `undeclared` with no nearest value; a seat it adds twice, `selection_repeats`;
/// the guards on messages in force; and else its entry, stating `add` and naming the set, which
/// appends its members to the expected set in their order.
///
/// One made as no seat never comes here: `Admit` sends it to `owner::checks`, the scope's owner's
/// rule.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a set that does
/// not exist, a set of copies, an act made as a seat other than the one the ask was made as, a close
/// on which anything waits, a rule that may match it or gates it, and what falls due on its way
/// that is not built.
pub fn checks(
    made: &Made,
    addition: &Addition,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let Named {
        attending,
        at,
        fallen,
        found,
    } = match owed::set::named(made, principal, (&addition.set, Sight::Unasked), now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    if ask::asked(&found).is_none() {
        return not_built("an addition to a set of copies, which has no expected set (§4.7)");
    }
    let (seat, asker) = owing::sender(&found);
    if asker != principal {
        return Ok(fallen.carried(refused("not_owed", None)));
    }
    if seat != attending.seat() {
        return not_built("an act on a set made as a seat other than the one it was sent as");
    }
    if !owing::open(&found) {
        return Ok(fallen.carried(refused("closed", None)));
    }
    let Some(members) = ask::seats(&addition.members) else {
        return Ok(fallen.carried(missed("undeclared", Vec::new())));
    };
    if selection::repeated(&members) {
        return Ok(fallen.carried(refused("selection_repeats", None)));
    }
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Ask))?;
    let counting = Sent {
        unit: unit::need(made, principal, round)?,
        from: seat,
        to: core::slice::from_ref(seat),
        reach: u32::try_from(members.len()).unwrap_or(u32::MAX),
    };
    if let Some(refusal) = guarded(rules, None, &counting, now, round)? {
        return Ok(fallen.carried(refusal));
    }
    let entry = stating(
        made,
        attending.author(&InCapacity::Alone),
        made.stated.declared(),
        next(fallen.after(at)),
        now,
        &[&addition.set],
    );
    let receipt = Receipt {
        refers: Referred::One(addition.set.clone()),
        outcome: None,
    };
    let counted = messages::counted(&counting);
    let mut verdict = admitted(
        entry,
        vec![Fact::Set(ask::added(found, &members))],
        Vec::new(),
        Some(receipt),
    );
    verdict.measures = counted;
    Ok(fallen.carried(verdict))
}
