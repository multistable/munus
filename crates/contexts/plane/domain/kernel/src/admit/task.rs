// SPDX-License-Identifier: Apache-2.0
//! What every act on a task shares (§4.4, §4.5, §8.1): the seat it is made as, attended; what
//! falls due on its chain, on every hold of the task's seat it holds and on the task, recorded
//! first and in that order (step 4; §8.2); the hold of the task's seat its author holds, its
//! registration at an agent's seat or a binding its seat holds of a seat that parties hold, one
//! that survives what fell due,
//! with the work an act under that hold keeps (§3.2); how it stands to the task; its
//! author, in the capacity of the task's seat where that is another; and what an ending moves,
//! with the plane's entries that follow it.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{reaction, refused};
use crate::admit::send::sight::{Seer, Thread};
use crate::ledger::order::next;
use crate::parties::acting::{self, Attending};
use crate::saying::ending;
use crate::saying::on::{self, Stands};
use crate::saying::task;
use crate::seats::work;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Carried, Entry, Fact, Id, Name, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::{Author, Capacity, Principal};
use crate::shape::seats::{Hold, Live, Seat, Worked};
use crate::shape::task::{Ending, Task};
use crate::shape::turn::Served;

/// The words of an act on a task, a set, a message, a turn or a cost admitted after the end of
/// one registration by which its author attended the seat it acts as, while another survives.
const OUTLIVED: &str = "an act on a task, a set, a message, a turn or a cost whose author's \
                        registration of the seat it acts as ended on its way while another that \
                        covers the seat survives";

pub mod budgets;
pub mod covered;
pub mod fallen;
pub mod holding;
pub mod set;

use crate::admit::task::budgets::{carriers, overruns};
use crate::admit::task::fallen::{chained, expire, named};

/// An act on a task as admission finds it: who makes it, as which seat, under which registration,
/// the task as what fell due on its way leaves it, the hold of its seat that the author holds, how
/// the author stands to it, the author its entries record, and what fell due.
#[derive(Clone, Debug)]
pub struct On<'a> {
    /// The principal.
    pub principal: &'a Principal,
    /// The seat it acts as, an agent's.
    pub seat: &'a Seat,
    /// The registration by which it attends that seat.
    pub registration: &'a Live,
    /// The task, as what fell due on the act's way leaves it.
    pub task: Task,
    /// The hold of the task's seat its author holds, where it holds one.
    pub hold: Option<&'a Live>,
    /// What the plane keeps of an act admitted under that hold, whatever its role's lease: work
    /// under it, which breaks the silence of a lease that work breaks (§3.2).
    pub worked: Option<Worked>,
    /// How the author stands to the task.
    pub stands: Stands,
    /// The author its entries record.
    pub author: Author,
    /// What fell due on the act's way, which its verdict carries first (§8.1, step 4).
    pub fallen: due::Fallen,
}

/// Names the reads an act on the task `id` needs once its id is looked up: the chain at the seat
/// it is made as, its role and what falls due on its registration, the task and the revision; and
/// once the task is known, the copies its message opened where nobody holds it, for a take the act
/// may land (§4.7), what a copy under a line needs of its set, and, where its seat is another, the
/// holds of the seat it is made as, the task seat's role, and what falls due on each hold among
/// them that covers the task's seat.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    due::chained(made, principal, round);
    let found = round.read::<kind::Task>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found
        && task::open(found)
        && task::custody(found).is_none()
    {
        round.read::<kind::Copies>(task::message(found).clone());
    }
    if let Some(Some(found)) = found {
        set::reads(found, round);
    }
    if let Some(Some(found)) = found
        && task::to(found) != seat
    {
        let to = task::to(found).clone();
        let role = round.read::<kind::Role>(to.role.clone());
        let held = round.read::<kind::Held>(seat.clone());
        if let (Some(Some(role)), Some(held)) = (role, held) {
            let covering: Vec<Hold> = (held.iter())
                .filter(|hold| match hold {
                    Hold::Live(live) => crate::seats::region::covers(&live.region, &to),
                    Hold::Ended(_) => false,
                })
                .cloned()
                .collect();
            due::reads(role, &covering, round);
        }
    }
}

/// Makes the checks every act on the task `id` shares, in §8.1's order, and returns what it finds,
/// or the act's refusal: the seat it is made as, attended (§2, step 3; `not_holder`); what falls
/// due on the author's registrations and on every hold of the task's seat its seat holds, in the
/// order of their takes, then on the task (step 4; §8.2), an author none of whose registrations
/// survives refused `not_holder` with those ends and the task's own; and the hold of the task's
/// seat, the registration it is made under ([`standing`]) or a binding still live, with the work an
/// act under it keeps.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act on a
/// task in a capacity it names, for a task that does not exist, and as [`standing`];
/// [`Stop::Fault`] for a seat whose role is not declared.
pub fn on<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<On<'a>, crate::shape::ask::Verdict>, Stop> {
    let attending = match acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let seat = attending.seat();
    let at = *round.need::<kind::Revision>(())?;
    let mut fallen = chained(&attending, at, now, round)?;
    let found = named(id, &fallen, round)?;
    let attending = match standing(&attending, &fallen)? {
        Ok(attending) => attending,
        Err(code) => {
            let seer = Seer {
                principal,
                space: &made.space,
                seat,
                at,
                now,
            };
            let fallen = seer.rests(&attending.registrations(), Thread::Task(&found), round)?;
            let found = named(id, &fallen, round)?;
            let (_, fallen) = expire(found, fallen, at, now, round)?;
            return Ok(Err(fallen.carried(refused(code, None))));
        }
    };
    let to = task::to(&found).clone();
    let (hold, worked) = if to == *seat {
        let registration = attending.registration();
        let role = declared(seat, round)?;
        (
            Some(registration),
            Some(work::kept(role, registration, now)),
        )
    } else {
        let lives = covered::covering(seat, &[&to], round)?;
        fallen = covered::brought(&lives, fallen, at, now, round)?;
        match covered::chosen(&lives, &to, &fallen) {
            Some(binding) => {
                let role = declared(&to, round)?;
                (Some(binding), Some(work::kept(role, binding, now)))
            }
            None => (None, None),
        }
    };
    let found = named(id, &fallen, round)?;
    let (found, fallen) = expire(found, fallen, at, now, round)?;
    let stands = on::stands(&found, principal, seat, hold);
    Ok(Ok(On {
        principal,
        seat,
        registration: attending.registration(),
        task: found,
        hold,
        worked,
        stands,
        author: Author::Principal {
            principal: principal.clone(),
            seat: seat.clone(),
            capacity: (to != *seat).then(|| Capacity::Seat(to.clone())),
            chain: Vec::new(),
        },
        fallen,
    }))
}

/// Names the reads of the seat an act is made as: the chain there, in no capacity, its role and
/// its holders.
pub fn seat_reads(made: &Made, principal: &Principal, round: &mut Round<'_>) {
    if let Some(seat) = &made.seat {
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        round.read::<kind::Role>(seat.role.clone());
        round.read::<kind::Holders>(seat.clone());
    }
}

/// Returns the author of an act made as a seat, in no capacity it names, and under the hold it
/// says, which [`standing`] judges, where it attends that seat, or the act's refusal `not_holder`
/// (§2; §8.1, step 3).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity it names.
pub fn acting<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    round: &mut Round<'r>,
) -> Result<Result<Attending<'a>, crate::shape::ask::Verdict>, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in a capacity it names, on a task or a turn",
        )));
    }
    let Some(seat) = made.seat.as_ref() else {
        return Ok(Err(refused("not_holder", None)));
    };
    match attends(principal, seat, round)? {
        Some(attending) => Ok(Ok(attending.under(made.under.as_ref()))),
        None => Ok(Err(refused("not_holder", None))),
    }
}

/// Returns the author that `principal` is as `seat`, where it attends it (§2; §8.1, step 3),
/// knowing every registration of `principal` that covers the seat. What falls due on them is its
/// caller's to record, where the caller is an act (step 4), and [`standing`] then says which it
/// is made under.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a chain at a seat
/// whose role is not declared, or not among the seat's holders (`acting::made_as`).
pub fn attends<'a, 'r: 'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    round: &mut Round<'r>,
) -> Result<Option<Attending<'a>>, Stop> {
    let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
    let role = round.need::<kind::Role>(seat.role.clone())?;
    let holders = round.need::<kind::Holders>(seat.clone())?;
    let Some(attending) = acting::made_as(principal, seat, found.as_ref(), holders)? else {
        return Ok(None);
    };
    if role.is_none() {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    Ok(Some(attending))
}

/// Returns `attending` made under the registration that survives `fallen`, what fell due on an
/// act's way (§3.1; §8.1, step 4): the one it was made under, where none ended; or the code the
/// act is refused, `not_holder` where every registration by which its author attended the seat
/// ended, or the hold it says it is made under is none of those left, and `superseded` where that
/// hold has started again since ([`Attending::standing`]).
///
/// # Errors
///
/// [`Stop::NotBuilt`] where one ended and another survives: an act on a task, a set, a message, a
/// turn or a cost is admitted there after that end, which its decider does not place its entries
/// after.
pub fn standing<'a>(
    attending: &Attending<'a>,
    fallen: &due::Fallen,
) -> Result<Result<Attending<'a>, &'static str>, Stop> {
    let standing = attending.standing(|id| fallen.ended(id));
    let ended = |live: &&Live| fallen.ended(&live.id);
    if standing.is_ok() && attending.registrations().iter().any(ended) {
        return Err(Stop::NotBuilt(NotBuilt(OUTLIVED)));
    }
    Ok(standing)
}

/// Returns the declaration of the role of `seat`.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a seat whose role is not declared.
pub(crate) fn declared<'r>(
    seat: &Seat,
    round: &mut Round<'r>,
) -> Result<&'r crate::shape::seats::Role, Stop> {
    round
        .need::<kind::Role>(seat.role.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault("a seat whose role is not declared")))
}

/// The places in the order that one step's entries take, one after another from the revision its
/// answers were read at (§1.1).
#[derive(Clone, Copy, Debug)]
pub struct Order(pub Bookmark);

impl Order {
    /// Returns the place the next entry takes, and moves past it.
    pub const fn next(&mut self) -> Bookmark {
        self.0 = next(self.0);
        self.0
    }
}

/// What a task's ending makes in its step (§1.5, §4.5, §4.7): the task closed, what it serves, what
/// it moves of each budget, and the plane's entries that follow, with the facts they name.
#[derive(Clone, Debug)]
pub struct Ends {
    /// The task, closed.
    pub task: Task,
    /// What it serves to seats' heads: an `ending` to its sender; for a copy under a line, none,
    /// but its set's one `ending` to the set's sender where the ending closes the set.
    pub served: Vec<Served>,
    /// What it moves of each budget, and what each copy its set's close ends moves.
    pub budgets: Vec<Carried>,
    /// The plane's entries that follow its end: each overrun it records; then, where it closes its
    /// set, the `close` and the end of each copy the close ends, each with its overruns.
    pub follows: Vec<Entry>,
    /// Each fact those entries name, as it stands: each task above whose budget records an
    /// overrun; for a copy under a line, its set, and each copy its close ends.
    pub facts: Vec<Fact>,
}

/// Returns what ending `found` with `ending` at `now` makes, the entries that follow taking the
/// places after `order`'s (§1.5, §4.5, §4.7): on each meter on which it carries a budget,
/// `budget::ended` over the chain from its own budget up through ended tasks; and, for a copy under
/// a line, what its ending makes of its set (`set::told`).
///
/// # Errors
///
/// [`Stop::Ask`] where a budget of the chain, or the set of a copy, is not known;
/// [`Stop::NotBuilt`] for a close of a set on which anything waits; [`Stop::Fault`] for a task that
/// has ended, or a budget it carries, or a set, that the store does not keep.
pub fn ends(
    found: &Task,
    ending: Ending,
    now: Time,
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let closed = ending::closed(found.clone(), ending, now).map_err(Stop::Fault)?;
    closing(found, closed, now, &[], order, round)
}

/// Returns what ending `found` as `closed` makes in a step at `now`, as [`ends`] says, each budget
/// of a chain read as `moved` leaves it where an earlier end of the same step moved it: every
/// ending of a task passes here.
///
/// # Errors
///
/// As [`ends`].
pub fn closing(
    found: &Task,
    closed: Task,
    now: Time,
    moved: &[Carried],
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let ends = alone(found, closed, now, moved, order, round)?;
    set::told(found, ends, now, moved, order, round)
}

/// Returns what ending `found` as `closed` makes of itself and the budgets above it, as
/// [`closing`] says, and nothing of a set it is a copy under: its overruns, and an `ending` to its
/// sender where it is owed to a seat. Each task whose budget records an overrun is carried as it
/// stands, and none is `found` itself: the ending's chain starts at `found`'s own budget
/// (`budgets::chain`), but the ending changes neither what that budget has used nor what it allots,
/// so it never newly passes it; `found`'s own overrun is recorded by the cost, or the ending of a
/// task below it, that passed it (`budgets::ending`).
///
/// # Errors
///
/// As [`ends`].
pub fn alone(
    found: &Task,
    closed: Task,
    now: Time,
    moved: &[Carried],
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let step = budgets::ending(task::id(found), &ending::budgeted(found), moved, round)?;
    let entries = overruns(&step.overruns, now, order);
    Ok(Ends {
        served: ending::served(&closed).into_iter().collect(),
        task: closed,
        budgets: step.budgets,
        follows: entries,
        facts: carriers(&step.overruns, round)?,
    })
}

/// Returns the plane's entry for a task's ending that its custodian's act made true, at the next
/// place after `order`'s (§4.5, §8.2): `end`, stating the ending's word.
#[must_use]
pub fn ended(found: &Id, ending: Ending, now: Time, order: &mut Order) -> Entry {
    reaction(
        Reaction::End,
        Declared {
            said: vec![Said::Name(Name(ending::word(ending).into()))],
            ..Declared::default()
        },
        order.next(),
        now,
        &[found],
    )
}
