// SPDX-License-Identifier: Apache-2.0
//! Admission (§8.1): an act's checks in the specification's order, and its verdict.
//!
//! [`Admit`] is the decider of an act, in two halves. Its first half names every read that what
//! is known lets it name: the principal, then the entry under the act's key alone (§8.1, step 2),
//! then all the act needs at once. Its second half makes the checks in the order of §8.1, each
//! read taken with [`Round::need`]: the steps every act shares here, with a retry that finds its
//! act recorded under its key answered in `entry::retry`, and each act's own in its
//! module: `rule`, `take` of a seat, with an `assign` of one in `take`'s `offer`, `send`, with a
//! send that a rule gates, an approval of a gated act and its pass beside it (§5), and an `ask`,
//! what adds to it and what answers it beside it (§4.7), and `hold`, and
//! what falls due on the holds an act names in `due`; what every act on a task shares in `task`,
//! what falls due on its way among it,
//! a task's end at its deadline after the ends of holds; the acts of a task's holder in
//! `custody`; its sender's and a redrive in `owed`; `attend`; and a cost's record in `cost`. An
//! act made as no seat of the party a thing is owed to, of a task's holder, or on an ask, whatever
//! it names, is the scope's owner's to decide, in `owed::owner`, in both halves. Each clause it
//! calls lives in its section's folder. Where a lookup misses, [`nearest`] picks the nearest of the
//! values that the section gives as valid.
//!
//! A signal has a decider of its own, a file each, whose `Happened` is the signal as the section
//! that builds it makes it and whose output is a `Heard`: [`beat`] for a heartbeat, [`pull`] for
//! a pull, [`cursor`] for a cursor; a door's and a card's are in [`crate::doors`].
//!
//! Admission is built in part. A check that an act meets and that is not built stops the act as
//! not built ([`NotBuilt`](crate::shape::ask::NotBuilt)), and never passes it: so a vector is out
//! of scope where the kernel cannot yet decide it, and nothing is admitted on a check that nobody
//! made.

mod attend;
pub mod beat;
mod cost;
pub mod cursor;
mod custody;
pub(crate) mod due;
pub(crate) mod entry;
mod hold;
pub mod nearest;
mod owed;
pub mod pull;
mod rule;
pub(crate) mod send;
mod take;
pub(crate) mod task;

use crate::acts::{
    Answering, Asking, Assigned, Canceling, Made, Releasing, Revoking, Stated, Taking, Witnessed,
    is_recorded_under,
};
use crate::parties::acting;
use crate::shape::ask::{Decider, Fault, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Entry, Space, Time};
use crate::shape::parties::{Author, Principal};

/// The words of the kinds of fact whose ids the plane makes and counts (§9, clause 3), each as the
/// kernel asks its `Made` question: a send's set, task and message, a gated act, and a take's
/// hold. A store reads a copy's highest id of each by them.
pub const MADE: [&str; 5] = [
    send::opens::SET,
    send::opens::TASK,
    send::gated::GATED,
    take::HOLD,
    send::opens::MESSAGE,
];

/// The decider of an act (§8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Admit;

impl Decider for Admit {
    type Happened = Made;
    type Output = Verdict;

    fn reads(made: &Made, now: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(made.credential.clone()) else {
            return;
        };
        // §8.1, step 2: once the principal is known, the entry under the act's key, and nothing
        // else, so that the id decides before anything is read for the rest; a retry that finds
        // its act recorded reads what its answer rests on, and nothing of the act's own checks.
        let Some(recorded) = round.read::<kind::Entry>(made.key(principal)) else {
            return;
        };
        if recorded.is_some() {
            entry::retry::reads(made, round);
            return;
        }
        if let Some(act) = owed::owner::Seatless::of(made) {
            owed::owner::reads(made, act, round);
            return;
        }
        match &made.stated {
            Stated::Rule(stated) => rule::reads(made, stated, principal, round),
            Stated::Take(Taking::Seat(stated)) => take::reads(made, stated, principal, round),
            Stated::Cancel(Canceling::Task(id)) => owed::reads(made, principal, id, round),
            Stated::Cancel(Canceling::Message(id)) => owed::root::reads(made, principal, id, round),
            Stated::Cancel(Canceling::Set(id)) => owed::set::reads(made, principal, id, round),
            Stated::Take(Taking::Task(id) | Taking::Amendment(id))
            | Stated::Release(Releasing::Task(id))
            | Stated::Report(crate::saying::on::Report {
                task: id,
                completion: _,
            })
            | Stated::Refuse(crate::saying::on::Refuse {
                task: id,
                reason: _,
            }) => {
                custody::reads(made, principal, id, round);
                if made.seat.is_some()
                    && let Some(Some(found)) = round.read::<kind::Task>(id.clone())
                    && crate::saying::task::unattended(found)
                {
                    crate::rules::room::reads(crate::saying::task::to(found), now, round);
                }
            }
            Stated::Answer(Answering::Task(id)) => {
                custody::endings::answer_reads(made, principal, id, round);
            }
            Stated::Answer(Answering::Set(stated)) => {
                send::ask::answer::reads(made, stated, principal, round);
            }
            Stated::Ask(Asking::Ask(stated)) => send::ask::reads(made, stated, principal, round),
            Stated::Ask(Asking::Addition(stated)) => {
                send::ask::addition::reads(made, stated, principal, round);
            }
            Stated::Amend(stated) => owed::amend_reads(made, principal, &stated.task, round),
            Stated::Assign(Assigned::Task(id)) => owed::assign_reads(made, principal, id, round),
            Stated::Assign(Assigned::Seat(stated)) => {
                take::offer::reads(made, stated, principal, round);
            }
            Stated::Send(stated) => send::reads(made, stated, principal, now, round),
            Stated::Attend(turn) => attend::reads(made, turn, principal, round),
            Stated::Witness(Witnessed::Cost(stated)) => {
                cost::reads(made, stated, principal, round);
            }
            Stated::Witness(Witnessed::Approval(gated)) => {
                send::approval::reads(made, gated, principal, now, round);
            }
            Stated::Release(Releasing::Hold(release)) => {
                hold::reads(made, &release.hold, principal, round);
            }
            Stated::Revoke(Revoking::Hold(revoke)) => {
                hold::reads(made, &revoke.hold, principal, round);
            }
            Stated::Apply(digest) => send::apply::reads(made, digest, principal, now, round),
        }
    }

    fn checks(made: &Made, now: Time, round: &mut Round<'_>) -> Result<Verdict, Stop> {
        let (principal, recorded) = shared(made, round)?;
        if let Some(first) = recorded {
            return entry::retry::checks(made, principal, first, round);
        }
        let verdict = decided(made, principal, now, round)?;
        crate::doors::queue::asked(&verdict, round);
        let verdict = crate::doors::taken::ended(verdict, now, round)?;
        let verdict = woken(verdict, &made.space, now, round)?;
        let verdict = crate::doors::queue::moved(verdict, now, round)?;
        written(&verdict, round)?;
        keyed_alike(made, principal, &verdict)?;
        Ok(verdict)
    }
}

/// Returns `verdict`, of an act made in `space`, with each task gated at an address where the act
/// frees a place, which had none, woken, and, where it puts a clause, each gated in the space
/// (`rules::room`); and, where a registration begins, begins anew or ends, on the way of a refused act
/// too, each address it covers where a wake is owed due (§8.4, rule 7).
///
/// # Errors
///
/// As `rules::room::freed`, `rules::room::woken` and `rules::room::ruled`.
fn woken(
    mut verdict: Verdict,
    space: &Space,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let at = match (&verdict.act, verdict.due.last()) {
        (Ok(entry), _) if !verdict.retried => entry.revision,
        (Err(_), Some(fell)) => fell.revision,
        (Ok(_), _) | (Err(_), None) => return Ok(verdict),
    };
    if verdict.act.is_ok() {
        let freed = crate::rules::room::freed(&verdict.facts, round)?;
        verdict.facts = crate::rules::room::woken(&freed, verdict.facts, now, round)?;
        verdict.facts = crate::rules::room::ruled(verdict.facts, space, (at, now), round)?;
    }
    let regions = crate::react::wakes::changed(&verdict.facts, round)?;
    verdict.facts = crate::rules::wakes::due(verdict.facts, &regions, (at, now), round)?;
    Ok(verdict)
}

/// Decides the act `made` states by the checks of its own kind, once the checks every act shares
/// have named its `principal`.
fn decided<'a>(
    made: &Made,
    principal: &'a Principal,
    now: Time,
    round: &mut Round<'a>,
) -> Result<Verdict, Stop> {
    if let Some(act) = owed::owner::Seatless::of(made) {
        return owed::owner::checks(made, act, principal, round);
    }
    match &made.stated {
        Stated::Rule(stated) => rule::checks(made, stated, principal, now, round),
        Stated::Take(Taking::Seat(stated)) => take::checks(made, stated, principal, now, round),
        Stated::Take(Taking::Task(id)) => {
            custody::holding(made, principal, id, now, round, |on, order, round| {
                custody::task(made, id, &on, order, now, round)
            })
        }
        Stated::Take(Taking::Amendment(id)) => {
            custody::holding(made, principal, id, now, round, |on, order, _| {
                Ok(custody::amendment(made, id, &on, order, now))
            })
        }
        Stated::Send(stated) => send::checks(made, stated, principal, now, round),
        Stated::Report(stated) => custody::holding(
            made,
            principal,
            &stated.task,
            now,
            round,
            |on, order, round| custody::report(made, stated, on, order, now, round),
        ),
        Stated::Answer(Answering::Task(id)) => {
            custody::holding(made, principal, id, now, round, |on, order, round| {
                custody::endings::answer(made, id, on, order, now, round)
            })
        }
        Stated::Answer(Answering::Set(stated)) => {
            send::ask::answer::checks(made, stated, principal, now, round)
        }
        Stated::Ask(Asking::Ask(stated)) => send::ask::checks(made, stated, principal, now, round),
        Stated::Ask(Asking::Addition(stated)) => {
            send::ask::addition::checks(made, stated, principal, now, round)
        }
        Stated::Refuse(stated) => custody::holding(
            made,
            principal,
            &stated.task,
            now,
            round,
            |on, order, round| custody::endings::refuse(made, stated, on, order, now, round),
        ),
        Stated::Cancel(Canceling::Task(id)) => owed::cancel(made, id, principal, now, round),
        Stated::Cancel(Canceling::Message(id)) => {
            owed::root::cancel(made, id, principal, now, round)
        }
        Stated::Cancel(Canceling::Set(id)) => owed::set::cancel(made, id, principal, now, round),
        Stated::Amend(stated) => owed::amend(made, stated, principal, now, round),
        Stated::Assign(Assigned::Task(id)) => owed::assign(made, id, principal, now, round),
        Stated::Assign(Assigned::Seat(stated)) => {
            take::offer::checks(made, stated, principal, now, round)
        }
        Stated::Attend(turn) => attend::checks(made, turn, principal, now, round),
        Stated::Witness(Witnessed::Cost(stated)) => {
            cost::checks(made, stated, principal, now, round)
        }
        Stated::Witness(Witnessed::Approval(gated)) => {
            send::approval::checks(made, gated, principal, now, round)
        }
        Stated::Release(Releasing::Task(id)) => {
            custody::holding(made, principal, id, now, round, |on, order, round| {
                custody::endings::release(made, id, on, order, now, round)
            })
        }
        Stated::Release(Releasing::Hold(stated)) => {
            hold::release(made, stated, principal, now, round)
        }
        Stated::Revoke(Revoking::Hold(stated)) => hold::revoke(made, stated, principal, now, round),
        Stated::Apply(digest) => send::apply::checks(made, digest, principal, now, round),
    }
}

/// Stops an admitted act whose entry is written as a seat whose role's seats are no longer its
/// keys, once its checks have decided it, so that a refusal is answered as any other
/// (`acting::written`).
///
/// # Errors
///
/// [`Stop::Ask`] where the role of the seat its entry is written as is not known;
/// [`Stop::NotBuilt`] for such a seat.
fn written(verdict: &Verdict, round: &mut Round<'_>) -> Result<(), Stop> {
    let seat = match &verdict.act {
        Ok(entry) => match &entry.author {
            Author::Principal {
                principal: _,
                seat,
                capacity: _,
                chain: _,
            } => seat,
            Author::Owner(_) | Author::Plane(_) => return Ok(()),
        },
        Err(_) => return Ok(()),
    };
    let role = round.need::<kind::Role>(seat.role.clone())?;
    acting::written(role.as_ref())
}

/// Makes the steps every act shares, and returns the act's principal, the identity seam's answer
/// (§8.1, step 1), with the entry recorded under the act's key, which `Made::key` gives, where
/// one is (step 2).
fn shared<'a>(
    made: &Made,
    round: &mut Round<'a>,
) -> Result<(&'a Principal, Option<&'a Entry>), Stop> {
    let (principal, _) = round.need::<kind::Principal>(made.credential.clone())?;
    let recorded = round.need::<kind::Entry>(made.key(principal))?;
    Ok((principal, recorded.as_ref()))
}

/// Holds that each entry an act records as its own, the take it lands and its own entry, is
/// recorded under the key its retry looks it up by (§9, clause 3), the plane's `end` that is all
/// an `apply` whose plan's pass failed records among them (§5): what fell due on its way and what
/// follows it are the plane's, keyed by the ids derived for them.
///
/// # Errors
///
/// [`Stop::Fault`] where one is recorded under another key.
fn keyed_alike(made: &Made, principal: &Principal, verdict: &Verdict) -> Result<(), Stop> {
    let key = made.key(principal);
    let mut own = (verdict.landed.iter()).chain(verdict.act.as_ref().ok());
    if own.all(|entry| is_recorded_under(entry, &key)) {
        Ok(())
    } else {
        Err(Stop::Fault(Fault(
            "an act's entry recorded under another key than its retry looks it up by",
        )))
    }
}
