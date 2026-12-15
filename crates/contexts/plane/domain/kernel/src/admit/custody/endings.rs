// SPDX-License-Identifier: Apache-2.0
//! The acts by which a task's holder ends it (§4.3, §4.5, §8.1): an `answer`, which joins the task
//! as a message to its sender and completes it, a `refuse` by the seat addressed, and a `release`,
//! which gives the task back to its seat and ends the holder's part. Each stands
//! on what `custody` finds of the act.

use alloc::{vec, vec::Vec};

use crate::acts::Made;
use crate::admit::custody::{
    After, Lands, acted, acting, completed, named, set_aside, unless_ended, verdict,
};
use crate::admit::entry::{refused, stating};
use crate::admit::task::{self, On, Order};
use crate::saying::on::{self, Refuse};
use crate::saying::send::{self, Saying};
use crate::saying::task as read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id, Name, Time};
use crate::shape::parties::{Party, Principal};
use crate::shape::task::{By, Ending};
use crate::shape::turn::{Item, Served};

/// The word of a message, the kind of fact whose id the plane makes for an answer.
const MESSAGE: &str = "message";

/// Names every read an answer needs once its id is looked up: what every act on a task needs,
/// and the id of the message it leaves.
pub fn answer_reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    task::reads(made, principal, id, round);
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
}

/// Makes an `answer` of a task and returns its verdict (§4.3, §4.5): a joined message that also
/// discharges, served to the sender as `joined`, which completes the task by `answer`, and the
/// plane's `end` follows; an answer after the task ended, made as the seat its author held it as,
/// or as a seat that holds the task's seat, is recorded as late, as that seat, and counts for
/// nothing, and, for a copy under a line, its principal is kept in its set's tally as late, whether
/// the set is open or closed (§4.7).
///
/// # Errors
///
/// As [`task`]; and [`Stop::Ask`] where the set of a copy answered late is not known,
/// [`Stop::Fault`] where the store keeps none.
pub fn answer(
    made: &Made,
    id: &Id,
    on: On<'_>,
    mut order: Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    // A late answer is recorded as the seat its author held the task as, or as one that holds its
    // seat (§8.1).
    let after = match on.hold {
        Some(_) => After::Late,
        None if on::ever_held_as(&on.task, on.principal, on.seat) => After::Late,
        None => After::Refused,
    };
    let lined = read::history(&on.task).set.as_ref().map(|set| {
        let fallen = on.fallen.set(set).cloned();
        (set.clone(), fallen, on.principal.clone())
    });
    let answering = unless_ended(made, on, after, now, &mut order, round)?;
    let acting = match answering {
        Ok(answering) => answering,
        Err(mut late_or_refused) => {
            if let (Some((set, fallen, principal)), Ok(_)) = (lined, &late_or_refused.act) {
                let found = match fallen {
                    Some(found) => found,
                    None => task::set::kept(&set, round)?,
                };
                let late = crate::saying::set::late(found, &principal);
                late_or_refused.facts.push(Fact::Set(late));
            }
            return Ok(late_or_refused);
        }
    };
    let Some(Party::Seat(sender)) = read::sender(read::envelope(&acting.task)).cloned() else {
        return Err(Stop::NotBuilt(NotBuilt(
            "an answer to a sender that is no seat",
        )));
    };
    let entry = stating(
        made,
        acting.on.author.clone(),
        named(&Name("answer".into())),
        order.next(),
        now,
        &[id],
    );
    let message_id = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let saying = Saying {
        act: &made.id,
        author: &acting.on.author,
        from: acting.on.seat,
        to: &sender,
        about: Some(id),
    };
    let message = send::message(
        &saying,
        message_id.clone(),
        Some(Name(crate::saying::ending::ANSWER.into())),
        made.digest.clone(),
        now,
    );
    let mut worked = acted(acting.task, &acting.on, &entry);
    read::parts_mut(&mut worked)
        .1
        .joined
        .push(message_id.clone());
    let joined = Served {
        seat: sender,
        word: Item::Joined,
        fact: message_id,
    };
    let mut done = completed(
        acting.landed,
        entry,
        &worked,
        By::Answer,
        vec![joined],
        now,
        &mut order,
        round,
    )?;
    done.facts.insert(0, Fact::Message(message));
    Ok(done)
}

/// Makes a `refuse` of a task and returns its verdict (§4.5): a reason of none of the three
/// classes is refused `reason_class`; the custodian refuses, and at an agent's seat a runtime that
/// does not hold it lands the take first; at a seat that parties hold only a holder that has taken
/// the task may refuse it. The refusal's own entry ends the task, as the seat addressed.
///
/// # Errors
///
/// As [`task`].
pub fn refuse(
    made: &Made,
    refuse: &Refuse,
    on: On<'_>,
    mut order: Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(reason) = crate::saying::ending::reason(refuse.reason.as_ref()) else {
        return Ok(refused("reason_class", None));
    };
    // A task that has ended has no custodian, and no take lands on it: the refusal of it is
    // `not_custodian`, as `on::stands` says.
    let acting = match acting(made, on, Lands::AtAnAgentsSeat, now, &mut order, round)? {
        Ok(acting) => acting,
        Err(refusal) => return Ok(refusal),
    };
    let ending = Ending::Refused(reason);
    let entry = stating(
        made,
        acting.on.author.clone(),
        named(&Name(crate::saying::ending::word(ending).into())),
        order.next(),
        now,
        &[&refuse.task],
    );
    let ends = task::ends(&acting.task, ending, now, &mut order, round)?;
    let mut done = verdict(
        acting.landed,
        entry,
        vec![Fact::Task(ends.task)],
        ends.served,
        None,
    );
    done.follows = ends.follows;
    done.facts.extend(ends.facts);
    done.budgets = ends.budgets;
    Ok(done)
}

/// Makes a `release` of a task by its holder and returns its verdict (§4.4, §4.5): its custodian
/// gives the task back to its seat, and a holder of its seat that nobody holds it for lands the
/// take first; anyone else, or on a task that has ended, is refused `not_custodian`. The release
/// counts once towards the line of releases, and the one that meets it sets the task aside in the
/// step that records it (§4.5): the plane's `set aside` follows the release's entry, a reaction on
/// the fact the act names committed in the act's step (§8.2), and the task's `aside` is served to
/// its sender and the scope's `owner` seat.
///
/// # Errors
///
/// As [`answer`]; and [`Stop::NotBuilt`] for the release that meets the line of a task whose scope
/// has no `owner` seat the kernel names.
pub fn release(
    made: &Made,
    id: &Id,
    on: On<'_>,
    mut order: Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let giving = match unless_ended(made, on, After::Refused, now, &mut order, round)? {
        Ok(giving) => giving,
        Err(refusal) => return Ok(refusal),
    };
    let entry = stating(
        made,
        giving.on.author.clone(),
        crate::shape::envelope::Declared::default(),
        order.next(),
        now,
        &[id],
    );
    let worked = acted(giving.task, &giving.on, &entry);
    let released = crate::saying::custody::released(worked, now).map_err(Stop::Fault)?;
    let (follows, told) = if released.aside {
        let (set_aside, told) = set_aside(&released.task, now, &mut order)?;
        (vec![set_aside], told)
    } else {
        (Vec::new(), Vec::new())
    };
    let mut done = verdict(
        giving.landed,
        entry,
        vec![Fact::Task(released.task)],
        told,
        None,
    );
    done.follows = follows;
    Ok(done)
}
