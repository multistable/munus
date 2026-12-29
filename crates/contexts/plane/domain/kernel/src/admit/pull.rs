// SPDX-License-Identifier: Apache-2.0
//! A pull (§4.6): a runtime fetches what it will show as a turn opens. It is a signal: it takes no
//! revision and lands no take, and its place in the order is the revision it saw. Its checks come
//! in the order that §8.1's table gives a pull: `fetch_unnamed`, `not_holder`, `turn_ended`,
//! `not_held`. A pull is made as the agent's seat it names, as every act is (§2): its turn is that
//! seat's registration's, and a task it fetches is held where it is at the seat pulled at, in the
//! puller's custody, as a seat that registration covers. What it keeps is the turn, opened or added
//! to, with the tasks in the order of the seat's head. A task that met the line of showings is set
//! aside in place of being shown, and the pull's other tasks are fetched as they would be (§4.5):
//! what follows on its way is the plane's `set aside` of each such task, in the head's order, the
//! task back with the plane and its `aside` served to its sender and the scope's `owner` seat.

use alloc::vec::Vec;

use crate::admit::custody::set_aside;
use crate::admit::entry::derived;
use crate::admit::task::{self, Order};
use crate::saying::custody;
use crate::saying::task as read;
use crate::saying::turn::{self, Named, Pull, Pulling};
use crate::seats::region;
use crate::shape::ask::{Decider, Fault, Heard, Round, Stop, kind};
use crate::shape::ledger::{Entry, Fact, Generation, Id, Kept, Name, Revision, Signalled, Time};
use crate::shape::machine::{Reaction, Refusal, Values};
use crate::shape::parties::Principal;
use crate::shape::seats::{Live, Seat};
use crate::shape::task::{Custodian, Task};
use crate::shape::turn::Served;

/// Returns whether `task` is one that `principal` holds at the seat `at`, as a seat that its
/// `registration` covers (§4.6): so it is open, in custody, and neither taken back nor taken by
/// another. It is what a pull may fetch, and what of its turn a pull shows.
#[must_use]
pub fn held(task: &Task, at: &Seat, principal: &Principal, registration: &Live) -> bool {
    read::to(task) == at
        && read::custody(task).is_some_and(|custody| {
            let (taker, seat) = match &custody.custodian {
                Custodian::Runtime(runtime) => (&runtime.principal, &runtime.seat),
                Custodian::Seat { seat, principal } => (principal, seat),
            };
            taker == principal && region::covers(&registration.region, seat)
        })
}

/// The decider of a pull (§4.6, §8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fetch;

impl Decider for Fetch {
    type Happened = Pull;
    type Output = Heard;

    fn reads(pull: &Pull, _: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(pull.credential.clone()) else {
            return;
        };
        let chain = round.read::<kind::Chain>((principal.clone(), pull.seat.clone(), None));
        round.read::<kind::Role>(pull.seat.role.clone());
        round.read::<kind::Holders>(pull.seat.clone());
        round.read::<kind::Revision>(());
        round.read::<kind::Head>(pull.at.clone());
        if let Some(Some(chain)) = chain {
            let key = (
                chain.registration.id.clone(),
                chain.registration.generation,
                pull.turn.clone(),
            );
            round.read::<kind::Turn>(key);
        }
        for id in &pull.fetch {
            turn::read_task(id, round);
        }
    }

    fn checks(pull: &Pull, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(pull.credential.clone())?;
        if pull.fetch.is_empty() {
            return Ok(refused(turn::Unpulled::FetchUnnamed.code()));
        }
        // A pull is made as an agent's seat its author attends (§2, §4.6): a seat that parties hold
        // is never made as, and its turn is that seat's registration's.
        let Some(role) = round.need::<kind::Role>(pull.seat.role.clone())? else {
            return Ok(refused("not_holder"));
        };
        if !role.keys {
            return Ok(refused("not_holder"));
        }
        let Some(attending) = task::attends(principal, &pull.seat, round)? else {
            return Ok(refused("not_holder"));
        };
        let registration = attending.registration();
        let key = (
            registration.id.clone(),
            registration.generation,
            pull.turn.clone(),
        );
        let found = round.need::<kind::Turn>(key.clone())?.as_ref();
        let mut fetch = Vec::new();
        for id in &pull.fetch {
            // A signal brings nothing up to date: it reads each task as it stands, a task past
            // its deadline among them, whose end is the courier's (§1.3, §8.2).
            // A task set aside waits with the plane and has no custodian
            // (`saying::custody::aside`), so it is never held.
            let named = match round.need::<kind::Task>(id.clone())? {
                Some(task) if held(task, &pull.at, principal, registration) => Named {
                    task: id.clone(),
                    held: true,
                    taken: read::history(task).hands.taken,
                    counted: (round.need::<kind::Shown>(id.clone())?.iter())
                        .any(|shown| turn::key(shown) == key),
                    showings: turn::read_showings(task, now, round)?,
                    asked: asked(task, round)?,
                },
                Some(_) | None => Named {
                    task: id.clone(),
                    held: false,
                    taken: None,
                    counted: false,
                    showings: 0,
                    asked: None,
                },
            };
            fetch.push(named);
        }
        let at = *round.need::<kind::Revision>(())?;
        let head = round.need::<kind::Head>(pull.at.clone())?;
        let pulling = Pulling {
            turn: found,
            fetch,
            head,
        };
        let pulled = match turn::pulled(
            &pulling,
            (&registration.id, registration.generation),
            &pull.turn,
            at.revision,
            now,
        ) {
            Ok(pulled) => pulled,
            Err(why) => return Ok(refused(why.code())),
        };
        let mut outcome = turn::heard(Ok(Some(Signalled::Pull {
            registration: registration.id.clone(),
            turn: alloc::boxed::Box::new(pulled.turn),
            kept: Kept { at: now, due: None },
        })));
        let mut order = Order(at);
        for id in &pulled.aside {
            let Some(found) = round.need::<kind::Task>(id.clone())? else {
                return Err(Stop::Fault(Fault(
                    "a task set aside that its pull did not read",
                )));
            };
            let (entry, set, told) = aside(found, now, &mut order)?;
            outcome.due.push(entry);
            outcome.facts.push(Fact::Task(set));
            outcome.heads.extend(told);
        }
        Ok(outcome)
    }
}

/// Returns when the newest request for a wake that names `task` came at its seat, where one is owed.
///
/// # Errors
///
/// [`Stop::Ask`] where what is owed there is not known.
fn asked(task: &Task, round: &mut Round<'_>) -> Result<Option<Revision>, Stop> {
    let owed = round.need::<kind::Wakes>(read::to(task).clone())?;
    Ok((owed.iter().flat_map(|wakes| &wakes.requests))
        .filter(|request| request.task == *read::id(task))
        .filter_map(|request| request.came)
        .max())
}

/// Returns what setting `found` aside at `now` records in the step of the pull that met its line
/// of showings, its entry at the place after `order`'s (§4.5, §8.2): the plane's `set aside` and
/// what tells its sender and the scope's owner (`admit::custody::set_aside`), and the task back
/// with the plane, set aside.
///
/// # Errors
///
/// [`Stop::Fault`] for a task that no holder has in hand; [`Stop::NotBuilt`] for one whose scope
/// has no `owner` seat the kernel names.
fn aside(found: &Task, now: Time, order: &mut Order) -> Result<(Entry, Task, Vec<Served>), Stop> {
    let (entry, told) = set_aside(found, now, order)?;
    let set = custody::aside(found.clone(), now).map_err(Stop::Fault)?;
    Ok((entry, set, told))
}

/// Returns the id of the plane's `set aside` that the last redrive of `found` offered again, in the
/// generation `generation`; none for a task never redriven (§4.5, §8.2). Nothing fetches a task
/// between its set-aside and the redrive that offers it again, since no pull holds it and a take of
/// it stops, so the turns that fetched it since its last redrive are those that fetched it after
/// that entry's place: the showings a redrive starts again from.
#[must_use]
pub fn offered_again(found: &Task, generation: Generation) -> Option<Id> {
    let redrives = read::history(found).redrives;
    (redrives > 0).then(|| {
        derived(
            Reaction::SetAside,
            &[read::id(found).0.as_str()],
            generation,
            redrives,
        )
    })
}

/// The outcome of a pull refused with `code`: it keeps nothing, and nothing fell due on its way.
fn refused(code: &str) -> Heard {
    turn::heard(Err(Refusal {
        code: Name(code.into()),
        rule: None,
        values: Values::None,
    }))
}
