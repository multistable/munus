// SPDX-License-Identifier: Apache-2.0
//! The decider of a door's `ok` to a wake (§8.4, rule 7): what the plane records of it, as a
//! [`Replied`].
//!
//! An `ok` ends the wake it names, by what arrived and owed it: a task, whose send owed it, or a
//! message, which joined the task it is about and owed it there. The runtime will take a turn, and
//! that wake is called no more; any other wake of the task is owed still. The plane's `wake` stating
//! `ok` is recorded on the task, which keeps that it was granted, its id derived from what names the
//! wake. An `ok` to a wake that is owed no more, answered already or its fold ended, or that names
//! nothing the plane has, decides nothing, as a reply to a hand that has ended does (rule 2). The
//! door that answers is not compared with the one called.

use alloc::vec;

use crate::admit::entry::named;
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
        round.read::<kind::Task>(woke.of.clone());
        let about = (round.read::<kind::Message>(woke.of.clone()))
            .and_then(Option::as_ref)
            .and_then(|message| message.envelope.about.clone());
        if let Some(about) = about {
            round.read::<kind::Task>(about.fact);
        }
    }

    fn checks(woke: &Woke, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
        let at = *round.need::<kind::Revision>(())?;
        let found = match round.need::<kind::Task>(woke.of.clone())?.clone() {
            Some(found) => Some(found),
            None => {
                let about = (round.need::<kind::Message>(woke.of.clone())?.as_ref())
                    .and_then(|message| message.envelope.about.clone());
                match about {
                    Some(about) => round.need::<kind::Task>(about.fact)?.clone(),
                    None => None,
                }
            }
        };
        let Some(mut found) = found else {
            return Ok(Replied::default());
        };
        let history = task::parts_mut(&mut found).1;
        let arrival = history
            .wakes
            .iter_mut()
            .find(|arrival| arrival.of == woke.of);
        match arrival.map(|arrival| &mut arrival.wake) {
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
        let task = task::id(&found).clone();
        let place = (Order(at).next(), now);
        let entry = named(Reaction::Wake, ok, place, (&task, &woke.of), 1);
        Ok(Replied {
            entries: vec![entry],
            facts: vec![Fact::Task(found)],
            ..Replied::default()
        })
    }
}
