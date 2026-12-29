// SPDX-License-Identifier: Apache-2.0
//! The decider of a door's `ok` to a wake (§8.4, rule 7), as a [`Replied`].
//!
//! An `ok` is its address's: it ends every request the call it answers was made for, whether or not the
//! one that names the call still stands, whatever became of the registration since, and is counted, by
//! the guard on wakes, to whoever asked first among those the guard allowed as the call began, or to the
//! address alone where the call was made for older stores' wakes, counted to theirs as they were granted. What came
//! after the call began is owed still, and is called for once the fold the `ok` starts has ended. The
//! plane's `wake` stating `ok` is recorded on the task the call named, its id derived from what names
//! the wake.
//!
//! An `ok` after the time by which a reply counts, to a call that is not the last at its address, or to
//! one a door has answered already, decides nothing, as a reply to a hand that has ended does (rule 2):
//! another call is made on the schedule.

use alloc::vec;

use crate::admit::entry::named;
use crate::admit::task::Order;
use crate::rules::wakes::{self, counted, lines};
use crate::seats::door::Woke;
use crate::shape::act::Act;
use crate::shape::ask::{Decider, Replied, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::machine::Reaction;
use crate::shape::rules::Scope;

/// The decider of a door's `ok` to a wake (§8.4, rule 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Woken;

impl Decider for Woken {
    type Happened = Woke;
    type Output = Replied;

    fn reads(woke: &Woke, now: Time, round: &mut Round<'_>) {
        round.read::<kind::Revision>(());
        if let Some(Some(wakes)) = round.read::<kind::Wakes>(woke.to.clone()) {
            wakes::stand(wakes, now, round);
        }
        round.read::<kind::Rules>((Scope::Space(woke.to.space.clone()), Act::Send));
    }

    fn checks(woke: &Woke, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
        let at = *round.need::<kind::Revision>(())?;
        let Some(mut wakes) = round.need::<kind::Wakes>(woke.to.clone())?.clone() else {
            return Ok(Replied::default());
        };
        let Some(called) =
            (wakes.called.take()).filter(|called| called.id == woke.call && called.until >= now)
        else {
            return Ok(Replied::default());
        };
        let rules = round.need::<kind::Rules>((Scope::Space(woke.to.space.clone()), Act::Send))?;
        let fold = lines(rules)?.fold.unwrap_or(Time(0));
        (wakes.requests).retain(|request| request.came.is_none_or(|came| came > called.through));
        wakes::left(&mut wakes, |_| None, now, round)?;
        wakes.next = if (wakes.requests.iter()).any(|request| request.came.is_some()) {
            Time(now.0.saturating_add(fold.0)).min(wakes::latest(&wakes))
        } else {
            wakes::latest(&wakes)
        };
        let ok = Declared {
            said: vec![Said::Name(Name("ok".into()))],
            ..Declared::default()
        };
        let place = (Order(at).next(), now);
        wakes.moved = place.0.revision;
        let entry = named(Reaction::Wake, ok, place, (&called.task, &called.of), 1);
        let measures = counted(&woke.to, called.charged.as_ref());
        Ok(Replied {
            entries: vec![entry],
            facts: vec![Fact::Wakes(wakes)],
            measures,
            ..Replied::default()
        })
    }
}
