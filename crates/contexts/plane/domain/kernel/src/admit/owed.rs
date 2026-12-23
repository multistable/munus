// SPDX-License-Identifier: Apache-2.0
//! The acts of the party a task is owed to, and of an authority (§4.5, §7, §8.1): a `cancel` and
//! an `amend` by its sender, and an `assign` that offers again a task set aside, a redrive; a
//! `cancel` of the root of several copies is in `root`, and one of copies under a line, which
//! names their set, in `set`.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{refused, stating};
use crate::admit::send::guarded::on_messages;
use crate::admit::send::sight::{Seer, Thread};
use crate::admit::task::{self, Order, fallen};
use crate::parties::acting::Attending;
use crate::rules::guards;
use crate::rules::messages::{self, Sent};
use crate::saying::amend::{self, Amend, Amended};
use crate::saying::custody;
use crate::saying::send::{self, Saying};
use crate::saying::task as read;
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Fact, Id, Name, Time};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;
use crate::shape::task::{Canceled, Ending, Task};

/// The word of a message, the kind of fact whose id the plane makes for an amendment's message.
const MESSAGE: &str = "message";

pub mod owner;
pub mod root;
pub mod set;

/// Names every read an act of a task's sender made as a seat needs once its id is looked up: the
/// chain at the seat it is made as, its role and what falls due on its registration, the task and
/// the revision; and once the task is known, what a copy under a line needs of its set. One made as
/// no seat is `owner::reads`'s.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    let found = round.read::<kind::Task>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found {
        task::set::reads(found, round);
    }
}

/// Names every read an amendment needs once its id is looked up: what every act of a task's
/// sender needs, the rules that may match and the id of the message it leaves.
pub fn amend_reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    reads(made, principal, id, round);
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
}

/// What a cancel of a root finds before it reads what it names, its message or its set: its author,
/// attending the seat it is made as, the revision its answers are read at, and what fell due on
/// its registration (§8.1, steps 3 and 4).
pub struct Rooting<'a> {
    /// The author, as the seat it is made as.
    pub attending: Attending<'a>,
    /// The revision its answers are read at.
    pub at: Bookmark,
    /// What fell due on its registration.
    pub fallen: due::Fallen,
}

/// Returns what a cancel of a root finds before it reads what it names, or its refusal
/// `not_holder` where its author does not attend the seat it is made as.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity it names and for what falls due on its registration that is not built.
pub fn rooting<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<Rooting<'a>, Verdict>, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let fallen = fallen::chained(&attending, at, now, round)?;
    Ok(Ok(Rooting {
        attending,
        at,
        fallen,
    }))
}

/// Returns what an act made as a seat finds before it reads what it names, as [`rooting`] gives it,
/// or its refusal `not_holder` where its author does not attend the seat it is made as, or its
/// registration ended on the way, with what fell due.
///
/// # Errors
///
/// As [`rooting`].
pub fn attended<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<Rooting<'a>, Verdict>, Stop> {
    let rooted = match rooting(made, principal, now, round)? {
        Ok(rooted) => rooted,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if let Err(code) = task::standing(&rooted.attending, &rooted.fallen)? {
        return Ok(Err(rooted.fallen.carried(refused(code, None))));
    }
    Ok(Ok(rooted))
}

/// What an act of the party a task is owed to finds: its author, the seat it acts as, the task,
/// open, as what fell due on the act's way leaves it, and what did, which its verdict carries,
/// admitted or refused, with the order its entries take after it.
struct Owed<'a> {
    author: Author,
    seat: &'a Seat,
    task: Task,
    fallen: due::Fallen,
    order: Order,
}

/// Makes the checks every act of the party a task is owed to shares, in §8.1's order, and returns
/// what it finds, or its refusal, which carries what fell due on its way: the seat it is made as,
/// attended (`not_holder`); what falls due on its registration and on the task (step 4), an author
/// whose registration ended on the way refused `not_holder`; and then as `checked` says. A task that
/// ended on the way refuses the act; a question of it that went unanswered there does not, and is
/// returned with what it finds. A cancel or an amend made as no seat never comes here: `Admit` sends
/// it to `owner::checks`, the scope's owner's rule.
fn owed<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    act: Act,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<Owed<'a>, Verdict>, Stop> {
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let at = *round.need::<kind::Revision>(())?;
    let fallen = fallen::chained(&attending, at, now, round)?;
    let seat = attending.seat();
    let lapsed = task::standing(&attending, &fallen)?.err();
    let found = fallen::named(id, &fallen, round)?;
    let (found, fallen) = fallen::expire(found, fallen, at, now, round)?;
    if let Some(code) = lapsed {
        return Ok(Err(fallen.carried(refused(code, None))));
    }
    match checked(principal, seat, &found, act)? {
        Some(refusal) => Ok(Err(fallen.carried(refusal))),
        None => Ok(Ok(Owed {
            author: attending.author(&crate::parties::capacity::InCapacity::Alone),
            seat,
            task: found,
            order: Order(fallen.after(at)),
            fallen,
        })),
    }
}

/// Returns the refusal of `act`, a cancel or an amend by the party `found` is owed to, made by
/// `principal` as `seat`, where one refuses it, in the reference model's order: its sender is
/// another principal (`not_owed`); a cancel of a copy under a line, which is owed to the plane and
/// whose root alone its sender cancels (`cancel_the_root`, §4.7); a task that has ended (`closed`).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for an act made as a seat other than the one the task was sent as, and for an
/// amend of an open copy under a line, whose deadline is its set's.
fn checked(
    principal: &Principal,
    seat: &Seat,
    found: &Task,
    act: Act,
) -> Result<Option<Verdict>, Stop> {
    if let Some(refusal) = sent(principal, seat, found)? {
        return Ok(Some(refusal));
    }
    let lined = read::history(found).set.is_some();
    if lined && act == Act::Cancel {
        return Ok(Some(refused("cancel_the_root", None)));
    }
    if !read::open(found) {
        return Ok(Some(refused("closed", None)));
    }
    if lined {
        return Err(Stop::NotBuilt(NotBuilt(
            "an amend of a copy under a line, whose deadline is its set's (§4.7)",
        )));
    }
    Ok(None)
}

/// Returns the refusal of an act of the party `found` is owed to, made by `principal` as `seat`,
/// where its sender is another principal (`not_owed`).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for an act made as a seat other than the one the task was sent as.
fn sent(principal: &Principal, seat: &Seat, found: &Task) -> Result<Option<Verdict>, Stop> {
    if crate::parties::principal(&read::envelope(found).source.author) != Some(principal) {
        return Ok(Some(refused("not_owed", None)));
    }
    if read::sender(read::envelope(found))
        != Some(&crate::shape::parties::Party::Seat(seat.clone()))
    {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a task made as a seat other than the one it was sent as",
        )));
    }
    Ok(None)
}

/// Makes a `cancel` of a task by its sender and returns its verdict (§4.5, §7): its own entry
/// ends the task `canceled`, served to the sender as an `ending`, and what the ending moves of
/// each budget follows.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what it meets
/// that is not built.
pub fn cancel(
    made: &Made,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let found = match owed(made, principal, id, Act::Cancel, now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let mut order = found.order;
    let entry = stating(
        made,
        found.author.clone(),
        crate::admit::custody::named(&Name("canceled".into())),
        order.next(),
        now,
        &[id],
    );
    let ends = task::ends(
        &found.task,
        Ending::Canceled(Canceled::Party),
        now,
        &mut order,
        round,
    )?;
    let mut done =
        crate::admit::entry::admitted(entry, vec![Fact::Task(ends.task)], ends.served, None);
    done.follows = ends.follows;
    done.facts.extend(ends.facts);
    done.budgets = ends.budgets;
    Ok(found.fallen.carried(done))
}

/// Makes an `amend` of a task's deadline by its sender and returns its verdict (§4.2, §7): the
/// same deadline changes nothing and is refused `no_change`; it leaves a message about the task
/// to its address, which meets the rate, the burst and the limit for a pair of its sender's seat
/// and that address, and counts once against each (§6.7); a later deadline holds at once under a
/// new generation, and an earlier one is an offer to its custodian.
///
/// # Errors
///
/// As [`cancel`]; and as the guards on messages for their lines and their sums.
pub fn amend(
    made: &Made,
    amend: &Amend,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let found = match owed(made, principal, &amend.task, Act::Amend, now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let Some(how) = amend::amended(read::deadline(read::envelope(&found.task)), amend.deadline)
    else {
        return Ok(found.fallen.carried(refused("no_change", None)));
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    let counting = Sent {
        principal,
        from: found.seat,
        to: core::slice::from_ref(read::to(&found.task)),
        reach: 1,
    };
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(refusal) = on_messages(&counting, guard, rules, now, round)? {
            return Ok(found.fallen.carried(refusal));
        }
    }
    let counted = messages::counted(&counting);
    let message_id = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let mut order = found.order;
    let entry = stating(
        made,
        found.author.clone(),
        made.stated.declared(),
        order.next(),
        now,
        &[&amend.task, &message_id],
    );
    let saying = Saying {
        act: &made.id,
        author: &found.author,
        from: found.seat,
        to: read::to(&found.task),
        about: Some(&amend.task),
    };
    let message = send::message(&saying, message_id, None, made.digest.clone(), now);
    let amended = match how {
        Amended::AtOnce => amend::holding(found.task.clone(), amend.deadline),
        Amended::Offer => amend::offered(found.task.clone(), amend.deadline),
    };
    let mut verdict = crate::admit::entry::admitted(
        entry,
        vec![Fact::Task(amended), Fact::Message(message)],
        Vec::new(),
        None,
    );
    verdict.measures = counted;
    Ok(found.fallen.carried(verdict))
}

/// Names every read a redrive needs once its id is looked up: the chain at the seat it is made
/// as and every hold that seat holds, where it is made as one, the scope's owner, the task and the
/// revision; and once the task is known, its address's role.
pub fn assign_reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    if let Some(seat) = &made.seat {
        round.read::<kind::Held>(seat.clone());
    }
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    if let Some(Some(found)) = round.read::<kind::Task>(id.clone()) {
        round.read::<kind::Role>(read::to(found).role.clone());
    }
    round.read::<kind::Revision>(());
}

/// Makes an `assign` of a task set aside, a redrive, and returns its verdict (§4.5, §12): the seat
/// it is made as, attended (`not_holder`; the owner may make it as no seat); what falls due on its
/// author's chain and on every hold the seat it is made as holds, by take, then on the task, an
/// author whose registration ended on the way refused `not_holder` (§8.1, step 4; §8.3); a task that
/// does not exist as one its author may not see (`no_such_fact`); then as `redrive` judges it. A
/// redrive offers the task again, and starts both of its counts again.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what it meets
/// that is not built.
pub fn assign(
    made: &Made,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let attending = match &made.seat {
        None => {
            if !owner::owns(made, principal, round)? {
                return Ok(refused("not_holder", None));
            }
            None
        }
        Some(_) => match task::acting(made, principal, round)? {
            Ok(attending) => Some(attending),
            Err(refusal) => return Ok(refusal),
        },
    };
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in a capacity it names, on a task or a turn",
        )));
    }
    let at = *round.need::<kind::Revision>(())?;
    let (author, fallen, lapsed) = match &attending {
        None => (
            Author::Owner(principal.clone()),
            due::Fallen::default(),
            None,
        ),
        Some(attending) => {
            let fallen = fallen::chained(attending, at, now, round)?;
            let lapsed = task::standing(attending, &fallen)?.err();
            let author = attending.author(&crate::parties::capacity::InCapacity::Alone);
            (author, fallen, lapsed)
        }
    };
    let mut fallen = fallen::held(attending.as_ref(), fallen, (at, now), round)?;
    let Some(mut found) = fallen::present(id, &fallen, round)? else {
        return Ok(fallen.carried(refused(lapsed.unwrap_or("no_such_fact"), None)));
    };
    if let (Some(_), Some(attending)) = (lapsed, &attending) {
        let seer = Seer {
            principal,
            space: &made.space,
            seat: attending.seat(),
            at,
            now,
        };
        let rested = seer.rests(&attending.registrations(), Thread::Task(&found), round)?;
        fallen = fallen::held(Some(attending), rested, (at, now), round)?;
        found = fallen::named(id, &fallen, round)?;
    }
    let (found, mut fallen) = fallen::expire(found, fallen, at, now, round)?;
    if let Some(code) = lapsed {
        return Ok(fallen.carried(refused(code, None)));
    }
    let order = Order(at);
    let verdict = redrive(
        made,
        (principal, author),
        &found,
        (order, now),
        &mut fallen,
        round,
    )?;
    Ok(fallen.carried(verdict))
}

/// Returns the verdict of a redrive of `found` by `author`, its entry at the place after `order`'s
/// and what fell due on its way: by the scope's owner, as no seat or any, or by its address's
/// role's declarer, of a task set aside (`not_set_aside`). Anyone else is refused `no_power` where
/// it sees the task as the seat it is made as, its holds brought up to date, and else as one naming
/// an id that names no fact (`no_such_fact`), as one naming nothing is, with the same entries: a
/// stranger learns nothing of which ids name a task (§8.1, step 4 and "Whose before what"; §8.3).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn redrive(
    made: &Made,
    (principal, author): (&Principal, Author),
    found: &Task,
    (mut order, now): (Order, Time),
    fallen: &mut due::Fallen,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let id = read::id(found);
    let declarer = round
        .need::<kind::Role>(read::to(found).role.clone())?
        .as_ref()
        .map(|role| &role.declarer);
    let owns = match &author {
        Author::Owner(_) => true,
        Author::Principal {
            principal: _,
            seat: _,
            capacity: _,
            chain: _,
        }
        | Author::Plane(_) => declarer == Some(principal) || owner::owns(made, principal, round)?,
    };
    let sees = match made.seat.as_ref() {
        Some(seat) => {
            let seer = Seer {
                principal,
                space: &made.space,
                seat,
                at: order.0,
                now,
            };
            seer.task(found, fallen, round)?
        }
        None => true,
    };
    if !owns {
        let code = if sees { "no_power" } else { "no_such_fact" };
        return Ok(refused(code, None));
    }
    let Some(redriven) = custody::redriven(found.clone(), now) else {
        return Ok(refused("not_set_aside", None));
    };
    order = Order(fallen.after(order.0));
    let entry = stating(
        made,
        author,
        crate::admit::custody::named(&Name("redrive".into())),
        order.next(),
        now,
        &[id],
    );
    Ok(crate::admit::entry::admitted(
        entry,
        vec![Fact::Task(redriven)],
        Vec::new(),
        None,
    ))
}
