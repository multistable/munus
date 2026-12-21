// SPDX-License-Identifier: Apache-2.0
//! The seat an act is made as (§2): a principal acts as a seat that it attends, always an agent's,
//! and never in its own name.
//!
//! It attends a seat while it holds a live registration of that seat, or of a region of its role
//! that covers it. The one question `kind::Chain` answers one such registration, so an author is
//! made only from it: an [`Attending`] cannot stand for a seat its principal does not attend. An
//! act, made through [`made_as`], learns from the seat's holders every registration of its
//! principal that covers the seat, which its step 4 brings up to date together, and is made under
//! the one §3.1 names among those that survive (§8.1, step 4). A principal registers only an
//! agent's seat (§3.1), so the seat it attends is an agent's while its role's seats are its keys;
//! an act admitted as one whose role was amended since to one whose seats parties hold stops at
//! its entry ([`written`]).

use alloc::vec::Vec;

use crate::acts::Under;
use crate::parties::capacity::InCapacity;
use crate::seats::region;
use crate::shape::ask::{Fault, NotBuilt, Stop};
use crate::shape::ledger::{Generation, Id, Revision};
use crate::shape::parties::{Author, Chain, Principal};
use crate::shape::seats::{Hold, Holder, Live, Role, Seat};

/// The words of an act made as a seat whose role's seats are no longer its keys.
const UNKEYED: &str = "an act made as a seat whose role's seats are no longer its keys, which the \
                       model writes in that seat's capacity, with no seat (§1.1, §2)";

/// An author that attends the seat it acts as, by a live registration of it (§2): its principal,
/// that seat, the chain of holds found there, and the registration it is made under. Only
/// [`attending`] and [`made_as`] make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attending<'a> {
    principal: &'a Principal,
    seat: &'a Seat,
    chain: &'a Chain,
    /// Every live hold that covers the seat, as `kind::Holders` answers them, where an act asked;
    /// none for a reader, which knows the chain's registration alone.
    holders: Option<&'a [Hold]>,
    registration: &'a Live,
    /// The hold its runtime says it makes the act under, where it says one.
    under: Option<&'a Under>,
}

/// Returns the author that `principal` is as `seat`, by the chain the one question found there;
/// none where it holds no live registration of the seat, and the act is refused `not_holder`
/// (§2, §8.1, step 3). A reader, which writes no author and brings nothing up to date, asks this;
/// an act asks [`made_as`].
///
/// # Errors
///
/// [`Stop::Fault`] for a chain whose registration is another's, or covers no such seat.
pub fn attending<'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    found: Option<&'a Chain>,
) -> Result<Option<Attending<'a>>, Stop> {
    let Some(chain) = found else {
        return Ok(None);
    };
    if chain.registration.holder != Holder::Principal(principal.clone()) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration is another principal's",
        )));
    }
    if !region::covers(&chain.registration.region, seat) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration covers another seat",
        )));
    }
    Ok(Some(Attending {
        principal,
        seat,
        chain,
        holders: None,
        registration: &chain.registration,
        under: None,
    }))
}

/// Returns the author of an act that `principal` makes as `seat`, by the chain the one question
/// found there, as [`attending`] does, and every registration of `principal` among `holders`, the
/// seat's live holds, that covers the seat: its step 4 brings them all ([`Attending::registrations`]),
/// and it is made under the one of exactly that seat, else the one taken first (§3.1), among those
/// that survive ([`Attending::standing`]).
///
/// # Errors
///
/// As [`attending`]; and [`Stop::Fault`] for a chain whose registration is not among the seat's
/// holders, a fault of whoever answered.
pub fn made_as<'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    found: Option<&'a Chain>,
    holders: &'a [Hold],
) -> Result<Option<Attending<'a>>, Stop> {
    let Some(attending) = attending(principal, seat, found)? else {
        return Ok(None);
    };
    let made = Attending {
        holders: Some(holders),
        ..attending
    };
    let chained = &attending.registration.id;
    if !made.registrations().iter().any(|live| live.id == *chained) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration is not among the holders of its seat",
        )));
    }
    Ok(made.standing(|_| false).ok())
}

/// Stops an entry written as a seat whose role, `role` as it stands, no longer has its keys: a
/// change to a role revokes nobody (§3.3), so its principal still attends the seat and the act is
/// decided as any other, its refusals among it; but the model writes an admitted one in that
/// seat's capacity with no seat, the seat acted as being an agent's (§1.1, §2), which an [`Author`]
/// here cannot say.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a seat whose role's seats are no longer its keys.
pub fn written(role: Option<&Role>) -> Result<(), Stop> {
    if role.is_some_and(|role| !role.keys) {
        return Err(Stop::NotBuilt(NotBuilt(UNKEYED)));
    }
    Ok(())
}

impl<'a> Attending<'a> {
    /// Returns the principal that acts.
    #[must_use]
    pub const fn principal(&self) -> &'a Principal {
        self.principal
    }

    /// Returns the seat it acts as, an agent's.
    #[must_use]
    pub const fn seat(&self) -> &'a Seat {
        self.seat
    }

    /// Returns the chain of holds it acts under at that seat.
    #[must_use]
    pub const fn chain(&self) -> &'a Chain {
        self.chain
    }

    /// Returns the registration by which it attends the seat, the one it is made under.
    #[must_use]
    pub const fn registration(&self) -> &'a Live {
        self.registration
    }

    /// Returns every live registration of its principal that covers the seat, in the order of the
    /// takes that began them, as an act's step 4 brings them (§8.1, step 4; §8.2): for a reader,
    /// the chain's alone.
    #[must_use]
    pub fn registrations(&self) -> Vec<&'a Live> {
        match self.holders {
            Some(holders) => registrations(self.principal, self.seat, holders),
            None => alloc::vec![self.registration],
        }
    }

    /// Returns it as an act that says it is made `under` a hold, where it says one, which
    /// [`Attending::standing`] then judges.
    #[must_use]
    pub const fn under(self, under: Option<&'a Under>) -> Self {
        Self { under, ..self }
    }

    /// Returns it made under the registration that survives what fell due on its way, of those
    /// that `ended` does not name: the one of exactly the seat, else the one taken first (§3.1).
    ///
    /// # Errors
    ///
    /// The code it is refused: `not_holder` where none survives, and its principal no longer
    /// attends the seat, or where the hold it says it is made under is none of them; and
    /// `superseded` where that hold is at another incarnation than the one it says, a newer start
    /// having replaced its runtime (§3.3, rule 3).
    pub fn standing(&self, ended: impl Fn(&Id) -> bool) -> Result<Self, &'static str> {
        let mut lives = self.registrations();
        lives.retain(|live| !ended(&live.id));
        let first = *lives.first().ok_or("not_holder")?;
        held_under(&lives, self.under)?;
        let registration = (lives.iter())
            .find(|live| region::exactly(&live.region, self.seat))
            .map_or(first, |live| *live);
        Ok(Self {
            registration,
            ..*self
        })
    }

    /// Returns the author an entry records (§1.1): the principal, the seat it acted as and the
    /// capacity it named. The generation of each hold in its chain awaits the model, and is not
    /// recorded.
    #[must_use]
    pub fn author(&self, capacity: &InCapacity<'_>) -> Author {
        Author::Principal {
            principal: self.principal.clone(),
            seat: self.seat.clone(),
            capacity: capacity.named().cloned(),
            chain: Vec::new(),
        }
    }
}

/// Judges the hold an act says it is made `under`, where it says one, among `lives`, the
/// registrations by which its author attends its seat that survive what fell due on its way: it
/// must be one of them, at the incarnation the act says, where it says one (§3.3, rule 3). An act
/// that says none is judged by its seat alone.
///
/// # Errors
///
/// The code it is refused: `not_holder` where that hold is none of them, and `superseded` where it
/// is at another incarnation, a newer start having replaced its runtime.
pub fn held_under(lives: &[&Live], under: Option<&Under>) -> Result<(), &'static str> {
    let Some(under) = under else {
        return Ok(());
    };
    let named = (lives.iter()).find(|live| live.id == under.hold);
    let held = named.ok_or("not_holder")?.generation;
    if under.incarnation.is_some_and(|said| said != held) {
        return Err("superseded");
    }
    Ok(())
}

/// Returns every live registration of `principal` among `holders`, the live holds of `seat`, that
/// covers that seat, in the order of the takes that began them (§2; §8.1, step 4).
#[must_use]
pub fn registrations<'r>(principal: &Principal, seat: &Seat, holders: &'r [Hold]) -> Vec<&'r Live> {
    let holder = Holder::Principal(principal.clone());
    let mut lives: Vec<&'r Live> = holders
        .iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live),
            Hold::Ended(_) => None,
        })
        .filter(|live| live.holder == holder && region::covers(&live.region, seat))
        .collect();
    lives.sort_by_key(|live| taken(live));
    lives
}

/// Returns the registrations among `holders`, the live holds of `seat`, that serve it, one for
/// each principal that attends it (§2), in the order the principals first appear there: the one
/// its acts there are made under, of exactly that seat, else the one begun first (§3.1: "An act at
/// a seat that more than one hold of its author covers is made under the hold of exactly that
/// seat, and otherwise under the one of them begun first"), as [`Attending::standing`] chooses.
/// §3.1 rules which hold an act is made under; that the same one receives what is sent there, its
/// card read and its door called, is a reading of it, not its text. What is sent there is handed at
/// the door of that principal (§3.4), and the registrations of several principals are a pool's.
#[must_use]
pub fn serving<'r>(seat: &Seat, holders: &'r [Hold]) -> Vec<&'r Live> {
    let mut principals: Vec<&Principal> = Vec::new();
    for hold in holders {
        if let Hold::Live(live) = hold
            && let Holder::Principal(principal) = &live.holder
            && !principals.contains(&principal)
        {
            principals.push(principal);
        }
    }
    (principals.into_iter())
        .filter_map(|principal| {
            let lives = registrations(principal, seat, holders);
            let first = *lives.first()?;
            let under = (lives.iter())
                .find(|live| region::exactly(&live.region, seat))
                .map_or(first, |live| *live);
            Some(under)
        })
        .collect()
}

/// The place of the take that began `live`, the one order in which holds are brought up to date
/// (§8.1, step 4; §8.2): its token's generation, then the take's revision, as admission orders
/// every hold it brings.
const fn taken(live: &Live) -> (Generation, Revision) {
    (live.token.generation, live.taken)
}
