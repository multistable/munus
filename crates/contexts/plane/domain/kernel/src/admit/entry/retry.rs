// SPDX-License-Identifier: Apache-2.0
//! A retry under an act's id (§8.1, step 2; §9, clause 3): an act whose key, as `Made::key`
//! gives it, already has an entry is answered from what is recorded under that key, and nothing
//! else is decided. As the same act under the digest it was recorded with, it is the act as
//! recorded, its outcome and what it answered, and the verdict appends nothing; as another, it is
//! refused `id_conflict`, carrying what the act recorded refers to. A retry is a read: it records
//! nothing, what is due included.
//!
//! What the act answered is read again from its own entry, which names the facts it named and
//! then those it made, in their order (§1.1), by the function that made the first answer: a send
//! its message and then its tasks and their set, with the wake its one task keeps (§8.4, rule 7),
//! a take the hold or the task it took, a seat's with its incarnation while no newer start has
//! replaced it. Where the
//! entries do not say it, the retry stops as not built: a gated act, which may have passed
//! since; a message that joined a task, whose entry names the task and not the message; an ask;
//! and another act under the id of one that answered with no fact, whose refusal would name
//! that nothing, which a refusal's values do not say.
//!
//! An `apply` whose plan's pass failed recorded the plane's `end` alone, under its key, by an id
//! derived from it (§5): the same apply, of the digest of the plan that `end` ended, is answered
//! with it and no receipt, as it was first; any other act under that id is one under the id of an
//! act that answered with no fact.

use alloc::vec::Vec;

use crate::acts::{Asking, Made, Stated, Taking, is_recorded_under};
use crate::admit::custody;
use crate::admit::entry::{refusal, retried};
use crate::admit::send::{opens, wake};
use crate::saying::send::{Addressed, Send};
use crate::saying::task as read;
use crate::shape::act::{Act, Gated, Opens};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Digest, Entry, Generation, Id, Outcome};
use crate::shape::machine::{Decision, Receipt, Referred, Values};
use crate::shape::parties::{Author, Principal};
use crate::shape::seats::Hold;
use crate::shape::task::Task;
use crate::time::gated;

/// The words of a retry of a gated act, whose answer is what has become of it since.
const GATED: &str = "a retry of a gated act, which may have passed since (§8.1, step 2)";

/// The words of another act under the id of one that answered with no fact: the refusal names
/// what that act refers to (§8.1, step 2), and a refusal's values here say no such nothing.
const NOTHING: &str = "another act under the id of an act that answered with no fact, whose \
                       refusal names what that act refers to";

/// The words of another act under the id of a send under a line, whose refusal would name its set.
const LINED: &str = "a refusal of another act under the id of a send under a line";

/// The fault of a send recorded as making nothing.
const NAMELESS: Fault = Fault("a send recorded of no fact");

/// The fault of the plane's entry under an act's key that is no `end` of a plan.
const FAILED: Fault = Fault("the plane's entry under an act's key that ends no plan");

/// The words of a retry of an ask or an addition to one.
const ASKED: &str = "a retry of an ask, whose set its entry does not say apart";

/// Names the reads a retry rests on, once its act is found recorded: every entry under its id;
/// for a take of a task, the task, which says what the take answered; and for an apply, the plan
/// its seat made under its digest, whose send its answer is read as. A take of a seat asks for the
/// hold its entry names once that is known.
pub fn reads(made: &Made, round: &mut Round<'_>) {
    round.read::<kind::Entries>(made.id.clone());
    // Each is keyed by what the act stated, which is known before its entries are: naming it with
    // them saves `answered` a round that would ask for it alone.
    if let Stated::Take(Taking::Task(id) | Taking::Amendment(id)) = &made.stated {
        round.read::<kind::Task>(id.clone());
    }
    if let (Stated::Apply(digest), Some(seat)) = (&made.stated, &made.seat) {
        round.read::<kind::Plan>((seat.clone(), digest.clone()));
    }
}

/// Returns the verdict of the act `made`, by `principal`, found recorded under its key, whose
/// first entry is `first` (§8.1, step 2; §9, clause 3): as the same act under the same digest, its
/// own entry as recorded and what it answered, appending nothing; otherwise `id_conflict`, with
/// what the act recorded refers to. Where `first` is the plane's `end` that is all an `apply`
/// whose plan's pass failed recorded, as [`failed`] answers.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries under its id, or the task a take names, are not known;
/// [`Stop::NotBuilt`] where what the act answered, or refers to, cannot be read again from its
/// entries, or refers to nothing; and
/// [`Stop::Fault`] where the entries under its id hold none under its key; as [`failed`].
pub fn checks(
    made: &Made,
    principal: &Principal,
    first: &Entry,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    match first.author {
        Author::Plane(_) => return failed(made, first, round),
        Author::Principal {
            principal: _,
            seat: _,
            capacity: _,
            chain: _,
        }
        | Author::Owner(_) => {}
    }
    let key = made.key(principal);
    let entries = round.need::<kind::Entries>(made.id.clone())?;
    let record: Vec<&Entry> = (entries.iter())
        .filter(|entry| is_recorded_under(entry, &key))
        .collect();
    let Some(own) = record.last() else {
        return Err(Stop::Fault(Fault(
            "an entry under an act's key that the entries under its id do not hold",
        )));
    };
    if record.iter().any(|entry| entry.outcome == Outcome::Gated) {
        return Err(Stop::NotBuilt(NotBuilt(GATED)));
    }
    // The act's word is part of what its digest binds (§9, clause 3), and is compared apart as
    // well, so that an act of another word is never answered as this one's retry, whatever a
    // caller's digest leaves out.
    if first.digest != made.digest || own.act != made.stated.recorded() {
        return match refers(own, round)? {
            Some(recorded) => Ok(refusal("id_conflict", None, Values::Recorded(recorded))),
            None => Err(Stop::NotBuilt(NotBuilt(NOTHING))),
        };
    }
    let receipt = answered(made, own, round)?;
    Ok(retried((*own).clone(), receipt))
}

/// Returns the verdict of the act `made` under the key of an `apply` whose plan's pass failed,
/// whose own entry, all it recorded, is the plane's `end`, `own` (§5; §8.1, step 2): as the same
/// apply, of the digest of the plan that `end` ended, `own` again with no receipt, appending
/// nothing; any other act stops as not built, its refusal naming what that apply answered, which
/// is nothing. The `end` carries no digest of the apply, so the same apply is the act of the same
/// word stating the same plan: all an apply's digest binds beyond its key, its capacity aside,
/// which no apply admitted names.
///
/// # Errors
///
/// [`Stop::Ask`] where the gated act the `end` ended is not known; [`Stop::NotBuilt`] for another
/// act; [`Stop::Fault`] for an `end` that names no plan.
fn failed(made: &Made, own: &Entry, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    let ended = own.effects.first().ok_or(Stop::Fault(FAILED))?;
    let opens = match round.need::<kind::Gated>(ended.fact.clone())? {
        Some(Gated::Waiting(act)) => &act.opens,
        Some(Gated::Passed(act)) => &act.opens,
        Some(Gated::Ended(act)) => &act.opens,
        None => return Err(Stop::Fault(FAILED)),
    };
    let plan = match opens {
        Opens::Plan(plan) => &plan.digest,
        Opens::Send(_) => return Err(Stop::Fault(FAILED)),
    };
    if made.stated == Stated::Apply(plan.clone()) {
        Ok(retried(own.clone(), None))
    } else {
        Err(Stop::NotBuilt(NotBuilt(NOTHING)))
    }
}

/// Returns what the act whose own entry is `own` refers to, as its answer named it: the hold or
/// the task a take took; the task a send to one seat opened, the message of the several copies a
/// send opened with no line, their root (§4.7), or the message that joined one; none for an act
/// that answered with nothing (§8.1, step 2). A send's entry names its message, each task, then
/// its set (§1.1), so a send that opened more than one fact is under a line where the last of
/// them is a set.
///
/// # Errors
///
/// [`Stop::Ask`] where whether a send's last fact is a set is not known; [`Stop::NotBuilt`] for a
/// send under a line, or an ask; [`Stop::Fault`] for an entry of the plane's; as [`joined`].
fn refers(own: &Entry, round: &mut Round<'_>) -> Result<Option<Id>, Stop> {
    match own.act {
        Act::Take => Ok(own.effects.first().map(|effect| effect.fact.clone())),
        Act::Send => match own.effects.as_slice() {
            [_message, task] => Ok(Some(task.fact.clone())),
            [] => Err(Stop::Fault(NAMELESS)),
            [task] => joined(own, &task.fact, round).map(|(message, _)| Some(message)),
            [message, _, .., last] => match round.need::<kind::Set>(last.fact.clone())? {
                Some(_) => Err(Stop::NotBuilt(NotBuilt(LINED))),
                None => Ok(Some(message.fact.clone())),
            },
        },
        Act::Ask => Err(Stop::NotBuilt(NotBuilt(ASKED))),
        Act::Hand
        | Act::Promise
        | Act::Assign
        | Act::Amend
        | Act::Release
        | Act::Refuse
        | Act::Answer
        | Act::Report
        | Act::Attend
        | Act::Cancel
        | Act::Revoke
        | Act::Post
        | Act::Witness
        | Act::Apply
        | Act::Watch
        | Act::Rule
        | Act::Grant
        | Act::Open
        | Act::Redact => Ok(None),
        Act::Reaction(_) => Err(Stop::Fault(Fault(
            "an act's own entry recorded as the plane's reaction",
        ))),
    }
}

/// Returns the message that the send recorded as `own` joined the task `task` with (§4.3), and what
/// was decided of the wake it owed, where it owed one (§8.4, rule 7). Its entry names the task
/// alone, as §1.1's table has it, so the message is found among those the task lists: the one whose
/// source is that act, its id and its author (§9, clause 3). Every message of the task is asked in
/// one round, however many joined it.
///
/// # Errors
///
/// [`Stop::Ask`] where the task or a message of it is not known; [`Stop::Fault`] where the plane
/// has no such task, or no message of it came of the act.
fn joined(own: &Entry, task: &Id, round: &mut Round<'_>) -> Result<(Id, Option<Decision>), Stop> {
    let Some(found) = round.need::<kind::Task>(task.clone())? else {
        return Err(Stop::Fault(Fault(
            "a send recorded as joining a task the plane does not have",
        )));
    };
    let messages = &read::history(found).joined;
    for id in messages {
        round.read::<kind::Message>(id.clone());
    }
    for id in messages {
        let message = round.need::<kind::Message>(id.clone())?;
        let source = message.as_ref().map(|message| &message.envelope.source);
        if source.is_some_and(|source| source.act == own.id && source.author == own.author) {
            return Ok((id.clone(), woken(found, id)));
        }
    }
    Err(Stop::Fault(Fault(
        "a send recorded as joining a task that lists no message of it",
    )))
}

/// Returns what the act `made` answered its author, read again from `own`, its own entry, by the
/// function that made its first answer: a send's tasks and their set, an apply's as the send its
/// plan holds, the hold a take of a seat began, the task a take of one took with how the send that opened it was recorded; nothing for
/// every other act the kernel takes (§13). A send of one task to one seat says again the wake its
/// task keeps, which reads the task; a message that joined a task answers with itself ([`joined`]).
///
/// # Errors
///
/// [`Stop::Ask`] where the task or the hold a take took, or a send's one task, is not known;
/// [`Stop::NotBuilt`] for an ask; [`Stop::Fault`] for a send or a take recorded of nothing, or a
/// take of a task the plane does not have; as [`joined`].
fn answered(made: &Made, own: &Entry, round: &mut Round<'_>) -> Result<Option<Receipt>, Stop> {
    match &made.stated {
        Stated::Send(send) => sent(send, own, round),
        Stated::Apply(digest) => sent(&planned(made, digest, round)?, own, round),
        Stated::Take(Taking::Seat(_)) => match own.effects.first() {
            Some(hold) => Ok(Some(Receipt {
                refers: Referred::One(hold.fact.clone()),
                outcome: None,
                wake: None,
                incarnation: still(own, round.need::<kind::Hold>(hold.fact.clone())?.as_ref()),
            })),
            None => Err(Stop::Fault(Fault("a take of a seat recorded of no hold"))),
        },
        Stated::Take(Taking::Task(id) | Taking::Amendment(id)) => {
            match round.need::<kind::Task>(id.clone())? {
                Some(task) => Ok(Some(custody::receipt(id, task))),
                None => Err(Stop::Fault(Fault(
                    "a take recorded of a task the plane does not have",
                ))),
            }
        }
        Stated::Ask(Asking::Ask(_) | Asking::Addition(_)) => Err(Stop::NotBuilt(NotBuilt(ASKED))),
        Stated::Rule(_)
        | Stated::Report(_)
        | Stated::Answer(_)
        | Stated::Refuse(_)
        | Stated::Cancel(_)
        | Stated::Amend(_)
        | Stated::Attend(_)
        | Stated::Witness(_)
        | Stated::Assign(_)
        | Stated::Release(_)
        | Stated::Revoke(_) => Ok(None),
    }
}

/// Returns what a send, stating `send`, answered where its own entry is `own`: its tasks and their
/// set, read again from its entry by the function that made its first answer, and the wake its one
/// task keeps where it was to one seat; or the message that joined a task ([`joined`]).
///
/// # Errors
///
/// As [`answered`] for a send.
fn sent(send: &Send, own: &Entry, round: &mut Round<'_>) -> Result<Option<Receipt>, Stop> {
    let (message, made_facts) = match own.effects.as_slice() {
        [] => return Err(Stop::Fault(NAMELESS)),
        [task] => {
            let (message, wake) = joined(own, &task.fact, round)?;
            return Ok(Some(Receipt {
                refers: Referred::Message(message),
                outcome: None,
                wake,
                incarnation: None,
            }));
        }
        [message, made_facts @ ..] => (&message.fact, made_facts),
    };
    let mut ids: Vec<Id> = made_facts.iter().map(|made| made.fact.clone()).collect();
    let set = send.set.as_ref().and_then(|_| ids.pop());
    let mut receipt = opens::receipt(message, &ids, set.as_ref(), &send.to);
    if let ([task], None, Addressed::Seat(_)) = (ids.as_slice(), &set, &send.to) {
        let found = round.need::<kind::Task>(task.clone())?;
        receipt.wake = found.as_ref().and_then(|found| woken(found, task));
    }
    Ok(Some(receipt))
}

/// Returns the send that the plan an apply of `digest` names holds, which its retry answers as
/// (§5): the plan its seat made under that digest, in any position, which a plan made again under
/// it replaces with one that holds the same, its digest covering all it holds.
///
/// # Errors
///
/// [`Stop::Ask`] where the plan is not known; [`Stop::Fault`] for an apply made as no seat, or
/// whose plan the plane does not have, since its entry records that it passed.
fn planned(made: &Made, digest: &Digest, round: &mut Round<'_>) -> Result<Send, Stop> {
    let lost = || {
        Stop::Fault(Fault(
            "a retry of an apply whose plan the plane does not have",
        ))
    };
    let seat = made.seat.clone().ok_or_else(lost)?;
    let found = round.need::<kind::Plan>((seat, digest.clone()))?;
    let opens = match found.as_ref().ok_or_else(lost)? {
        Gated::Waiting(act) => &act.opens,
        Gated::Passed(act) => &act.opens,
        Gated::Ended(act) => &act.opens,
    };
    match opens {
        Opens::Plan(plan) => Ok(gated::planned(plan)),
        Opens::Send(_) => Err(lost()),
    }
}

/// Returns the incarnation of `hold` that the take recorded as `own` began or joined, where the
/// hold is at it still: none once the hold ended, or a start whose entry comes after `own` fenced
/// it (§3.3), so that a retry never tells a runtime the incarnation that replaced its own; and none
/// for a hold of a seat with several places, whose token says no start's revision (§3.3, rule 3).
fn still(own: &Entry, hold: Option<&Hold>) -> Option<Generation> {
    match hold {
        Some(Hold::Live(live)) => {
            let began = (live.token.generation, live.token.revision?);
            (began <= (own.generation, own.revision)).then_some(live.generation)
        }
        Some(Hold::Ended(_)) | None => None,
    }
}

/// Returns what a receipt says of the wake that what `of` names owed on `found`, where it owed one.
fn woken(found: &Task, of: &Id) -> Option<Decision> {
    (read::history(found).wakes.iter())
        .find(|arrival| &arrival.of == of)
        .map(|arrival| wake::told(&arrival.wake))
}
