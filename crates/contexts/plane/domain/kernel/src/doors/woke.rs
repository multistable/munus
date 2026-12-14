// SPDX-License-Identifier: Apache-2.0
//! The decider of a door's `ok` to a wake (§8.4, rule 7): what the plane records of it, as a
//! [`Replied`].
//!
//! An `ok` ends the wake owed to the task it names: the runtime will take a turn, and the wake is
//! called no more. The plane's `wake` stating `ok` is recorded on the task, which keeps that it was
//! granted. An `ok` to a task that is owed no wake, its wake answered already or its fold ended,
//! or to a task the plane does not have, decides nothing, as a reply to a hand that has ended
//! does (rule 2). The door that answers is not compared with the one called.

use alloc::vec;

use crate::admit::entry::reaction;
use crate::admit::task::Order;
use crate::saying::task;
use crate::seats::door::Woke;
use crate::shape::ask::{Decider, Replied, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::machine::Reaction;
use crate::shape::task::{Granted, Wake};

/// The decider of a door's `ok` to a wake (§8.4, rule 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Woken;

impl Decider for Woken {
    type Happened = Woke;
    type Output = Replied;

    fn reads(woke: &Woke, _now: Time, round: &mut Round<'_>) {
        round.read::<kind::Revision>(());
        round.read::<kind::Task>(woke.task.clone());
    }

    fn checks(woke: &Woke, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
        let at = *round.need::<kind::Revision>(())?;
        let Some(mut found) = round.need::<kind::Task>(woke.task.clone())?.clone() else {
            return Ok(Replied::default());
        };
        let history = task::parts_mut(&mut found).1;
        match history.wake.as_mut() {
            Some(Wake::Granted(Granted {
                at: _,
                ends: _,
                owed: owed @ Some(_),
            })) => *owed = None,
            Some(
                Wake::Granted(Granted {
                    at: _,
                    ends: _,
                    owed: None,
                })
                | Wake::Folded
                | Wake::Deferred(_),
            )
            | None => return Ok(Replied::default()),
        }
        let ok = Declared {
            said: vec![Said::Name(Name("ok".into()))],
            ..Declared::default()
        };
        let entry = reaction(Reaction::Wake, ok, Order(at).next(), now, &[&woke.task]);
        Ok(Replied {
            entries: vec![entry],
            facts: vec![Fact::Task(found)],
            ..Replied::default()
        })
    }
}
