// SPDX-License-Identifier: Apache-2.0
//! A take by an act (§4.4; §8.4, rules 3 and 4): the runtime takes a task handed at its door by a
//! reply there or by any act on it, and either take ends the hand. An act that lands the take of a
//! task, or is the take of it, so ends the hand outstanding for that task at the door of the
//! registration it is taken under, in the act's own step, as the reply `taken` would, and makes
//! what waits under that door due again, so that the door hands the next task at once. A reply
//! that comes after finds no hand outstanding, and decides nothing. A hand ended so is never
//! charged to the door: it was not left unanswered.

use alloc::vec::Vec;

use super::queue::requeue;
use crate::saying::task;
use crate::seats::door;
use crate::shape::act::Act;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::hand::Reply;
use crate::shape::ledger::{Fact, Id, Time};
use crate::shape::task::Task;

/// Returns `verdict` with the hand outstanding for each task its act takes ended at its door: the
/// take it lands first, or the act itself where it is a take of a task. A task taken under a
/// registration whose door has no hand outstanding for it is left as it is.
///
/// # Errors
///
/// [`Stop::Ask`] where the door's hands, or what `queue::requeue` rests on, are not known.
pub fn ended(mut verdict: Verdict, now: Time, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    let Ok(act) = &verdict.act else {
        return Ok(verdict);
    };
    if verdict.retried {
        return Ok(verdict);
    }
    let taken: Vec<Id> = (verdict.landed.iter())
        .chain((act.act == Act::Take).then_some(act))
        .filter_map(|take| take.effects.first())
        .map(|effect| effect.fact.clone())
        .collect();
    for id in taken {
        let Some(found) = (verdict.facts.iter().rev())
            .filter_map(task::of)
            .find(|found| *task::id(found) == id)
            .cloned()
        else {
            continue;
        };
        let Some(registration) = source(&found).cloned() else {
            continue;
        };
        let mut hands = round.need::<kind::Hands>(registration.clone())?.clone();
        let Some(hand) = (hands.outstanding.iter())
            .find(|hand| hand.task == id)
            .cloned()
        else {
            continue;
        };
        hands
            .outstanding
            .retain(|outstanding| outstanding.id != hand.id);
        let last = door::ended(&hand, now, Some(Reply::Taken));
        let stepped: Vec<Task> = (verdict.facts.iter().filter_map(task::of))
            .cloned()
            .collect();
        let keys = [last.key.clone()];
        let ended = [last];
        let requeued = requeue(
            &registration,
            (hands, &ended),
            &keys,
            (&stepped, &[]),
            now,
            round,
        )?;
        for waiting in requeued.moved {
            if !(verdict.facts.iter())
                .any(|fact| task::of(fact).is_some_and(|was| task::id(was) == task::id(&waiting)))
            {
                verdict.facts.push(Fact::Task(waiting));
            }
        }
        verdict.doors.retain(|(door, _)| *door != registration);
        verdict.doors.push((registration, requeued.hands));
        verdict.ended.extend(ended);
    }
    Ok(verdict)
}

/// Returns the hold a task's custody was taken under, as `found` stands: its custody's, while it
/// is held; else its last former custody's, as for a task the act took and ended in one step.
fn source(found: &Task) -> Option<&Id> {
    task::custody(found)
        .or_else(|| {
            task::history(found)
                .formers
                .last()
                .map(|former| &former.custody)
        })
        .map(|custody| &custody.source)
}
