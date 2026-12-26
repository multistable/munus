// SPDX-License-Identifier: Apache-2.0
//! Whether a take of a role that does not stand declares it (§3.2). One made as no seat, a
//! register, declares it as its principal's own while the charter declares no role and its principal
//! has declared none. A role is the charter's when the space's owner declared it, by a `rule` or by
//! its own register, so each role that stands says by its declarer alone whose it is: an amendment
//! moves no declarer. One made as a seat declares none.

use crate::acts::Made;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;

/// Names every read that says whether a take of a role that does not stand declares it: for a
/// register, the space's owner and who declared each role that stands; and, where it declares none,
/// every role's name, for the nearest.
pub(super) fn reads(made: &Made, principal: &Principal, round: &mut Round<'_>) {
    if made.seat.is_none() {
        let owner = round.read::<kind::Owner>(Scope::Space(made.space.clone()));
        let declarers = round.read::<kind::Declarers>(());
        match (owner, declarers) {
            (Some(owner), Some(declarers)) if !free(declarers, owner.as_ref(), principal) => {}
            (Some(_) | None, Some(_) | None) => return,
        }
    }
    round.read::<kind::Roles>(());
}

/// Whether a take of a role that does not stand declares it.
///
/// # Errors
///
/// [`Stop::Ask`] where the space's owner or who declared each role is not known.
pub(super) fn declares(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    if made.seat.is_some() {
        return Ok(false);
    }
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    let declarers = round.need::<kind::Declarers>(())?;
    Ok(free(declarers, owner.as_ref(), principal))
}

/// Whether neither the space's `owner` nor `principal` is among the `declarers` of the roles that
/// stand.
fn free(declarers: &[Principal], owner: Option<&Principal>, principal: &Principal) -> bool {
    !(declarers.iter()).any(|by| by == principal || Some(by) == owner)
}
