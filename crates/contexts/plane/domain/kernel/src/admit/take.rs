// SPDX-License-Identifier: Apache-2.0
//! A `take` of a seat (§3.1, §3.3, §8.1): in its taker's own name, a registration of an agent's
//! seat; or made as an agent's seat its taker attends, a binding. One made as a seat its taker
//! does not attend is refused `not_holder` with nothing recorded, since step 3 comes before steps 4
//! and 5. What fell due on the author's chain and on the holds that cover the place is then
//! recorded together, in the order of the takes that began them, until none is left (step 4),
//! and the checks come in the order that §8.1's table gives a take of a seat, `not_holder`,
//! `undeclared`, `superseded`, `revoked`, `not_eligible`, `full`: the seat first again, where
//! what fell due ended the registration by which its taker attended it. A seat of the scope's
//! built-in role, `owner`, is refused `built_in` as `declare` refuses it (§3.2, §6.1): a
//! register, with nothing on its way, when it would declare the role; a role that stands, in the
//! place of `undeclared` in that order, once the place is brought up to date. A take of a hold its
//! taker has renews it, or at an agent's seat starts it again; a take of a seat whose `places` has
//! no upper end crosses each hold it meets. Where the role's `eligible` names whom its declarer or
//! the owner offers, the take reads whether its seat is offered to its principal, and moves
//! nothing of the offer; [`offer`] decides the `assign` that keeps one.

mod declaring;
pub mod offer;

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::{self, Fallen};
use crate::admit::entry::{admitted, entry, missed, refused};
use crate::admit::nearest::nearest;
use crate::admit::task::covered;
use crate::ledger::order::next;
use crate::parties::acting;
use crate::parties::capacity::InCapacity;
use crate::seats::declare;
use crate::seats::region;
use crate::seats::take::{self, May, Take};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::Said;
use crate::shape::ledger::{Bookmark, Fact, Id, Name, Revision, Time};
use crate::shape::machine::{Receipt, Referred, Values};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder, Live, Match, Region, Role, Seat};
use crate::shape::turn::{Item, Served};

/// The word of a hold, the kind of fact whose id the plane makes for a take.
///
/// The ids of the holds in every store ever written begin with it, and holds are found by it.
pub(crate) const HOLD: &str = "hold";

/// The words of a crossing that the model serves to a principal, and to no seat's head.
const UNSERVED: &str = "a crossing of a registration, served to its principal and no seat";

/// Names every read the take needs once its id is looked up: its role, or, where it does not stand,
/// what says whether the take declares it ([`declaring::reads`]); the chain at the seat it is made as, with that seat's role; the holds
/// its place meets, with what their ends rest on; the holds begun there; whether its principal is
/// revoked; the revision and the hold's id; and, for an agent's default eligibility, whether the
/// seat is offered to it.
pub fn reads(made: &Made, take: &Take, principal: &Principal, round: &mut Round<'_>) {
    let role = round.read::<kind::Role>(take.seat.role.clone());
    if let Some(None) = role {
        declaring::reads(made, principal, round);
    }
    due::chained(made, principal, round);
    if let Some(Some(role)) = role {
        let place = region::taken(role, &take.seat);
        if let Some(met) = round.read::<kind::Overlapping>(place.clone()) {
            due::reads(role, met, round);
        }
        round.read::<kind::Begun>(place);
        if take::may(role, principal) == May::IfOffered {
            round.read::<kind::Offered>((take.seat.clone(), principal.clone()));
        }
    }
    round.read::<kind::Revoked>((principal.clone(), Scope::Space(made.space.clone())));
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(HOLD.into()), 1));
}

/// Makes the take's checks and returns its verdict.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take in a
/// capacity, a take of an interval, a lease broken by presence with a silence, and a crossing of
/// a registration.
pub fn checks(
    made: &Made,
    take: &Take,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    if let Err(refusal) = attending(made, principal, &Fallen::default(), round)? {
        // Step 3 comes before steps 4 and 5: nothing on the way is recorded for such a take.
        return Ok(refusal);
    }
    let at = *round.need::<kind::Revision>(())?;
    let registered;
    let mut declares = None;
    let role = if let Some(role) = round.need::<kind::Role>(take.seat.role.clone())? {
        role
    } else {
        if !declaring::declares(made, principal, round)? {
            return undeclared(made, take, principal, at, now, round);
        }
        // Made as no seat at a role that does not stand, nothing is on its way: it is refused alone.
        registered = match declare::by_register(take.seat.role.clone(), principal.clone()) {
            Ok(registered) => registered,
            Err(refusal) => return Ok(refused(refusal.code(), None)),
        };
        declares = Some(&registered);
        &registered
    };
    if role.matching == Match::Interval {
        return Err(Stop::NotBuilt(NotBuilt(
            "a take of an interval, which names its interval and no seat",
        )));
    }
    let place = region::taken(role, &take.seat);
    let (fallen, met, own) = on_the_way(made, principal, &place, at, now, round)?;
    let author = match attending(made, principal, &fallen, round)? {
        Ok(author) => author,
        Err(refusal) => return Ok(own.carried(refusal)),
    };
    // The role a register declares was judged by its name as it was declared; one that stands is
    // judged here, once what fell due on the taker's own facts is recorded.
    if declares.is_none()
        && let Err(refusal) = declare::declarable(&role.name)
    {
        return Ok(own.carried(refused(refusal.code(), None)));
    }
    let holder = match &made.seat {
        Some(as_seat) => Holder::Seat(as_seat.clone()),
        None => Holder::Principal(principal.clone()),
    };
    let mine = take::own(&met, &holder, &place);
    if let (Some(presented), Some(live)) = (take.incarnation, mine)
        && presented < live.generation
    {
        return Ok(own.carried(refused("superseded", None)));
    }
    if let Err(refusal) = taker(made, take, principal, role, round)? {
        return Ok(own.carried(refusal));
    }
    let occupying = take::occupying(role, &met, now);
    let skip = mine.map(|live| &live.id);
    if mine.is_none() && !take::free(role, &place, 1, &occupying, skip) {
        let mut verdict = refused("full", None);
        if let Err(refusal) = &mut verdict.act {
            refusal.values = Values::Holders(take::met(&place, &occupying, skip));
        }
        return Ok(own.carried(verdict));
    }
    let stepped = fallen.after(at);
    let (hold, starts) = if let Some(live) = mine {
        again(live, take, next(stepped), now)
    } else {
        let begun = *round.need::<kind::Begun>(place.clone())?;
        let id = round.need::<kind::Made>((Name(HOLD.into()), 1))?.clone();
        let hold = take::begun(id, holder, place.clone(), role, begun, next(stepped), now);
        (hold, true)
    };
    let heads = match (starts, role.places.upper, &hold) {
        (true, None, Hold::Live(taken)) => crossings(taken, &place, &occupying)?,
        (true | false, Some(_) | None, Hold::Live(_) | Hold::Ended(_)) => Vec::new(),
    };
    let landed = landed(made, author, stepped, now, hold, heads, declares);
    Ok(fallen.carried(landed))
}

/// Returns what fell due on a take's way, on every registration of the seat it is made as and on
/// the holds its place meets, brought up to date together in the order of the takes that began
/// them and until none is left, by `covered::brought`, as every act's step 4 brings its holds,
/// each hold that ended among them; the holds its place meets as they stand after, which alone
/// decide whether a place is free (§8.1, step 4; §8.2); and what fell due on the taker's own
/// facts, the registrations and the holds of the place held as exactly what the take is made as,
/// the seat it names or, naming none, its principal, which is all a refused take carries: the
/// place's other holds, another seat's of the same principal among them, are what it acts on
/// (§8.1, "Whose before what").
///
/// # Errors
///
/// As `covered::brought`.
fn on_the_way(
    made: &Made,
    principal: &Principal,
    place: &Region,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Fallen, Vec<Hold>, Fallen), Stop> {
    let registrations = registrations(made, principal, round)?;
    let met = round.need::<kind::Overlapping>(place.clone())?;
    let mut lives: Vec<&Live> = met.iter().filter_map(live).collect();
    for chain in &registrations {
        if !lives.iter().any(|live| live.id == chain.id) {
            lives.push(chain);
        }
    }
    lives.sort_by_key(|live| due::taken(live));
    let fallen = covered::brought(&lives, Fallen::default(), at, now, round)?;
    let after = |hold: &Hold| match hold {
        Hold::Live(live) => fallen
            .holds
            .iter()
            .find(|brought| id(brought) == &live.id)
            .cloned()
            .unwrap_or_else(|| hold.clone()),
        Hold::Ended(_) => hold.clone(),
    };
    let stand: Vec<Hold> = met.iter().map(after).collect();
    let taker = match &made.seat {
        Some(as_seat) => Holder::Seat(as_seat.clone()),
        None => Holder::Principal(principal.clone()),
    };
    let mut kept: Vec<Hold> = registrations
        .iter()
        .map(|chain| after(&Hold::Live((*chain).clone())))
        .collect();
    kept.extend(
        stand
            .iter()
            .filter(|hold| match hold {
                Hold::Live(live) => live.holder == taker,
                Hold::Ended(ended) => ended.holder == taker,
            })
            .cloned(),
    );
    let own = Fallen {
        due: fallen.due.clone(),
        holds: kept,
        returned: fallen.returned.clone(),
        ..Fallen::default()
    };
    Ok((fallen, stand, own))
}

/// Returns what fell due on the chain at the seat a take is made as, where it is made as one: the
/// end of each registration by which its taker attends it, by its own role's lease or term, by
/// `covered::brought`, and each as it stands after (§8.1, step 4).
///
/// # Errors
///
/// As `covered::brought`.
fn chained(
    made: &Made,
    principal: &Principal,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let lives = registrations(made, principal, round)?;
    covered::brought(&lives, Fallen::default(), at, now, round)
}

/// Returns every registration by which a take's taker attends the seat it is made as, in the
/// order of their takes, where it is made as one whose role is declared; none otherwise.
///
/// # Errors
///
/// [`Stop::Ask`] where the chain, the seat's role or its holders are not known.
fn registrations<'r>(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'r>,
) -> Result<Vec<&'r Live>, Stop> {
    let Some(as_seat) = &made.seat else {
        return Ok(Vec::new());
    };
    let found = round.need::<kind::Chain>((principal.clone(), as_seat.clone(), None))?;
    let acting = round.need::<kind::Role>(as_seat.role.clone())?;
    let holders = round.need::<kind::Holders>(as_seat.clone())?;
    Ok(match (found, acting) {
        (Some(_), Some(_)) => acting::registrations(principal, as_seat, holders),
        (Some(_) | None, Some(_) | None) => Vec::new(),
    })
}

/// A hold, where it is live.
const fn live(hold: &Hold) -> Option<&Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}

/// Returns the id of `hold`.
const fn id(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// Returns the hold a take of a hold its taker already has makes of it, and whether it starts it
/// again (§3.3, rule 1, and its sentence on the same principal): at an agent's seat, a take that
/// presents no incarnation, or another than the live one, starts it again, and serves the crossings
/// a new hold would; otherwise it renews it, changes no generation and serves nothing.
fn again(live: &Live, take: &Take, at: Bookmark, now: Time) -> (Hold, bool) {
    match (&live.holder, take.incarnation) {
        (Holder::Principal(_), None) => (take::started(live, at, now), true),
        (Holder::Principal(_), Some(presented)) if presented != live.generation => {
            (take::started(live, at, now), true)
        }
        (Holder::Principal(_) | Holder::Seat(_), Some(_) | None) => {
            (take::renewed(live, now), false)
        }
    }
}

/// Returns what a take of a seat whose `places` has no upper end serves for each hold it crosses
/// (§4.6's table; §3.3, rule 6): a `crossing` to the head of each crossed hold's holder, a lapsed
/// one inside its `delay` among them, naming the new hold, and one to the taker's naming each
/// crossed hold, in the order of their takes.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a crossing of a registration, which the model serves to its principal
/// and to no seat's head.
fn crossings(taken: &Live, place: &Region, occupying: &[&Hold]) -> Result<Vec<Served>, Stop> {
    let mut crossed: Vec<(Revision, &Seat, &Id)> = Vec::new();
    for hold in occupying {
        let (id, holder, region, ordered) = match hold {
            Hold::Live(live) => (&live.id, &live.holder, &live.region, live.taken),
            Hold::Ended(ended) => (&ended.id, &ended.holder, &ended.region, Revision(0)),
        };
        if *id == taken.id || !region::overlaps(place, region) {
            continue;
        }
        let Holder::Seat(seat) = holder else {
            return Err(Stop::NotBuilt(NotBuilt(UNSERVED)));
        };
        crossed.push((ordered, seat, id));
    }
    if crossed.is_empty() {
        return Ok(Vec::new());
    }
    let Holder::Seat(taking) = &taken.holder else {
        return Err(Stop::NotBuilt(NotBuilt(UNSERVED)));
    };
    crossed.sort();
    Ok(crossed
        .into_iter()
        .flat_map(|(_, seat, id)| {
            [
                Served {
                    seat: seat.clone(),
                    word: Item::Crossing,
                    fact: taken.id.clone(),
                },
                Served {
                    seat: taking.clone(),
                    word: Item::Crossing,
                    fact: id.clone(),
                },
            ]
        })
        .collect())
}

/// Returns the verdict of a take that lands: its entry, the hold it begins or moves, what it
/// serves, and its receipt; and, for a register that declares its role, that role and the pair
/// `[declared, <role>]` its entry states (§1.1, §3.2).
fn landed(
    made: &Made,
    author: Author,
    stepped: Bookmark,
    now: Time,
    hold: Hold,
    heads: Vec<Served>,
    declares: Option<&Role>,
) -> Verdict {
    let (id, incarnation) = match &hold {
        Hold::Live(live) => (live.id.clone(), Some(live.generation)),
        Hold::Ended(ended) => (ended.id.clone(), None),
    };
    let mut written = entry(made, author, stepped, now, &[&id]);
    let mut facts = vec![Fact::Hold(hold)];
    if let Some(role) = declares {
        written
            .declared
            .fields
            .push((Name("declared".into()), Said::Name(role.name.clone())));
        facts.insert(0, Fact::Role(role.clone()));
    }
    admitted(
        written,
        facts,
        heads,
        Some(Receipt {
            refers: Referred::One(id),
            outcome: None,
            wake: None,
            incarnation,
        }),
    )
}

/// Returns the verdict of a take of a role that does not stand and that the take does not declare
/// ([`declaring::declares`]), once what fell due on the chain at the seat it is made as is recorded (step
/// 4): `not_holder` where that ended its taker's registration, and otherwise `undeclared` with the
/// nearest names, since the seat comes before any lookup (§8.1, "Which refusal").
///
/// # Errors
///
/// As [`chained`] and [`attending`].
fn undeclared(
    made: &Made,
    take: &Take,
    principal: &Principal,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let fallen = chained(made, principal, at, now, round)?;
    let refusal = match attending(made, principal, &fallen, round)? {
        Ok(_) => {
            let roles = round.need::<kind::Roles>(())?;
            missed("undeclared", nearest(&take.seat.role, roles))
        }
        Err(refusal) => refusal,
    };
    Ok(fallen.carried(refusal))
}

/// Returns the author of a take, attending the seat it is made as, or its refusal `not_holder`
/// (§2): made as a seat, its taker must attend it by a registration that `fallen`, what fell due
/// on its way, has not ended, one of all those that cover the seat. Asked with nothing fallen it
/// is step 3 of §8.1, before anything is brought up to date; asked after step 4, it is the first
/// of a take's checks. A take in its taker's own name is the take that makes it so, and attends:
/// its author is the act's own ([`Made::author`]).
///
/// # Errors
///
/// [`Stop::Ask`] where the chain or the seat's holders are not known; [`Stop::Fault`] for a chain
/// that is another principal's, whose registration covers another seat, or is not among the
/// seat's holders (`acting::made_as`).
fn attending(
    made: &Made,
    principal: &Principal,
    fallen: &Fallen,
    round: &mut Round<'_>,
) -> Result<Result<Author, Verdict>, Stop> {
    let Some(as_seat) = &made.seat else {
        return Ok(Ok(made.author(principal)));
    };
    let found = round.need::<kind::Chain>((principal.clone(), as_seat.clone(), None))?;
    let holders = round.need::<kind::Holders>(as_seat.clone())?;
    let Some(attending) = acting::made_as(principal, as_seat, found.as_ref(), holders)? else {
        return Ok(Err(refused("not_holder", None)));
    };
    let Ok(standing) = attending.standing(|id| fallen.ended(id)) else {
        return Ok(Err(refused("not_holder", None)));
    };
    Ok(Ok(standing.author(&InCapacity::Alone)))
}

/// Makes the checks of whether the taker may take, in §8.1's order for a take, after its seat and
/// its incarnation, and returns its refusal where one refuses: a principal revoked (§10); a seat
/// taken in a principal's own name that is not an agent's, or made as a seat that is an agent's
/// (§3.1); and a principal that the role's eligibility does not admit (§3.2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn taker(
    made: &Made,
    take: &Take,
    principal: &Principal,
    role: &Role,
    round: &mut Round<'_>,
) -> Result<Result<(), Verdict>, Stop> {
    let scope = Scope::Space(made.space.clone());
    if *round.need::<kind::Revoked>((principal.clone(), scope))? {
        return Ok(Err(refused("revoked", None)));
    }
    if role.keys == made.seat.is_some() {
        return Ok(Err(refused("not_eligible", None)));
    }
    let eligible = match take::may(role, principal) {
        May::Take => true,
        May::IfOffered => *round.need::<kind::Offered>((take.seat.clone(), principal.clone()))?,
        May::Not => false,
    };
    if !eligible {
        return Ok(Err(refused("not_eligible", None)));
    }
    Ok(Ok(()))
}
