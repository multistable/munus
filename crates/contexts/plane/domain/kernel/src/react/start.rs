// SPDX-License-Identifier: Apache-2.0
//! The decider of what a start looks at again (§8.4, rule 7): every address of the space at which a
//! wake is owed. A door or a card is kept before the addresses it has looked at, so a plane that stops
//! between the two leaves them put off, one whose door is open among them. A look that finds no reason
//! to call calls nobody and records nothing, so a start has each looked at once.

use alloc::vec::Vec;

use crate::doors::open::owed;
use crate::rules::room::regions;
use crate::shape::ask::{Decider, Fault, Round, Stop, Written, kind};
use crate::shape::ledger::{Id, Space, Time};
use crate::shape::seats::wakes::Looked;

/// What a start has looked at: each address, with what the plane keeps of it beside the ledger.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Looking(pub Vec<(Id, Looked)>);

impl Written for Looking {
    fn noted(self) -> Result<Self, Fault> {
        Ok(self)
    }
}

/// The decider of the addresses a start has looked at, each with when it is looked at next: at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Start;

impl Decider for Start {
    type Happened = Space;
    type Output = Looking;

    fn reads(_space: &Space, _now: Time, round: &mut Round<'_>) {
        round.read::<kind::Roles>(());
    }

    fn checks(space: &Space, now: Time, round: &mut Round<'_>) -> Result<Self::Output, Stop> {
        let regions = regions(space, round)?;
        owed(&regions, now, round).map(Looking)
    }
}
