// SPDX-License-Identifier: Apache-2.0
//! The decider of a door's `ok` to a wake (§8.4, rule 7): what the plane records of it, as a
//! [`Replied`].
//!
//! An `ok` ends the wake it names, by what arrived and owed it: a task, whose send owed it, or a
//! message, which joined the task it is about and owed it there. The runtime will take a turn, and
//! that wake is called no more; any other wake of the task is owed still. The plane's `wake` stating
//! `ok` is recorded on the task, which keeps that the wake was granted and has ended, and nothing
//! more of it; the entry's id is derived from what names the wake. An `ok` to a wake that is owed
//! no more, answered already or its fold ended, or that names nothing the plane has, decides
//! nothing, as a reply to a hand that has ended does (rule 2). The door that answers is not
//! compared with the one called. The entry writes the task again, so where it waits at a door it is
//! keyed there again (`queue::kept`), and what a door's opening made due is not lost.

use alloc::vec;

use crate::admit::entry::named;
use crate::admit::task::Order;
use crate::doors::queue;
use crate::doors::returned::put;
use crate::saying::task;
use crate::seats::door::Woke;
use crate::shape::ask::{Decider, Replied, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::machine::Reaction;
use crate::shape::task::Wake;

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
        let mut found = round.need::<kind::Task>(woke.of.clone())?.clone();
        if found.is_none() {
            let about = (round.need::<kind::Message>(woke.of.clone())?.as_ref())
                .and_then(|message| message.envelope.about.clone());
            if let Some(about) = about {
                found.clone_from(round.need::<kind::Task>(about.fact)?);
            }
        }
        let Some(mut found) = found else {
            return Ok(Replied::default());
        };
        let history = task::parts_mut(&mut found).1;
        let arrival = history
            .wakes
            .iter_mut()
            .find(|arrival| arrival.of == woke.of);
        let Some(decided) = arrival.map(|arrival| &mut arrival.wake) else {
            return Ok(Replied::default());
        };
        match *decided {
            Wake::Granted(_) => *decided = Wake::Ended,
            Wake::Ended | Wake::Folded | Wake::Deferred(_) => return Ok(Replied::default()),
        }
        let ok = Declared {
            said: vec![Said::Name(Name("ok".into()))],
            ..Declared::default()
        };
        let task = task::id(&found).clone();
        let place = (Order(at).next(), now);
        let entry = named(Reaction::Wake, ok, place, (&task, &woke.of), 1);
        let kept = queue::kept(&found, now, round)?;
        let mut facts = vec![Fact::Task(found)];
        let doors = kept.map(|(registration, requeued)| {
            for moved in requeued.moved {
                put(&mut facts, moved);
            }
            (registration, requeued.hands)
        });
        Ok(Replied {
            entries: vec![entry],
            facts,
            doors: doors.into_iter().collect(),
            ..Replied::default()
        })
    }
}
