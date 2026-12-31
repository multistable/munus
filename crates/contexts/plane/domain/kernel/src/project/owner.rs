// SPDX-License-Identifier: Apache-2.0
//! A read made as the scope's owner (§1.1, §4.6, §8.3). The owner acts with no seat (§1.1), so it
//! reads as none, and no [`Reader`](crate::project::Reader), which reads as a seat it attends, can
//! make its read: [`OwnerProject`] is its decider, in two halves, naming the reader's principal,
//! the scope's owner and the thing at once, then saying what the owner sees.
//!
//! The owner reads every task of its scope, at the grade of the envelope, the grade a task's
//! stakeholders always see: §8.3 and §8.1 let the owner read every task, §6.1 gives its seat what
//! nothing else has given away, §12 makes a read grade a thing a party passes on, and §13 answers
//! the kit's reads as the operator reads. It reads the head of the scope's `owner` seat, which
//! §4.6 serves `aside` to and reads as `owner`: it is that seat's holder (§12). As no seat, it sees
//! no message, set, hold or turn, which §8.3 shows to seats alone; every other thing read as the
//! owner stops as not built, and a principal that is not the scope's owner, reading as the owner,
//! sees nothing.

use crate::project::{Seen, Thing, task_seen};
use crate::saying::{task, turn};
use crate::seats::read;
use crate::shape::ask::{Decider, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Space, Time};
use crate::shape::parties::Credential;
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;

/// A read made as the scope's owner: who reads, by its credential, the space whose owner it reads
/// as, and what it reads (§1.1, §8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerRead {
    /// The credential it reads with.
    pub credential: Credential,
    /// The space whose owner it reads as.
    pub space: Space,
    /// What it reads.
    pub of: Thing,
}

/// The decider of a read made as the scope's owner (§4.6, §8.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnerProject;

/// The stop of a principal that reads as the owner and is not the scope's owner, which the
/// projection answers as nothing (§8.3).
pub const NOT_THE_OWNER: &str = "a reader as the owner that is not the scope's owner";

/// The stop of what the owner, reading as no seat, does not see: a message, a set, a hold, a turn,
/// or a task of another scope, which the projection answers as nothing (§8.3).
pub const UNSEEN: &str = "a thing the owner, reading as no seat, does not see";

/// The stop of a thing read as the owner that this version does not build.
const ELSE: &str = "a read made as the owner of a seat, a seat's head but the `owner` seat's, a \
                    seat's news, a budget or a gated act, which this version does not build";

impl Decider for OwnerProject {
    type Happened = OwnerRead;
    type Output = Seen;

    fn reads(read: &OwnerRead, _: Time, round: &mut Round<'_>) {
        reads_owner(&read.credential, &read.space, round);
        if let Some(head) = owner_head(read) {
            round.read::<kind::Head>(head.clone());
        }
        if let Thing::Task(id) = &read.of {
            turn::read_task(id, round);
        }
    }

    fn checks(read: &OwnerRead, now: Time, round: &mut Round<'_>) -> Result<Seen, Stop> {
        owns(&read.credential, &read.space, round)?;
        let scope = Scope::Space(read.space.clone());
        if let Some(head) = owner_head(read) {
            return Ok(Seen::Head(round.need::<kind::Head>(head.clone())?.clone()));
        }
        match &read.of {
            Thing::Task(id) => match round.need::<kind::Task>(id.clone())? {
                None => Ok(Seen::Nothing),
                Some(found) if task::envelope(found).scope != scope => {
                    Err(Stop::NotBuilt(NotBuilt(UNSEEN)))
                }
                Some(found) => task_seen(found, now, round),
            },
            Thing::Message(_)
            | Thing::Set(_)
            | Thing::Hold(_)
            | Thing::Turn(..)
            | Thing::Door(_) => Err(Stop::NotBuilt(NotBuilt(UNSEEN))),
            Thing::Seat(_)
            | Thing::Head(_)
            | Thing::News(_)
            | Thing::Budget(..)
            | Thing::Gated(_)
            | Thing::Wakes(_) => Err(Stop::NotBuilt(NotBuilt(ELSE))),
        }
    }
}

/// Names the reads by which a reader is known as the owner of `space`: the principal its
/// `credential` names, and the principal that holds the space's `owner` seat (§6.1, §12).
pub(crate) fn reads_owner(credential: &Credential, space: &Space, round: &mut Round<'_>) {
    round.read::<kind::Principal>(credential.clone());
    round.read::<kind::Owner>(Scope::Space(space.clone()));
}

/// Checks that the principal `credential` names holds the `owner` seat of `space`, the one check
/// by which a read is made as the scope's owner (§6.1, §12).
///
/// # Errors
///
/// [`Stop::Ask`] where either principal is not known; [`Stop::NotBuilt`] with [`NOT_THE_OWNER`]
/// where they differ, which the projection answers as nothing (§8.3).
pub(crate) fn owns(
    credential: &Credential,
    space: &Space,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let (principal, _) = round.need::<kind::Principal>(credential.clone())?;
    let principal = principal.clone();
    if round
        .need::<kind::Owner>(Scope::Space(space.clone()))?
        .as_ref()
        != Some(&principal)
    {
        return Err(Stop::NotBuilt(NotBuilt(NOT_THE_OWNER)));
    }
    Ok(())
}

/// The head `read` names, where it is the head of its space's `owner` seat (§4.6).
fn owner_head(read: &OwnerRead) -> Option<&Seat> {
    let owner = read::owner(&Scope::Space(read.space.clone()));
    match &read.of {
        Thing::Head(seat) if owner.as_ref() == Some(seat) => Some(seat),
        Thing::Head(_)
        | Thing::News(_)
        | Thing::Hold(_)
        | Thing::Seat(_)
        | Thing::Task(_)
        | Thing::Message(_)
        | Thing::Budget(..)
        | Thing::Turn(..)
        | Thing::Gated(_)
        | Thing::Set(_)
        | Thing::Door(_)
        | Thing::Wakes(_) => None,
    }
}
