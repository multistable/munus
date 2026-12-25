// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a registration's door (§8.4): the door and its hands, read by its
//! registrant, as the registration by which it attends the seat it reads as. Any other reader
//! stops before the door is read, by a stop a caller answers as nothing ([`super::unseen`]), so
//! that it cannot tell whether a door is there.

use crate::parties::acting::Attending;
use crate::project::Seen;
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::ledger::Id;

/// The stop of a reader of a door by another registration than the one it attends its seat by.
pub(super) const ANOTHER_REGISTRATION: &str =
    "a reader of a door by another registration than its own";

/// Names the reads of a door: the door and its hands.
pub fn reads(registration: &Id, round: &mut Round<'_>) {
    round.read::<kind::Door>(registration.clone());
    round.read::<kind::Hands>(registration.clone());
}

/// What the registrant attending as `attending` sees of the door of `registration`: nothing where
/// no door was opened on it.
///
/// # Errors
///
/// [`Stop::Ask`] where the door or its hands are not known; [`Stop::NotBuilt`] for a reader by
/// another registration, which [`super::unseen`] names.
pub fn seen(
    registration: &Id,
    attending: &Attending<'_>,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    if attending.registration().id != *registration {
        return Err(Stop::NotBuilt(NotBuilt(ANOTHER_REGISTRATION)));
    }
    let Some(door) = round.need::<kind::Door>(registration.clone())? else {
        return Ok(Seen::Nothing);
    };
    Ok(Seen::Door {
        door: door.clone(),
        hands: round.need::<kind::Hands>(registration.clone())?.clone(),
    })
}
