// SPDX-License-Identifier: Apache-2.0
//! The two cursors by which a runtime reports what it has shown its agent, after it was shown
//! (§4.6). Each is a signal: it takes no revision and brings nothing up to date.
//!
//! One names a task ([`Sight`]). The plane keeps that the task was shown, with the custody it was
//! shown under, so that it counts until that custody ends; it moves no position on a head. A cursor
//! of a task its author does not hold keeps nothing, as the model keeps nothing of it, and is
//! refused nothing. At a seat that parties hold, the task is held as the agent's seat that holds
//! the seat (`task::holding`).
//!
//! The other is for what came back ([`News`]): it gives the mark of the last item of the seat's
//! news shown, and moves the position shown at the seat to just past that item, one position for
//! the seat whoever reports it. Whose the seat is comes before what the mark is: from one who does
//! not attend the seat it keeps nothing and is refused nothing, whatever its mark, so that nobody
//! learns of another seat's head.

use crate::admit::task::{self, holding};
use crate::saying::task as read;
use crate::saying::turn::news::{self, Through};
use crate::saying::turn::{self, Show};
use crate::saying::{custody, on};
use crate::shape::ask::{Decider, Heard, Round, Stop, kind};
use crate::shape::ledger::{Kept, Name, Signalled, Time};
use crate::shape::machine::{Refusal, Values};

/// The decider of a cursor that names a task (§4.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sight;

impl Decider for Sight {
    type Happened = Show;
    type Output = Heard;

    fn reads(show: &Show, _: Time, round: &mut Round<'_>) {
        let principal = round.read::<kind::Principal>(show.credential.clone());
        let found = round.read::<kind::Task>(show.task.clone());
        let (Some((principal, _)), Some(Some(found))) = (principal, found) else {
            return;
        };
        let seat = read::to(found).clone();
        if let Some(Some(role)) = round.read::<kind::Role>(seat.role.clone())
            && !role.keys
        {
            holding::reads(principal, &seat, round);
        }
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        round.read::<kind::Holders>(seat.clone());
        round.read::<kind::Place>(seat);
        // Nothing here is decided by it: it is what a caller keeps the report over, so that of two
        // reports at once neither puts back the custody the other was kept under.
        round.read::<kind::Reported>(show.task.clone());
    }

    fn checks(show: &Show, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(show.credential.clone())?;
        // A signal brings nothing up to date: it reads the task as it stands, past its deadline or
        // not, whose end is the courier's (§1.3, §8.2).
        let Some(found) = round.need::<kind::Task>(show.task.clone())? else {
            return Ok(nothing());
        };
        let seat = read::to(found);
        let keys = round
            .need::<kind::Role>(seat.role.clone())?
            .as_ref()
            .is_some_and(|role| role.keys);
        let acting = if keys {
            if task::attends(principal, seat, round)?.is_none() {
                return Ok(nothing());
            }
            seat
        } else {
            let Some(held) = holding::holding(principal, seat, round)? else {
                return Ok(nothing());
            };
            held.seat
        };
        let held = read::custody(found)
            .is_some_and(|custody| on::is(&custody.custodian, principal, acting));
        if !held {
            return Ok(nothing());
        }
        let place = *round.need::<kind::Place>(seat.clone())?;
        Ok(turn::heard(Ok(Some(Signalled::Cursor {
            task: show.task.clone(),
            custody: custody::place(found),
            seat: seat.clone(),
            place,
            kept: Kept { at: now, due: None },
        }))))
    }
}

/// The decider of a cursor for what came back (§4.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct News;

impl Decider for News {
    type Happened = Through;
    type Output = Heard;

    fn reads(through: &Through, _: Time, round: &mut Round<'_>) {
        let seat = &through.seat;
        if let Some((principal, _)) = round.read::<kind::Principal>(through.credential.clone()) {
            round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        }
        round.read::<kind::Role>(seat.role.clone());
        round.read::<kind::Holders>(seat.clone());
        round.read::<kind::Revision>(());
        round.read::<kind::Head>(seat.clone());
        round.read::<kind::Place>(seat.clone());
    }

    fn checks(through: &Through, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let seat = &through.seat;
        let (principal, _) = round.need::<kind::Principal>(through.credential.clone())?;
        let Some(attending) = task::attends(principal, seat, round)? else {
            return Ok(nothing());
        };
        let generation = round.need::<kind::Revision>(())?.generation;
        let head = round.need::<kind::Head>(seat.clone())?;
        let marked = through.mark.filter(|mark| {
            mark.generation == generation
                && (news::past(head, None).iter()).any(|(at, _)| *at == mark.position)
        });
        let Some(marked) = marked else {
            return Ok(turn::heard(Err(Refusal {
                code: Name("malformed".into()),
                rule: None,
                values: Values::None,
            })));
        };
        let place = *round.need::<kind::Place>(seat.clone())?;
        Ok(turn::heard(Ok(Some(Signalled::News {
            registration: attending.registration().id.clone(),
            seat: seat.clone(),
            place: turn::furthest(place, marked.position),
            kept: Kept { at: now, due: None },
        }))))
    }
}

/// The outcome of a cursor the plane hears and keeps nothing of.
const fn nothing() -> Heard {
    turn::heard(Ok(None))
}
