// SPDX-License-Identifier: Apache-2.0
//! A cost's record (§1.5, §8.1): a `witness` of what was spent on a task, made as a seat its
//! author attends. Its checks come in the order that §8.1's table gives a cost: `undeclared_meter`,
//! `no_power`, `no_such_fact`, `negative_cost`. What it moves is `ledger::budget::cost`, on the
//! chain from the nearest budget at or above its task, and the plane's `overrun` follows for each
//! budget it passes.

use alloc::vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::task::{self, Order, fallen};
use crate::ledger::{budget, meter};
use crate::saying::cost::{self as said, Cost};
use crate::saying::on;
use crate::saying::stamp;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::parties::{Party, Principal};

/// Names every read a cost needs once its id is looked up: the chain at the seat it is made as,
/// its role and what falls due on its registration, the meter where it is not built in, the task
/// and the revision.
pub fn reads(made: &Made, cost: &Cost, principal: &Principal, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    if !meter::built_in(&cost.meter) {
        round.read::<kind::Meter>(cost.meter.clone());
    }
    round.read::<kind::Task>(cost.task.clone());
    round.read::<kind::Revision>(());
}

/// Makes the cost's checks and returns its verdict (§1.5): the seat it is made as, attended
/// (`not_holder`); what falls due on its registration and on its task, recorded first (§8.1,
/// step 4), an author whose registration ended on the way refused `not_holder`; a meter neither
/// built in nor declared; a party that neither held custody of the task, as the seat it acts as,
/// nor is named by the meter; a task that does not exist; and an amount below 0. It counts
/// against the nearest budget at or above its task, as what fell due left it, and reaches each
/// above it through tasks that have ended.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a cost in a
/// capacity.
pub fn checks(
    made: &Made,
    cost: &Cost,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(refusal),
    };
    let seat = attending.seat();
    let at = *round.need::<kind::Revision>(())?;
    let mut fallen = fallen::chained(&attending, at, now, round)?;
    let lapsed = task::standing(&attending, &fallen)?.err();
    let named = match round.need::<kind::Task>(cost.task.clone())? {
        Some(found) => {
            let found = fallen.task(&cost.task).unwrap_or(found).clone();
            let (found, after) = fallen::expire(found, fallen, at, now, round)?;
            fallen = after;
            Some(found)
        }
        None => None,
    };
    if let Some(code) = lapsed {
        return Ok(fallen.carried(refused(code, None)));
    }
    let recorders = if meter::built_in(&cost.meter) {
        None
    } else {
        round.need::<kind::Meter>(cost.meter.clone())?.as_deref()
    };
    if let Err(why) = meter::named(&cost.meter, recorders) {
        return Ok(fallen.carried(refused(why.code(), None)));
    }
    // Whose before what is there (§8.1): a party with no power over the meter learns nothing of
    // the task, an id that names nothing included; a task that does not exist is held by nobody.
    let held = named
        .as_ref()
        .map_or_default(|found| on::held_as(found, principal));
    let by = match meter::recorder(
        &Party::Seat(seat.clone()),
        &held,
        recorders.unwrap_or_default(),
    ) {
        Ok(by) => by,
        Err(why) => return Ok(fallen.carried(refused(why.code(), None))),
    };
    let Some(found) = named else {
        return Ok(fallen.carried(refused("no_such_fact", None)));
    };
    if let Err(why) = meter::spent(cost.amount) {
        return Ok(fallen.carried(refused(why.code(), None)));
    }
    let moved = match stamp::nearest(&found, &cost.meter) {
        Some(carrier) => budget::cost(
            task::budgets::chain(
                &carrier,
                &cost.meter,
                task::budgets::Reach::Cost,
                &fallen.budgets,
                round,
            )?,
            cost.amount,
        ),
        None => budget::Moved::default(),
    };
    let mut order = Order(fallen.after(at));
    let entry = stating(
        made,
        attending.author(&crate::parties::capacity::InCapacity::Alone),
        said::declared(cost, by),
        order.next(),
        now,
        &[&cost.task],
    );
    let mut verdict = admitted(entry, vec![Fact::Task(found)], vec![], None);
    verdict.follows = task::budgets::overruns(&moved.overruns, now, &mut order);
    let above: alloc::vec::Vec<_> = moved
        .overruns
        .iter()
        .filter(|carried| carried.carrier != cost.task)
        .cloned()
        .collect();
    verdict
        .facts
        .extend(task::budgets::carriers(&above, round)?);
    verdict.budgets = moved.budgets;
    Ok(fallen.carried(verdict))
}
