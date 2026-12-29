// SPDX-License-Identifier: Apache-2.0
//! A gated send's pass, and its end without one (§5; §8.1, step 5, run a second time).
//!
//! At its pass the act is read again: the capacity it was made in, at the generation it named,
//! then the repeats guard with the act itself left out, both before the `pass` is recorded; an act
//! that either stops ends with no `pass`, its author told. The rate, the burst and the limit for a pair,
//! which counted it at its admission, add nothing; its turn is not read again, and no budget is.
//! Then the plane's `pass`, and the caps on open tasks, met as its task opens: past the cap of
//! gated tasks, or its author's share of it, the act ends after its `pass`; else its author's own
//! `send` of what it holds, opening its task with the deadline counted from its admission, the
//! parent and the budget its admission fixed, and the turn it stated (§1.1, §1.5, §10), gated
//! where it is past the cap of unattended tasks or the share of it, as at admission (§6.7). That
//! send is work under the hold the act names as its capacity, kept as a send's is (§3.2). A wake
//! its send owed is decided for the task it opens, as at a send's admission (`wake`; §8.4, rule
//! 7). A pass at an address a door serves is not built. An end without a pass releases the draw it
//! held (§1.5).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Stated;
use crate::admit::entry::reaction;
use crate::admit::send::wake;
use crate::admit::task::{self, Order};
use crate::ledger::budget;
use crate::rules::caps::{self, Past};
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self, Sent};
use crate::saying::task as read;
use crate::seats::{region, work};
use crate::shape::act::{Act, Ended, Ending, Gated, Opens, Waiting};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{
    Appended, Budget, Carried, Entry, Fact, Id, Meter, Name, Outcome, Revision, Space, Time,
};
use crate::shape::machine::Reaction;
use crate::shape::parties::{Author, Capacity};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Live, Role, Seat, Worked};
use crate::shape::turn::{Item, Served};
use crate::time::gated;

/// The words of the kinds of fact whose ids the plane makes for the send a pass opens.
const MESSAGE: &str = "message";
const TASK: &str = "task";

/// What a gated act's pass, or its end without one, makes in its step: the act at its new
/// position, the entries in order, every fact they make or move, the act's first, what they serve,
/// and each budget they move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passing {
    /// The gated act, passed or ended.
    pub gated: Gated,
    /// The entries, in the order of their places.
    pub entries: Vec<Entry>,
    /// Each fact they make or move, the gated act first.
    pub facts: Vec<Fact>,
    /// What they serve to each seat's head, in order.
    pub heads: Vec<Served>,
    /// Each budget they move, at its new numbers.
    pub budgets: Vec<Carried>,
    /// The work its pass is under the hold it names as its capacity, where it names one (§3.2).
    pub worked: Option<Worked>,
    /// What a wake granted at its pass appends (§6.7).
    pub measures: Vec<Appended>,
}

/// Names the reads a pass of `waiting` needs: the rules in force, the hold named as its capacity
/// and that hold's role, the ids its send makes and the holds of its address; then, from those,
/// the repeats guard's count besides the act where the guard is in force, the door of each
/// registration at the address, and what the wake its send owes rests on.
pub fn reads(waiting: &Waiting, space: &Space, now: Time, round: &mut Round<'_>) {
    let Ok(opened) = opened(&waiting.opens) else {
        return;
    };
    let rules = round.read::<kind::Rules>((Scope::Space(space.clone()), Act::Send));
    if let Some(Capacity::Hold(id)) = capacity(&waiting.author)
        && let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(id.clone())
    {
        round.read::<kind::Role>(region::of(&live.region).1.clone());
    }
    if let (Some(rules), Some(seat)) = (rules, seat(&waiting.author))
        && guards::met(rules).is_ok_and(|met| met.contains(&Guard::Repeats))
    {
        round.read::<kind::Without>(repeats(waiting, opened, seat, now));
    }
    if let (Some(Ok(lines)), Some(principal)) = (
        rules.map(|rules| caps::lines(rules)),
        crate::parties::principal(&waiting.author),
    ) {
        let to = core::slice::from_ref(&opened.to);
        caps::reads(&lines, principal, to, now, round);
    }
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    let holders = round.read::<kind::Holders>(opened.to.clone());
    for registration in holders
        .into_iter()
        .flatten()
        .filter_map(super::registration)
    {
        round.read::<kind::Door>(registration.clone());
    }
    if let (true, Some(principal)) = (opened.wake, crate::parties::principal(&waiting.author)) {
        wake::reads_at_pass(&opened.to, rules, principal, now, round);
    }
}

/// Returns what the pass of `waiting` makes at `now`, its entries taking the places after
/// `order`'s, each budget of a chain read as `moved` leaves it (§5): its capacity read again, a
/// hold no longer live ending it `capacity_gone`; then the repeats guard, the act itself left out,
/// a message said again ending it `repeat`, which names its one address; else the plane's `pass`, then the caps on open tasks at
/// its address (§6.7): past the cap of gated tasks, or its author's share of it, the act ends
/// refused with that line's code; else its author's `send`, its task gated past the cap of
/// unattended tasks or the share of it, which is work under the hold it names as its capacity,
/// kept as a send's is (§3.2), with the wake its send owed decided (§8.4, rule 7).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a capacity that
/// is no hold named by its id, and for a pass at an address a door serves; [`Stop::Fault`] for an
/// act whose
/// author acted as no seat or is no principal, or a capacity whose role is not declared.
pub fn pass(
    waiting: Waiting,
    space: &Space,
    moved: &[Carried],
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Passing, Stop> {
    let seat = acted(&waiting)?;
    let opens = opened(&waiting.opens)?.clone();
    let bound = match capacity(&waiting.author) {
        None => None,
        Some(Capacity::Hold(id)) => match round.need::<kind::Hold>(id.clone())? {
            Some(Hold::Live(live)) => Some(live),
            Some(Hold::Ended(_)) | None => {
                return end(waiting, Ending::CapacityGone, now, now, moved, order, round);
            }
        },
        Some(Capacity::Seat(_) | Capacity::Grant(_)) => {
            return Err(Stop::NotBuilt(NotBuilt(
                "a gated act's capacity, other than a hold named by its id, read again at its pass",
            )));
        }
    };
    let rules = round.need::<kind::Rules>((Scope::Space(space.clone()), Act::Send))?;
    let met = guards::met(rules).map_err(Stop::NotBuilt)?;
    if met.contains(&Guard::Repeats)
        && guards::past(*round.need::<kind::Without>(repeats(&waiting, &opens, &seat, now))?)
    {
        let repeat = crate::shape::machine::Refusal {
            code: Name("repeat".into()),
            rule: Some(Name(Guard::Repeats.name().into())),
            values: crate::shape::machine::Values::Unattended {
                address: Box::new(opens.to.clone()),
                count: 1,
            },
        };
        return end(
            waiting,
            Ending::Refused(repeat),
            now,
            now,
            moved,
            order,
            round,
        );
    }
    unbuilt(&opens, round)?;
    let principal = crate::parties::principal(&waiting.author).ok_or(Stop::Fault(Fault(
        "a gated act whose author is no principal",
    )))?;
    let to = [&opens.to];
    let capped = match caps::placed(&caps::lines(rules)?, principal, &to, now, round)? {
        Ok(placed) => placed.first().copied().flatten(),
        Err(past) => return refused(waiting, past, moved, order, now, round),
    };
    let worked = match bound {
        Some(live) => Some(work::kept(role(live, round)?, live, now)),
        None => None,
    };
    let owes = opens.wake.then(|| principal.clone());
    let mut passing = passed(waiting, &opens, seat, capped, order, now, round)?;
    passing.worked = worked;
    if let Some(principal) = owes {
        let made = (passing.entries.last()).map_or(Revision(0), |entry| entry.revision);
        wake::opened(&mut passing.facts, (rules, &principal, made), now, round)?;
    }
    Ok(passing)
}

/// Returns what the pass of `waiting` makes where its task is past the cap of gated tasks at its
/// address, or its author's share of it (§5, §6.7): the plane's `pass`, then its end, stating the
/// line's code, with what an end without a pass makes.
///
/// # Errors
///
/// As [`end`].
fn refused(
    waiting: Waiting,
    past: Past,
    moved: &[Carried],
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Passing, Stop> {
    let reacted = reaction(
        Reaction::Pass,
        Declared::default(),
        order.next(),
        now,
        &[&waiting.id],
    );
    let refusal = crate::shape::machine::Refusal {
        code: Name(past.code().into()),
        rule: Some(Name(caps::RULE.into())),
        values: crate::shape::machine::Values::None,
    };
    let ending = Ending::Refused(refusal);
    let mut ended = end(waiting, ending, now, now, moved, order, round)?;
    ended.entries.insert(0, reacted);
    Ok(ended)
}

/// Returns the declaration of the role of the hold a gated act names as its capacity.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a role that is not declared.
fn role<'r>(live: &Live, round: &mut Round<'r>) -> Result<&'r Role, Stop> {
    crate::admit::due::declared(
        live,
        "a capacity at a seat whose role is not declared",
        round,
    )
}

/// Stops a pass as not built where it meets what is not built after its capacity and its repeats:
/// an address where a registration has a door, at which the task it opens would be keyed (§5;
/// §8.4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a door there.
fn unbuilt(opens: &crate::shape::act::Send, round: &mut Round<'_>) -> Result<(), Stop> {
    let holders = round.need::<kind::Holders>(opens.to.clone())?;
    for registration in holders.iter().filter_map(super::registration) {
        if round.need::<kind::Door>(registration.clone())?.is_some() {
            return Err(Stop::NotBuilt(NotBuilt(
                "the pass of a gated send at an address a door serves (§5; §8.4)",
            )));
        }
    }
    Ok(())
}

/// Returns what the pass of `waiting`, made as `seat`, records once it is read again (§1.1, §5):
/// the plane's `pass`, then its author's `send` stating its address and its turn, opening its
/// message and its task, which opened at the act's pass; its task served to its address's head,
/// or, `capped` past a cap, waiting at it with the plane's `gate` stating the line after the send
/// (§6.7); and the draw it held given to its task, the pass drawing nothing.
///
/// # Errors
///
/// [`Stop::Ask`] where an id it makes is not known.
fn passed(
    waiting: Waiting,
    opens: &crate::shape::act::Send,
    seat: Seat,
    capped: Option<Past>,
    order: &mut Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Passing, Stop> {
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let task = round.need::<kind::Made>((Name(TASK.into()), 1))?.clone();
    let reacted = reaction(
        Reaction::Pass,
        Declared::default(),
        order.next(),
        now,
        &[&waiting.id],
    );
    let made = gated::sent(opens);
    let holds = opens.budgets.clone();
    let by = Sent {
        act: waiting.act.clone(),
        author: waiting.author.clone(),
        sender: seat,
        message: message.clone(),
        task: task.clone(),
        budgets: holds.clone(),
        parent: made.parent.clone(),
        stamp: opens.stamp.clone(),
        set: None,
    };
    let mut opening = send::opened(&made, &opens.to, by, now);
    read::parts_mut(&mut opening.task).1.gated = Some(waiting.id.clone());
    let place = order.next();
    let authored = Entry {
        generation: place.generation,
        revision: place.revision,
        time: now,
        author: waiting.author.clone(),
        act: Act::Send,
        declared: Stated::Send(made).declared(),
        id: waiting.act.clone(),
        digest: waiting.digest.clone(),
        outcome: Outcome::Admitted,
        effects: vec![message.into(), task.clone().into()],
    };
    let budgets = holds
        .iter()
        .flat_map(|given| {
            budget::pass(
                budget::given(waiting.id.clone(), given.clone()),
                core::slice::from_ref(&task),
                given.amount,
            )
        })
        .collect();
    let passed = Gated::Passed(gated::passed(waiting, now));
    let mut entries = vec![reacted, authored];
    let (task, heads) = match capped {
        None => (opening.task, vec![opening.served]),
        Some(past) => {
            let declared = Declared {
                said: vec![Said::Name(Name(past.code().into()))],
                ..Declared::default()
            };
            entries.push(reaction(
                Reaction::Gate,
                declared,
                order.next(),
                now,
                &[&task],
            ));
            (send::gated(opening.task).map_err(Stop::Fault)?, Vec::new())
        }
    };
    Ok(Passing {
        facts: vec![
            Fact::Gated(passed.clone()),
            Fact::Message(opening.message),
            Fact::Task(task),
        ],
        gated: passed,
        entries,
        heads,
        budgets,
        worked: None,
        measures: Vec::new(),
    })
}

/// Returns what the end of `waiting` without a pass makes, by `ending` at `at`, in a step at `now`
/// whose entries take the places after `order`'s, each budget of a chain read as `moved` leaves it
/// (§5, §1.5): the plane's `end`, due at `at`, stating how it ended; the act ended; an `ending`
/// served to its author's seat; and the draw it held released, with any overrun that follows.
///
/// # Errors
///
/// [`Stop::Ask`] where a budget of a chain is not known; [`Stop::Fault`] for a budget it holds that
/// the store does not keep, or an act whose author acted as no seat.
pub fn end(
    waiting: Waiting,
    ending: Ending,
    at: Time,
    now: Time,
    moved: &[Carried],
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Passing, Stop> {
    let seat = acted(&waiting)?;
    let mut end = reaction(
        Reaction::End,
        Declared {
            said: vec![Said::Name(Name(gated::word(&ending).into()))],
            ..Declared::default()
        },
        order.next(),
        now,
        &[&waiting.id],
    );
    end.outcome = Outcome::Applied { due: at };
    let meters: Vec<Meter> = held(&waiting.opens)
        .iter()
        .map(|given| given.meter.clone())
        .collect();
    let released = task::budgets::ending(&waiting.id, &meters, moved, round)?;
    let mut entries = vec![end];
    entries.extend(task::budgets::overruns(&released.overruns, now, order));
    let served = Served {
        seat,
        word: Item::Ending,
        fact: waiting.id.clone(),
    };
    let ended: Ended = gated::ended(waiting, at, ending);
    let mut facts = vec![Fact::Gated(Gated::Ended(ended.clone()))];
    facts.extend(task::budgets::carriers(&released.overruns, round)?);
    Ok(Passing {
        gated: Gated::Ended(ended),
        entries,
        facts,
        heads: vec![served],
        budgets: released.budgets,
        worked: None,
        measures: Vec::new(),
    })
}

/// The key of the repeats guard's count at the pass of `waiting`, made as `seat`, at `now`: its
/// group, the act itself left out (§5, §6.7).
fn repeats(
    waiting: &Waiting,
    opened: &crate::shape::act::Send,
    seat: &Seat,
    now: Time,
) -> (
    crate::shape::ledger::Measure,
    Vec<crate::shape::ledger::Grouped>,
    Time,
    Id,
) {
    (
        guards::repeats(),
        guards::group(seat, &opened.to, &opened.content, None),
        now,
        waiting.id.clone(),
    )
}

/// Returns the send a gated act opens at its pass.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a plan, whose pass is its author's `apply` (§5).
const fn opened(opens: &Opens) -> Result<&crate::shape::act::Send, Stop> {
    match opens {
        Opens::Send(send) => Ok(send),
        Opens::Plan(_) => Err(Stop::NotBuilt(NotBuilt(
            "the pass of a plan, at its author's `apply` (§5)",
        ))),
    }
}

/// Returns the budget a gated act holds while it waits, on each meter (§1.5): a plan holds none,
/// since a plan that states a budget is not built.
const fn held(opens: &Opens) -> &[Budget] {
    match opens {
        Opens::Send(send) => send.budgets.as_slice(),
        Opens::Plan(_) => &[],
    }
}

/// Returns the capacity an act's author named, where it named one.
const fn capacity(author: &Author) -> Option<&Capacity> {
    match author {
        Author::Principal {
            principal: _,
            seat: _,
            capacity,
            chain: _,
        } => capacity.as_ref(),
        Author::Owner(_) | Author::Plane(_) => None,
    }
}

/// Returns the seat a gated act's author acted as, whose head is told how it ends.
///
/// # Errors
///
/// [`Stop::Fault`] for an act whose author acted as no seat.
fn acted(waiting: &Waiting) -> Result<Seat, Stop> {
    seat(&waiting.author).cloned().ok_or(Stop::Fault(Fault(
        "a gated act whose author acted as no seat",
    )))
}

/// Returns the seat an act's author acted as, where it acted as one.
const fn seat(author: &Author) -> Option<&Seat> {
    match author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => Some(seat),
        Author::Owner(_) | Author::Plane(_) => None,
    }
}
