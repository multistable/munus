// SPDX-License-Identifier: Apache-2.0
//! A `cancel` of the root (§4.7, §7, §8.1): a message with several copies is their root, and a
//! cancel that names it acts on every copy. Each copy is a fact it names, so what falls due on each
//! is recorded first (step 4); then every copy still open is canceled in one entry, as a cancel is
//! one entry that states its ending (§1.1), its effects naming each copy it ends in their order,
//! and each ending is served to the sender. Copies under a line are a set's, and a cancel of their
//! root names the set (`owed::set`): one that names their message stops as not built.

// jscpd:ignore-start: imports alone, sorted as the first of `send::ask::answer`'s, which decides an ask's answer, not a cancel
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::custody::named;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::owed::{Rooting, rooting, sent};
// jscpd:ignore-end
use crate::admit::due;
use crate::admit::task::{self, Order, fallen};
use crate::parties::capacity::InCapacity;
use crate::saying::ending;
use crate::saying::task as read;
use crate::shape::ask::{Missed, Missing, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Carried, Fact, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::task::{Canceled, Ending, Task};

/// Names every read a cancel of the root made as a seat needs once its id is looked up: the chain at
/// the seat it is made as, its role and what falls due on its registration; the message, the copies
/// it opened and the revision. One made as no seat is `owner::reads`'s.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    round.read::<kind::Message>(id.clone());
    round.read::<kind::Copies>(id.clone());
    round.read::<kind::Revision>(());
}

/// Makes a `cancel` of the message `id`, the root of its copies, and returns its verdict (§4.5,
/// §4.7, §8.1): the seat it is made as, attended (`not_holder`); what falls due on its
/// registration and then on each copy, each copy whose deadline has come ended `expired` by the
/// plane first (step 4), an author whose registration ended on the way refused `not_holder`; a
/// message that opened no task, or one another principal sent, `not_owed`; no copy left open,
/// `closed`; and else its entry, stating `canceled` and naming each copy still open, each of which
/// ends `canceled`, served to the sender as an `ending`, with what each ending moves of each
/// budget and the overruns that follow.
///
/// One made as no seat never comes here: `Admit` sends it to `owner::checks`, the scope's owner's
/// rule.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a message that
/// does not exist or whose copies are under a line, for an act made as a seat other than the one
/// the copies were sent as, and for what falls due on its way that is not built; [`Stop::Fault`] for a copy whose ending does not fit
/// it.
pub fn cancel(
    made: &Made,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Rooting {
        attending,
        at,
        mut fallen,
    } = match rooting(made, principal, now, round)? {
        Ok(rooting) => rooting,
        Err(refusal) => return Ok(refusal),
    };
    let opened = copies(id, round)?;
    let mut copies: Vec<Task> = Vec::new();
    fallen = fallen::unanswered(opened.iter(), fallen, at, now);
    for copy in opened {
        let copy = fallen.running(read::id(copy)).unwrap_or(copy).clone();
        let (copy, after) = fallen::expire(copy, fallen, at, now, round)?;
        fallen = after;
        copies.push(copy);
    }
    if let Err(code) = task::standing(&attending, &fallen)? {
        return Ok(fallen.carried(refused(code, None)));
    }
    let Some(first) = copies.first() else {
        return Ok(fallen.carried(refused("not_owed", None)));
    };
    if let Some(refusal) = sent(principal, attending.seat(), first)? {
        return Ok(fallen.carried(refusal));
    }
    let open: Vec<&Task> = copies.iter().filter(|copy| read::open(copy)).collect();
    if open.is_empty() {
        return Ok(fallen.carried(refused("closed", None)));
    }
    let mut order = Order(fallen.after(at));
    let ids: Vec<&Id> = open.iter().map(|copy| read::id(copy)).collect();
    let entry = stating(
        made,
        attending.author(&InCapacity::Alone),
        named(&Name("canceled".into())),
        order.next(),
        now,
        &ids,
    );
    let mut done = admitted(entry, Vec::new(), Vec::new(), None);
    let mut moved: Vec<Carried> = fallen.budgets.clone();
    for copy in open {
        let closed = ending::closed(copy.clone(), Ending::Canceled(Canceled::Party), now)
            .map_err(Stop::Fault)?;
        let ends = task::closing(copy, closed, now, &moved, &mut order, round)?;
        moved.extend(ends.budgets.iter().cloned());
        done.facts.push(Fact::Task(ends.task));
        done.facts.extend(ends.facts);
        done.heads.extend(ends.served);
        done.follows.extend(ends.follows);
        done.budgets.extend(ends.budgets);
    }
    Ok(fallen.carried(done))
}

/// Returns the copies the message `id` opened, none under a line.
///
/// # Errors
///
/// [`Stop::Ask`] where the message or its copies are not known; [`Stop::Missed`] for a message
/// that does not exist; [`Stop::NotBuilt`] for one whose copies are under a line, whose root is
/// their set (§4.7).
fn copies<'r>(id: &Id, round: &mut Round<'r>) -> Result<&'r [Task], Stop> {
    if round.need::<kind::Message>(id.clone())?.is_none() {
        return Err(Stop::Missed(Missed {
            missing: Missing::Message,
            stop: NotBuilt("an act on a message that does not exist"),
        }));
    }
    let opened = round.need::<kind::Copies>(id.clone())?;
    if opened.iter().any(|copy| read::history(copy).set.is_some()) {
        return Err(Stop::NotBuilt(NotBuilt(
            "a cancel naming the message of copies under a line, whose root is their set (§4.7)",
        )));
    }
    Ok(opened)
}

/// Returns the principal that sent the copies the message `id` opened, where it opened any: none
/// for a message that opened no task, an ask's or one about a task (§4.3). It reads the copies as
/// a cancel made as a seat does, so the message of copies under a line stops as not built here
/// too, where the reference model decides it by their sender (§4.7).
///
/// # Errors
///
/// As [`copies`].
pub(super) fn sender<'r>(id: &Id, round: &mut Round<'r>) -> Result<Option<&'r Principal>, Stop> {
    let opened = copies(id, round)?;
    Ok(opened
        .first()
        .and_then(|copy| crate::parties::principal(&read::envelope(copy).source.author)))
}
