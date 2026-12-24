// SPDX-License-Identifier: Apache-2.0
//! A send about a fact (§4.3, §8.1): its checks before it is known whether it opens a task, and
//! the joined message, which opens none. What every act on a task shares finds the task it is
//! about and brings it up to date first (step 4); a lookup that missed, the address's role or the
//! fact, is refused; and `saying::joined` says, by the seat it is said as, whether it joins the
//! task. A message that does not join opens a task of its own, as a send to one seat does.
//!
//! A joined message opens no task, so it reads no turn and no parent, and meets neither the
//! repeats guard, nor the caps, nor the guard on hops; it counts once against the rate, the burst
//! and the limit for a pair of the seat it is said as and its address, as any message does, and
//! refuses as they refuse. A budget on it is refused, since nothing carries one (§1.5). Its entry
//! states `about` and names the task alone, as the table of entry forms has it, though it makes
//! the message too (§1.1); it is made in no capacity, as it names none, and the take it lands
//! first is made in the capacity of the task's seat. Its receipt refers to its message.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::acts::{Made, Stated};
use crate::admit::custody::{self, Lands};
use crate::admit::due::Fallen;
use crate::admit::entry::{refused, stating, undeclared_at};
use crate::admit::send::sight::{Seated, Seer, Thread};
use crate::admit::send::wake;
use crate::admit::task::{self, On, Order};
use crate::rules::gate;
use crate::rules::guards;
use crate::rules::messages::{self, Sent};
use crate::saying::{
    joined::{self, Side},
    on::Stands,
    send::{self, Addressed, Saying, Send, Topic},
    task as read,
};
use crate::shape::act::Act;
use crate::shape::ask::{Missed, Missing, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Entry, Fact, Id, Name, Space, Time};
use crate::shape::machine::{Receipt, Referred};
use crate::shape::parties::{Author, Party, Principal};
use crate::shape::rules::Scope;
use crate::shape::saying::Message;
use crate::shape::seats::Seat;
use crate::shape::task::Task;
use crate::shape::turn::{Item, Served};

/// The word of a message, the kind of fact whose id the plane makes for a joined message.
const MESSAGE: &str = "message";

/// Names the reads a send about a fact needs once its id is looked up: what every act on the task
/// it is about needs, the address's role, the rules that may match and the id of its message,
/// and the cards at its address, which say whether it owes a wake; and, where no task has the
/// fact's id, the other facts it may be.
pub fn reads(made: &Made, about: &Id, principal: &Principal, round: &mut Round<'_>) {
    task::reads(made, principal, about, round);
    if let Stated::Send(send) = &made.stated
        && let Addressed::Seat(to) = &send.to
    {
        wake::known(to, round);
    }
    if let Some(None) = round.read::<kind::Task>(about.clone()) {
        round.read::<kind::Message>(about.clone());
        round.read::<kind::Set>(about.clone());
        round.read::<kind::Hold>(about.clone());
        round.read::<kind::Gated>(about.clone());
    }
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
}

/// What the checks of a send about a fact decide before it is known whether it opens a task.
#[derive(Debug)]
pub enum Decided {
    /// It is refused, or it joins a task: its verdict.
    Verdict(Box<Verdict>),
    /// It opens a task of its own, as any send to one seat does, and carries what fell due on its
    /// way, its chain's and what sight of the fact rested on, before its own entries (§8.1, step 4).
    Opens(Fallen),
}

/// Makes the checks of a send to the one seat `to` about the fact `about` that come before it is
/// known whether it opens a task, and returns the verdict where it joins a task or is refused here;
/// what fell due on its way where it opens a task of its own (§4.3; §8.1): the seat it is
/// made as, attended
/// (`not_holder`); what falls due on its chain and on the task, recorded first (step 4); the
/// address's role (`undeclared`); the fact, and a task its author does not see as that seat, as no
/// fact (`no_such_fact`); then, where it joins, its own checks.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Missed`] for a send about a
/// fact that is no task, set or message; [`Stop::NotBuilt`] for a send about a fact in a capacity
/// it names and about a task whose end fell due on its way where it opens a task of its own, and
/// for a joined message that states copies or a line, or meets what is not built.
pub fn checks(
    made: &Made,
    send: &Send,
    to: &Seat,
    topic: &Topic,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Decided, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a send about a fact, in a capacity it names",
        )));
    }
    let about = topic.id();
    let names_a_task = match topic {
        Topic::Message(_) => false,
        Topic::Fact(_) | Topic::Task(_) | Topic::Joins(_) => {
            round.need::<kind::Task>(about.clone())?.is_some()
        }
    };
    if !names_a_task {
        return other(made, to, topic, principal, now, round);
    }
    let on = match task::on(made, principal, about, now, round)? {
        Ok(on) => on,
        Err(refusal) => return Ok(Decided::Verdict(Box::new(refusal))),
    };
    if let Some(refusal) = unseen(&on, to, &made.space, now, round)? {
        return Ok(Decided::Verdict(Box::new(refusal)));
    }
    let Some(side) = joined::side(&on.task, on.seat, on.hold, to) else {
        if let Topic::Joins(_) = topic {
            return Ok(Decided::Verdict(Box::new(apart(&on))));
        }
        if on.fallen.task(about).is_some() {
            return Err(Stop::NotBuilt(NotBuilt(
                "a send about a task whose end fell due on its way, which opens a task of its own",
            )));
        }
        return Ok(Decided::Opens(on.fallen));
    };
    single(send)?;
    let owing = wake::owing(send, round)?;
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    let counting = Sent {
        principal,
        from: on.seat,
        to: core::slice::from_ref(to),
        reach: 1,
    };
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(refusal) = super::guarded::on_messages(&counting, guard, rules, now, round)? {
            return Ok(Decided::Verdict(Box::new(on.fallen.carried(refusal))));
        }
    }
    if gate::waits(rules).map_err(Stop::NotBuilt)?.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a joined message that a rule gates",
        )));
    }
    if !send.budget.is_empty() {
        return Ok(Decided::Verdict(Box::new(
            on.fallen.carried(refused("budget_without_task", None)),
        )));
    }
    let fallen = on.fallen.clone();
    let mut order = Order(on.fallen.after(*round.need::<kind::Revision>(())?));
    let joining = Joining { made, send, about };
    let counted = messages::counted(&counting);
    let mut verdict = match side {
        Side::Sender => by_sender(&joining, on, &mut order, now, round)?,
        Side::Addressed => by_address(&joining, on, &mut order, now, round)?,
    };
    if verdict.act.is_ok() {
        verdict.measures = counted;
    }
    let verdict = wake::joined(verdict, (owing, about), (rules, principal, now), round)?;
    Ok(Decided::Verdict(Box::new(fallen.carried(verdict))))
}

/// Returns the refusal of a send that may only join the task `on` found, and would not (§4.3): the
/// task has ended, its end at a deadline that came on the way among them (`closed`); or it is open,
/// and the send is said as neither of its two parties, or to another seat than the other of them
/// (`not_custodian`). It opens nothing, and records what any refused act does.
fn apart(on: &On<'_>) -> Verdict {
    let code = if read::open(&on.task) {
        "not_custodian"
    } else {
        "closed"
    };
    on.fallen.carried(refused(code, None))
}

/// Stops a message that joins a task and states copies, or a line for them to close by, neither of
/// which a joined message takes (§4.7).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for each.
fn single(send: &Send) -> Result<(), Stop> {
    if send.copies != 1 {
        return Err(Stop::NotBuilt(NotBuilt(
            "a joined message that states copies, which it takes none of (§4.7)",
        )));
    }
    if send.set.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a joined message that states a line, which it takes none of (§4.7)",
        )));
    }
    Ok(())
}

/// A send about a task that joins it: the act, what it states, and the task it is about.
struct Joining<'a> {
    /// The act.
    made: &'a Made,
    /// What it states.
    send: &'a Send,
    /// The task it is about.
    about: &'a Id,
}

/// Returns the refusal of a send to `to` about the task `on` found, before it is known whether it
/// joins: the address's role, not declared (`undeclared`); then a task its author does not see as
/// the seat it is made as, as no fact (`no_such_fact`, §8.3); none where neither refuses.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn unseen(
    on: &On<'_>,
    to: &Seat,
    space: &Space,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    if round.need::<kind::Role>(to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        let refusal = undeclared_at(to, roles);
        return Ok(Some(on.fallen.carried(refusal)));
    }
    let seer = Seer {
        principal: on.principal,
        space,
        seat: on.seat,
        at: *round.need::<kind::Revision>(())?,
        now,
    };
    let seated = if read::to(&on.task) == on.seat || on.hold.is_some() {
        Seated::At
    } else {
        Seated::Away
    };
    if seer.task_by(&on.task, seated, round)? {
        return Ok(None);
    }
    Ok(Some(on.fallen.carried(refused("no_such_fact", None))))
}

/// Returns the verdict of a send to `to` about `topic` where that is no task, or what fell due
/// on its way where it opens a task of its own (§4.3): the seat it is made as, attended; what falls
/// due on its chain and on the holds that sight of the message or set it is about rests on,
/// recorded first, in the order of their takes, an author whose registration ended on the way
/// refused `not_holder` (§8.1, step 4; §8.3); the address's role (`undeclared`); a message or a set
/// it is about opens a task of its own where its author sees it as that seat, and is refused as no
/// fact where it does not; a fact of another kind stops where its refusal is not built
/// ([`Stop::Missed`], what it met a fact no message is about), where the send names a fact by its
/// id alone, and is no fact where it says which kind it names; and no fact at
/// all is `no_such_fact`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Missed`] for a fact that is no
/// task, set or message.
fn other(
    made: &Made,
    to: &Seat,
    topic: &Topic,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Decided, Stop> {
    let about = topic.id();
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Decided::Verdict(Box::new(refusal))),
    };
    let at = *round.need::<kind::Revision>(())?;
    let seer = Seer {
        principal,
        space: &made.space,
        seat: attending.seat(),
        at,
        now,
    };
    let message = match topic {
        Topic::Fact(_) | Topic::Message(_) => round.need::<kind::Message>(about.clone())?.clone(),
        Topic::Task(_) | Topic::Joins(_) => None,
    };
    let (set, untyped) = match (topic, &message) {
        (Topic::Fact(_), None) => (round.need::<kind::Set>(about.clone())?.clone(), true),
        (Topic::Fact(_) | Topic::Task(_) | Topic::Message(_) | Topic::Joins(_), _) => (None, false),
    };
    let thread = match (&message, &set) {
        (Some(message), _) => Some(Thread::Message(message)),
        (None, Some(found)) => Some(Thread::Set(found)),
        (None, None) => None,
    };
    let mut fallen = match thread {
        Some(thread) => seer.rests(&attending.registrations(), thread, round)?,
        None => task::fallen::chained(&attending, at, now, round)?,
    };
    if let Err(code) = task::standing(&attending, &fallen)? {
        let refusal = refused(code, None);
        return Ok(Decided::Verdict(Box::new(fallen.carried(refusal))));
    }
    if round.need::<kind::Role>(to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        let refusal = undeclared_at(to, roles);
        return Ok(Decided::Verdict(Box::new(fallen.carried(refusal))));
    }
    let opens = match (&message, &set) {
        (Some(message), _) => seer.message(message, &mut fallen, round)?,
        (None, Some(found)) => seer.set(found, &mut fallen, round)?,
        (None, None) => {
            if untyped
                && (round.need::<kind::Hold>(about.clone())?.is_some()
                    || round.need::<kind::Gated>(about.clone())?.is_some())
            {
                return Err(Stop::Missed(Missed {
                    missing: Missing::Thread,
                    stop: NotBuilt("a message about a fact that is no task, set or message"),
                }));
            }
            false
        }
    };
    if opens {
        return Ok(Decided::Opens(fallen));
    }
    Ok(no_fact(&fallen))
}

/// The refusal of a send about a fact its author does not see, or about no fact: `no_such_fact`,
/// with what fell due on its author's own facts (§4.3; §8.1, "Whose before what").
fn no_fact(fallen: &Fallen) -> Decided {
    Decided::Verdict(Box::new(fallen.carried(refused("no_such_fact", None))))
}

/// Returns the verdict of a joined message by the task's sender, to its address (§4.3): its entry,
/// its message, the task with the message joined to it and the pause of an open question ended,
/// and `joined` served to the address. A time to reply by on it stops no clock: only a custodian's
/// joined message is a question.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn by_sender(
    joining: &Joining<'_>,
    on: On<'_>,
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let to = read::to(&on.task).clone();
    let said = said(joining, (on.principal, on.seat, &to), order, now, round)?;
    let found = joined::answered(joined::joined(on.task, said.id.clone()), now);
    Ok(admitted(said, None, found, to))
}

/// Returns the verdict of a joined message by a holder of the task's seat, to its sender (§4.3,
/// §4.4): the custodian's, or that of a holder whose act lands the take first, takes the task on,
/// is work under the hold of the task's seat (§3.2), and with a time to reply by is a question,
/// which stops the task's clock; another holder's message, while one holds the task, is no act on
/// it: it is the seat's word, joins the task and waits with it, and takes nothing on. A task that
/// waits at a cap is refused `gated`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take of a task
/// set aside; [`Stop::Fault`] for a taking on of a task that nobody holds.
fn by_address(
    joining: &Joining<'_>,
    on: On<'_>,
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(Party::Seat(sender)) = read::sender(read::envelope(&on.task)).cloned() else {
        return Err(Stop::NotBuilt(NotBuilt(
            "a message about a task whose sender is no seat",
        )));
    };
    if on.stands == Stands::Neither {
        let said = said(joining, (on.principal, on.seat, &sender), order, now, round)?;
        let found = joined::joined(on.task, said.id.clone());
        return Ok(admitted(said, None, found, sender));
    }
    let worked = on.worked.clone();
    let acting = match custody::acting(joining.made, on, Lands::AnyHolder, now, order, round)? {
        Ok(acting) => acting,
        Err(refusal) => return Ok(refusal),
    };
    let between = (acting.on.principal, acting.on.seat, &sender);
    let said = said(joining, between, order, now, round)?;
    let taken = custody::acted(acting.task, &acting.on, &said.entry);
    let mut found = crate::saying::custody::taken_on(taken, now).map_err(Stop::Fault)?;
    found = joined::joined(found, said.id.clone());
    if let Some(by) = joining.send.reply_by {
        found = joined::asked(found, by, (said.entry.revision, now));
    }
    let mut verdict = admitted(said, acting.landed, found, sender);
    verdict.worked = worked;
    Ok(verdict)
}

/// What a joined message records of itself: its entry, the id the plane makes for its message,
/// and the message.
struct Said {
    /// Its entry.
    entry: Entry,
    /// Its message's id.
    id: Id,
    /// Its message.
    message: Message,
}

/// Returns what `joining` records, made by the principal of `between` as its first seat to its
/// second, at the next place of `order` (§1.1, §4.1): its entry, stating `about` and naming the
/// task alone, in no capacity, since it names none (§2); and its message, in the task's thread.
///
/// # Errors
///
/// [`Stop::Ask`] where the id of its message is not known.
fn said(
    joining: &Joining<'_>,
    (principal, from, to): (&Principal, &Seat, &Seat),
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Said, Stop> {
    let Joining { made, send, about } = *joining;
    let author = Author::Principal {
        principal: principal.clone(),
        seat: from.clone(),
        capacity: None,
        chain: Vec::new(),
    };
    let stated = custody::named(&Name("about".into()));
    let entry = stating(made, author.clone(), stated, order.next(), now, &[about]);
    let id = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let saying = Saying {
        act: &made.id,
        author: &author,
        from,
        to,
        about: Some(about),
    };
    let message = send::message(&saying, id.clone(), None, send.content.clone(), now);
    Ok(Said { entry, id, message })
}

/// Returns the verdict of a joined message admitted: the take it landed first, where it landed
/// one, what it records, the task it joined, `joined` served to the other party `to`, and its
/// receipt, its message with no outcome.
fn admitted(said: Said, landed: Option<Entry>, found: Task, to: Seat) -> Verdict {
    custody::verdict(
        landed,
        said.entry,
        vec![Fact::Message(said.message), Fact::Task(found)],
        vec![Served {
            seat: to,
            word: Item::Joined,
            fact: said.id.clone(),
        }],
        Some(Receipt {
            refers: Referred::Message(said.id),
            outcome: None,
            wake: None,
            incarnation: None,
        }),
    )
}
