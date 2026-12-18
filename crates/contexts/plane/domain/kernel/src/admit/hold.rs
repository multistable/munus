// SPDX-License-Identifier: Apache-2.0
//! A hold's end by an act (§3.3, rule 4; §8.1): its holder's `release`, and a `revoke` by the
//! role's declarer or the scope's owner, which takes effect at its entry and returns each task
//! held under the hold to its seat (§3.3, rule 5). Each first records what fell due on the hold it
//! names and on its author's chain (step 4), as the model does: a hold past its due time has ended
//! before the act is judged, so a release is refused `not_holder` and a revoke `closed`, each
//! keeping the end where it is its author's own fact. That step is not built here: each stops as
//! not built where anything there has fallen due, and no vector is decided against the text.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, by_owner_or_seat, entry, refused};
use crate::admit::task::covered;
use crate::doors::released;
use crate::parties::acting;
use crate::parties::capacity::InCapacity;
use crate::saying::custody;
use crate::seats::end::{self, Release, Revoke};
use crate::seats::{read, region};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Fact, Id, Time};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Ending, Hold, Holder, Lapse, Live, Seat};

/// The words of an end by an act of a hold on which something has fallen due.
const PAST: &str = "an end by an act of a hold past its due time, which §8.1, step 4 ends \
                    first, the act then refused";

/// The words of an act on a hold that does not exist, for which §8.1's table names no code.
const NONE: &str = "an end by an act of a hold that does not exist";

/// Names every read a release or a revoke needs: the chain at the seat it is made as and that
/// seat's role, the scope's owner, the hold and its role, with what its end rests on, the tasks
/// held under it, which its end returns, its door and what waits under it, which its end moves,
/// and the revision.
pub fn reads(made: &Made, hold: &Id, principal: &Principal, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    if let Some(Some(found)) = round.read::<kind::Hold>(hold.clone()) {
        let (_, covered) = read::held(found);
        if let Some(Some(role)) = round.read::<kind::Role>(region::of(covered).1.clone()) {
            due::reads(role, core::slice::from_ref(found), round);
        }
    }
    round.read::<kind::Sourced>(hold.clone());
    if let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(hold.clone()) {
        released::reads(live, round);
    }
    round.read::<kind::Revision>(());
}

/// Makes a release's checks: made as a seat its author attends (§2), of a live hold that seat
/// holds or that its author's registration is (§3.3, rule 4), else `not_holder`, or `superseded`
/// where the hold it says it is made under has started again since; nothing fallen due on either. It ends the hold at its entry.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a release in a
/// capacity, of a hold that does not exist, and of a hold or by a chain past its due time.
pub fn release(
    made: &Made,
    release: &Release,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(seat) = &made.seat else {
        return Ok(refused("not_holder", None));
    };
    let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
    let holders = round.need::<kind::Holders>(seat.clone())?;
    let Some(attending) = acting::made_as(principal, seat, found.as_ref(), holders)? else {
        return Ok(refused("not_holder", None));
    };
    let standing = attending.under(made.under.as_ref()).standing(|_| false);
    if let Err(code) = standing {
        return Ok(refused(code, None));
    }
    let chain = Some((seat, attending.registrations()));
    let (at, hold) = named(made, chain, &release.hold, now, round)?;
    let live = match hold {
        Hold::Live(live) => live,
        Hold::Ended(_) => return Ok(refused("not_holder", None)),
    };
    let holds = match &live.holder {
        Holder::Principal(who) => who == principal && region::covers(&live.region, seat),
        Holder::Seat(holder) => holder == seat,
    };
    if !holds {
        return Ok(refused("not_holder", None));
    }
    let author = attending.author(&InCapacity::Alone);
    ended(made, author, at, now, live, Ending::Release, round)
}

/// Makes a revoke's checks: by the scope's owner, or by the role's declarer as a seat it attends
/// (§2, §12), else `no_power`; of a live hold, else `closed` (§8.1); nothing fallen due on it or
/// on its author's chain. It ends the hold at its entry, as a lapse (§3.2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a revoke in a
/// capacity, of a hold that does not exist, and of a hold or by a chain past its due time.
pub fn revoke(
    made: &Made,
    revoke: &Revoke,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let (author, chain) = match by_owner_or_seat(made, principal, round)? {
        Ok(authored) => authored,
        Err(refusal) => return Ok(refusal),
    };
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    let chain = chain
        .as_ref()
        .map(|(seat, registrations)| (*seat, registrations.iter().collect()));
    let (at, hold) = named(made, chain, &revoke.hold, now, round)?;
    let (_, covered) = read::held(hold);
    let Some(role) = round.need::<kind::Role>(region::of(covered).1.clone())? else {
        return Err(Stop::NotBuilt(NotBuilt("a hold of a role not declared")));
    };
    if owner.as_ref() != Some(principal) && role.declarer != *principal {
        return Ok(refused("no_power", None));
    }
    match hold {
        Hold::Live(live) => ended(
            made,
            author,
            at,
            now,
            live,
            Ending::Lapse(Lapse::Revoke),
            round,
        ),
        Hold::Ended(_) => Ok(refused("closed", None)),
    }
}

/// Returns what an end by an act stands on once its author is known: the revision its answers
/// are read at, and the hold `id` it names; made in no capacity, and with nothing fallen due on
/// the hold or on `chain`, the seat its author acts as and every registration by which it attends
/// it (§8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity, of a hold that does not exist, and of a hold or by a chain past its due time.
fn named<'r>(
    made: &Made,
    chain: Option<(&Seat, Vec<&Live>)>,
    id: &Id,
    now: Time,
    round: &mut Round<'r>,
) -> Result<(Bookmark, &'r Hold), Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    let at = *round.need::<kind::Revision>(())?;
    current(chain, id, at, now, round)?;
    match round.need::<kind::Hold>(id.clone())? {
        Some(hold) => Ok((at, hold)),
        None => Err(Stop::NotBuilt(NotBuilt(NONE))),
    }
}

/// Holds that nothing has fallen due on the hold `id` an act would end, nor on any registration
/// by which its author attends the seat it acts as, each whose role is declared, brought up to
/// date together by `covered::brought` (§8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] where something
/// has, and for a lease broken by presence with a silence.
fn current(
    chain: Option<(&Seat, Vec<&Live>)>,
    id: &Id,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let mut lives: Vec<&Live> = Vec::new();
    if let Some((seat, registrations)) = chain
        && round.need::<kind::Role>(seat.role.clone())?.is_some()
    {
        lives.extend(registrations);
    }
    if let Some(Hold::Live(found)) = round.need::<kind::Hold>(id.clone())?
        && round
            .need::<kind::Role>(region::of(&found.region).1.clone())?
            .is_some()
        && !lives.iter().any(|live| live.id == found.id)
    {
        lives.push(found);
    }
    lives.sort_by_key(|live| due::taken(live));
    let fallen = covered::brought(&lives, due::Fallen::default(), at, now, round)?;
    if fallen.due.is_empty() {
        Ok(())
    } else {
        Err(Stop::NotBuilt(NotBuilt(PAST)))
    }
}

/// The verdict of an act that ends the live hold `live` at its entry, as `ending` says: the
/// entry names the hold, the hold is put ended, each task held under it is back with the plane at
/// its seat (§3.3, rule 5), and, where it is a registration with a door, each task waiting under
/// its region falls due as no door of its own serves it (§8.4, `doors::released`).
///
/// # Errors
///
/// [`Stop::Ask`] where the tasks held under it, its door or what waits under it are not known;
/// [`Stop::Fault`] for one that no holder has in hand.
fn ended(
    made: &Made,
    author: Author,
    at: Bookmark,
    now: Time,
    live: &Live,
    ending: Ending,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let held = round.need::<kind::Sourced>(live.id.clone())?;
    let mut facts = vec![Fact::Hold(end::ended(live, now, ending))];
    let returned = custody::returned(held, now).map_err(Stop::Fault)?;
    let behind = released::moved(live, &returned, now, round)?;
    facts.extend(returned.into_iter().map(Fact::Task));
    facts.extend(behind.into_iter().map(Fact::Task));
    let mut verdict = admitted(
        entry(made, author, at, now, &[&live.id]),
        facts,
        Vec::new(),
        None,
    );
    verdict.doors.extend(released::emptied(live, round)?);
    Ok(verdict)
}
