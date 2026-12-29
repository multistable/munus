// SPDX-License-Identifier: Apache-2.0
//! What a seat and a hold read as (§3.1, §3.3): whether a seat is vacant, the token each
//! principal acting under a hold shows, and which seat is a scope's `owner` (§6.1).

use alloc::vec;
use alloc::vec::Vec;

use crate::seats::declare::OWNER;
use crate::seats::region;
use crate::seats::take::units;
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder, Live, Region, Role, Seat, Token};

/// Returns whether a seat of `role` that `holders` cover reads as vacant: its live holds take
/// fewer units than the lower end of its `places` (§3.1). A seat whose `places` is `any` is
/// never vacant.
#[must_use]
pub fn vacant(role: &Role, holders: &[Hold]) -> bool {
    units(holders) < role.places.lower
}

/// Returns the `owner` seat of `scope`: the seat of its one built-in role, [`OWNER`], at the point
/// that names the scope, as a seat is a role at a scope with a rulebook (§3.1, §6.1); none for a
/// scope other than a space, whose seat no fact of the kernel names yet.
#[must_use]
pub fn owner(scope: &Scope) -> Option<Seat> {
    match scope {
        Scope::Space(space) => Some(Seat {
            space: space.clone(),
            role: Name(OWNER.into()),
            point: space.0.clone(),
        }),
        Scope::Installation(_) | Scope::Compartment(_) | Scope::Enactment(_) => None,
    }
}

/// Returns when a live hold of `role` next falls due by the clock (§3.2): the earlier of its
/// lease's silence counted from when it was last renewed and its term counted from its take;
/// none for a role that states neither. A lease broken by presence is counted as if work broke
/// it, from when it was last renewed: its silence cannot have run out earlier, so whoever reads
/// this may stop early and never misses an end that has passed.
#[must_use]
pub fn due(role: &Role, live: &Live) -> Option<Time> {
    next(role, live, Broken::default())
}

/// What has broken a live hold's silence beside its take and its renewals, as the plane keeps it
/// beside the ledger (§3.2): the last heartbeat that named it, and the last work under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Broken {
    /// When the last heartbeat that named the hold came, where one did.
    pub beat: Option<Time>,
    /// When the last work under the hold came, where any did.
    pub work: Option<Time>,
}

/// Returns when a live hold of `role` next falls due by the clock, where what `broken` holds has
/// broken its silence since: as [`due`], its lease's silence counted from [`silent`] (§3.2).
#[must_use]
pub fn next(role: &Role, live: &Live, broken: Broken) -> Option<Time> {
    let lease = role
        .lease
        .map(|lease| Time(silent(role, live, broken).0.saturating_add(lease.silence.0)));
    let term = ends(role, live);
    match (lease, term) {
        (Some(lease), Some(term)) => Some(lease.min(term)),
        (Some(at), None) | (None, Some(at)) => Some(at),
        (None, None) => None,
    }
}

/// Returns when the silence of a live hold's lease last began, the latest of: when it was last
/// taken or renewed; where its role keeps the lease alive by a heartbeat, when the last heartbeat
/// that named it came; and when the last work under it came, whatever `keepalive` says (§3.2).
#[must_use]
pub fn silent(role: &Role, live: &Live, broken: Broken) -> Time {
    let beat = broken.beat.filter(|_| role.keepalive);
    [beat, broken.work]
        .into_iter()
        .flatten()
        .fold(live.renewed, Time::max)
}

/// Returns when a live hold's term ends, counted from its take whatever renewed it since; none
/// where its role states no term (§3.2).
#[must_use]
pub fn ends(role: &Role, live: &Live) -> Option<Time> {
    role.term
        .map(|term| Time(live.began.0.saturating_add(term.0)))
}

/// Returns who holds a hold and the seats it covers, live or ended.
#[must_use]
pub const fn held(hold: &Hold) -> (&Holder, &Region) {
    match hold {
        Hold::Live(live) => (&live.holder, &live.region),
        Hold::Ended(ended) => (&ended.holder, &ended.region),
    }
}

/// Returns the token that each principal acting under a live hold shows (§3.3, rule 3): for a
/// registration, its principal's, which its take fixed; for a binding, that of each principal
/// whose live registration among `under`, the holds that cover the seat holding the binding, is
/// of that seat, the chain it acts under (§2). A chain's token is the space's generation with, where
/// the binding was of one place, the revision of the latest take among the chain's holds of one
/// place; else it orders nothing.
#[must_use]
pub fn tokens(live: &Live, under: &[Hold]) -> Vec<(Principal, Token)> {
    match &live.holder {
        Holder::Principal(principal) => vec![(principal.clone(), live.token)],
        Holder::Seat(holder) => under
            .iter()
            .filter_map(|hold| match hold {
                Hold::Live(registration) => match &registration.holder {
                    Holder::Principal(principal)
                        if region::covers(&registration.region, holder) =>
                    {
                        Some((principal.clone(), chained(live, registration)))
                    }
                    Holder::Principal(_) | Holder::Seat(_) => None,
                },
                Hold::Ended(_) => None,
            })
            .collect(),
    }
}

/// Returns the token of the chain of a registration and the binding its seat holds (§3.3, rule 3).
fn chained(binding: &Live, registration: &Live) -> Token {
    Token {
        generation: binding.token.generation,
        revision: binding.token.revision.map(|bound| {
            registration
                .token
                .revision
                .map_or(bound, |registered| bound.max(registered))
        }),
    }
}

// jscpd:ignore-start: a projection of the closed sum of facts, matched in full as the workspace asks
/// Returns the hold a fact is, where it is one.
#[must_use]
pub const fn hold(fact: &Fact) -> Option<&Hold> {
    match fact {
        Fact::Hold(found) => Some(found),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}
// jscpd:ignore-end
