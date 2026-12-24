// SPDX-License-Identifier: Apache-2.0
//! A `cancel` of a set (§4.7, §7, §8.1): the root of copies under a line is canceled by its sender
//! by naming their set, and the cancel ends every copy, whatever the set's `rest` says. The set is
//! a fact it names, so its close at its deadline is recorded first (step 4); then the cancel is one
//! entry, which states `canceled` and names the set (§1.1), and the plane ends each copy still
//! open, `canceled` at the close, right after it; the sender is told the set's one ending.

use crate::acts::Made;
use crate::admit::custody;
use crate::admit::due;
use crate::admit::entry::{refused, stating};
use crate::admit::owed::{Rooting, rooting};
use crate::admit::send::sight::{Seer, Thread};
use crate::admit::task::set::{self, Recorded};
use crate::admit::task::{self, Order};
use crate::parties::acting::Attending;
use crate::parties::capacity::InCapacity;
use crate::saying::set as owing;
use crate::shape::ask::{Missed, Missing, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::{Ending, Set};

/// Names every read an act made as a seat that names the set `id` needs once its id is looked up, a
/// cancel of it, an addition to an ask or an answer of one: the chain at the seat it is made as, its
/// role and what falls due on its registration; the set, what waits on it and the revision; and
/// once the set is known to hold copies, the copies of its root, else what sight of the ask rests
/// on. One made as no seat is `owner::reads`'s.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    let found = round.read::<kind::Set>(id.clone());
    round.read::<kind::Waiting>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found {
        if crate::saying::ask::asked(found).is_none() {
            round.read::<kind::Copies>(owing::root(found).clone());
        } else {
            crate::admit::send::sight::reads(made, &found.clone(), round);
        }
    }
}

/// The stop of an act on a set that does not exist.
const ABSENT: Missed = Missed {
    missing: Missing::Set,
    stop: NotBuilt("an act on a set that does not exist"),
};

/// What an act that names a set finds once what fell due on its way is recorded: its author, as the
/// seat it is made as, the revision its answers are read at, what fell due, and the set as that
/// leaves it.
pub struct Named<'a> {
    /// The author, as the seat it is made as.
    pub attending: Attending<'a>,
    /// The revision its answers are read at.
    pub at: Bookmark,
    /// What fell due on its way.
    pub fallen: due::Fallen,
    /// The set, as what fell due leaves it.
    pub found: Set,
}

/// Whether an act that names a set asks sight of it (§8.3): an answer does, as one that sees the set
/// answers it; a cancel and an addition judge whose it is by its sender, and ask none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// It asks sight of the set.
    Asked,
    /// It asks none.
    Unasked,
}

/// Returns what an act that names the set `id` finds, in §8.1's order, or its refusal: the seat it
/// is made as, attended (step 3, `not_holder`, whatever the set); what falls due on its
/// registration and, where the act asks sight of the set, on the holds that sight rests on, in the
/// order of their takes (§8.3), then the set's close at its deadline where that has come (step 4;
/// §8.2), an author whose registration ended on the way refused `not_holder`, with what fell due.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Missed`] for a set that does not
/// exist; [`Stop::NotBuilt`] for an act in a capacity it names, for a close on which anything
/// waits and for what falls due on its way that is not built.
pub fn named<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    (id, sight): (&Id, Sight),
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<Named<'a>, Verdict>, Stop> {
    let Rooting {
        attending,
        at,
        fallen,
    } = match rooting(made, principal, now, round)? {
        Ok(rooting) => rooting,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let Some(stored) = round.need::<kind::Set>(id.clone())?.clone() else {
        return Err(Stop::Missed(ABSENT));
    };
    let fallen = match sight {
        Sight::Asked => {
            let seer = Seer {
                principal,
                space: &made.space,
                seat: attending.seat(),
                at,
                now,
            };
            seer.rests(&attending.registrations(), Thread::Set(&stored), round)?
        }
        Sight::Unasked => fallen,
    };
    let returned = fallen.returned.clone();
    let (found, fallen) = set::expired(id, &returned, fallen, at, now, round)?;
    if let Err(code) = task::standing(&attending, &fallen)? {
        return Ok(Err(fallen.carried(refused(code, None))));
    }
    Ok(Ok(Named {
        attending,
        at,
        fallen,
        found,
    }))
}

/// Makes a `cancel` of the set `id` and returns its verdict (§4.7, §7, §8.1): the seat it is made
/// as, attended (`not_holder`); what falls due on its registration, and the set's close at its
/// deadline where that has come (step 4), an author whose registration ended on the way refused
/// `not_holder`; a set another principal sent, `not_owed`; one that has closed, `closed`; and else
/// its entry, stating `canceled` and naming the set, which closes it `canceled`, each copy still
/// open ended `canceled` at the close by the plane after it, its ending served to the set's tally,
/// and the set's `ending` served to its sender.
///
/// One made as no seat never comes here: `Admit` sends it to `owner::checks`, the scope's owner's
/// rule.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a set that does
/// not exist, for an act made as a seat other than the one the set was sent as, for a close on
/// which anything waits, and for what falls due on its way that is not built; [`Stop::Fault`] for
/// a copy whose ending does not fit it.
pub fn cancel(
    made: &Made,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Named {
        attending,
        at,
        fallen,
        found,
    } = match named(made, principal, (id, Sight::Unasked), now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let returned = fallen.returned.clone();
    let (seat, sender) = owing::sender(&found);
    if sender != principal {
        return Ok(fallen.carried(refused("not_owed", None)));
    }
    if seat != attending.seat() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a set made as a seat other than the one it was sent as",
        )));
    }
    if !owing::open(&found) {
        return Ok(fallen.carried(refused("closed", None)));
    }
    let mut order = Order(fallen.after(at));
    let entry = stating(
        made,
        attending.author(&InCapacity::Alone),
        custody::named(&Name("canceled".into())),
        order.next(),
        now,
        &[id],
    );
    let copies = set::standing(&found, &returned, round)?;
    let closes = set::close(
        found,
        Ending::Canceled,
        Recorded::Act,
        &copies,
        (now, &fallen.budgets),
        &mut order,
        round,
    )?;
    Ok(fallen.carried(closes.after(entry)))
}

/// Returns the principal that sent the set `id`, open or closed, of copies or an ask's.
///
/// # Errors
///
/// [`Stop::Ask`] where the set is not known; [`Stop::Missed`] for a set that does not exist.
pub(super) fn sender<'r>(id: &Id, round: &mut Round<'r>) -> Result<Option<&'r Principal>, Stop> {
    let Some(found) = round.need::<kind::Set>(id.clone())? else {
        return Err(Stop::Missed(ABSENT));
    };
    Ok(Some(owing::sender(found).1))
}
