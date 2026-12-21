// SPDX-License-Identifier: Apache-2.0
//! What a send opens (§4.1, §4.2, §4.7): its shape checked against whom it is to, what a selection
//! is about, its seats or none, their repeats, their number and then its copies, or copies against
//! the seat's places, and then its line; and, with nothing left to wait for, its entry, its message,
//! a task for each copy at its seat or for each address of its selection, each that a cap gates
//! waiting there with the plane's `gate` after the entry, and, under a line, the set its copies
//! close as.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, named_twice, reaction, refusal, refused, stating};
use crate::admit::task::Order;
use crate::ledger::budget;
use crate::ledger::order::next;
use crate::rules::caps::Past;
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self, Addressed, Send, Sent, gated};
use crate::saying::set::{self, Opening};
use crate::saying::{copies, selection, stamp, task};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Budget, Carried, Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::{Reaction, Receipt, Referred, Values};
use crate::shape::parties::{Author, Selection};
use crate::shape::rules::Clause;
use crate::shape::seats::Seat;
use crate::shape::task::{Stamp, Task};
use crate::shape::turn::Served;

/// The words of the kinds of fact whose ids the plane makes for a send: its message, each task it
/// opens, and the set its copies close as under a line.
pub const MESSAGE: &str = "message";
/// See [`MESSAGE`].
pub const TASK: &str = "task";
/// See [`MESSAGE`].
pub const SET: &str = "set";

/// Returns the refusal a send's shape gives, where it gives one (§4.7; §6.7; §8.1): for a
/// selection, what it is about, whatever it names (`about_on_a_selection`), then no seat at all
/// (`empty_selection`), a seat it names twice (`selection_repeats`), then its size past the line on
/// it among `rules`, where it has one (`selection_cap`), then copies other than one, which the text
/// gives a send to a single seat alone (`copies_on_a_selection`); for a seat, copies above the
/// places of its seat (`more_copies_than_places`); then its line, over a single copy before its
/// number (`line_over_one_copy`, `line_past_copies`, `line_below_one`), a selection's seats each one
/// copy.
///
/// # Errors
///
/// [`Stop::Ask`] where the address's role is not known; [`Stop::NotBuilt`] for a send to a seat of
/// no copies, which the model refuses `no_copies` (§4.7) and which is not built here;
/// [`Stop::Fault`] for an address whose role is not declared; as `guards::line` for the line on a
/// selection's size.
pub fn shaped(
    send: &Send,
    rules: &[Clause],
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    match &send.to {
        Addressed::Seat(to) => {
            if send.copies == 0 {
                return Err(Stop::NotBuilt(NotBuilt(
                    "a send of no copies, which opens no task",
                )));
            }
            let Some(addressed) = round.need::<kind::Role>(to.role.clone())?.as_ref() else {
                return Err(Stop::Fault(Fault("an address whose role is not declared")));
            };
            if copies::more_than_places(send.copies, addressed.places) {
                return Ok(Some(refused("more_copies_than_places", None)));
            }
        }
        Addressed::Selection(seats) => {
            if send.about.is_some() {
                return Ok(Some(refused("about_on_a_selection", None)));
            }
            if seats.is_empty() {
                return Ok(Some(refused("empty_selection", None)));
            }
            if let Some(twice) = named_twice(seats) {
                return Ok(Some(twice));
            }
            if let Some(line) = guards::selections(rules)?
                .filter(|line| guards::past_selections(seats.len(), *line))
            {
                let rule = Some(Guard::Selections.name());
                return Ok(Some(refusal("selection_cap", rule, Values::Most(line))));
            }
            if send.copies != 1 {
                return Ok(Some(refused("copies_on_a_selection", None)));
            }
        }
    }
    Ok(send
        .set
        .and_then(|closing| set::refused(closing.line, send::tasks(send)))
        .map(|code| refused(code, None)))
}

/// What a send is made under, once its checks passed: the task its turn gave it as its parent, by
/// its id, and what its tasks are stamped with, which a plan's making fixes for its pass (§5, §10);
/// the budget each of its tasks is given on each meter; and each budget above at its new numbers.
pub type Under = (Option<Id>, Stamp, Vec<Budget>, Vec<Carried>);

/// Returns what a send's tasks are opened under where its turn gave it `parent`: the parent's id
/// and the stamp its tasks take (§10).
#[must_use]
pub fn parented(parent: Option<&Task>) -> (Option<Id>, Stamp) {
    (
        parent.map(|parent| task::id(parent).clone()),
        stamp::stamped(parent),
    )
}

/// Returns the verdict of a send by `author` as `seat` with nothing left to wait for (§4.1, §4.2,
/// §4.7): its entry at the place after `at`, what was recorded before it, naming its message, each task in order
/// and, under a line, its set, and stating a selection's digest; the message, to its seat or to
/// its selection; a task waiting at each address for each copy, all under one parent and one stamp,
/// each carrying the budget the send gives, the draw above being their sum; each served to its
/// address's head as a `task`; under a line, the set, open, with every copy's deadline; and its
/// receipt. Each task `capped` past a cap, in the order of [`seats`], waits at it instead, served
/// to nobody, and the plane's `gate` of it, stating the line, follows the send's entry, one for each
/// such task in order (§6.7, §8.2).
///
/// # Errors
///
/// [`Stop::Ask`] where the revision, an id or a selection's digest is not known; [`Stop::Fault`] for
/// a send of no tasks, a first copy that does not wait or has no deadline, and a send under a line
/// by no principal.
pub fn opened(
    made: &Made,
    send: &Send,
    (seat, author): (&Seat, Author),
    (parent, stamp, given, drawn): Under,
    capped: &[Option<Past>],
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let ids = made_ids(send::tasks(send), round)?;
    let set_id = match send.set {
        Some(_) => Some(round.need::<kind::Made>((Name(SET.into()), 1))?.clone()),
        None => None,
    };
    let frozen = frozen(&send.to, round)?;
    let placed = placed(send, &ids);
    let Some(((first, address), more)) = placed.split_first() else {
        return Err(Stop::Fault(Fault("a send of no tasks")));
    };
    let mut carried = drawn;
    for id in &ids {
        carried.extend(
            given
                .iter()
                .map(|one| budget::given(id.clone(), one.clone())),
        );
    }
    let making = Sent {
        act: made.id.clone(),
        author: author.clone(),
        sender: seat.clone(),
        message: message.clone(),
        task: first.clone(),
        budgets: given,
        parent,
        stamp,
        set: set_id.clone(),
    };
    let mut opened = send::opened(send, address, making, now);
    if let Some(frozen) = &frozen {
        opened.message = selection::addressed(opened.message, frozen.clone());
    }
    let copied = copies::copied(&opened.task, more).map_err(Stop::Fault)?;
    let mut effects = vec![&message];
    effects.extend(&ids);
    effects.extend(&set_id);
    let lined = match (send.set, &set_id) {
        (Some(closing), Some(id)) => {
            let deadline = task::deadline(task::envelope(&opened.task))
                .ok_or(Stop::Fault(Fault("a send's first copy with no deadline")))?;
            let opening = Opening {
                id: id.clone(),
                root: message.clone(),
                sender: seat.clone(),
                principal: sent_by(&author)?,
                copies: ids.clone(),
                to: send.to.clone(),
            };
            Some(set::opened(opening, closing, deadline))
        }
        (Some(_) | None, _) => None,
    };
    let tasks = core::iter::once((opened.task, opened.served)).chain(copied);
    let (mut facts, heads, follows) = gating(tasks, capped, Order(next(at)), now)?;
    facts.insert(0, Fact::Message(opened.message));
    facts.extend(lined.map(Fact::Set));
    let declared = declared(made, frozen.as_ref());
    let mut verdict = admitted(
        stating(made, author, declared, next(at), now, &effects),
        facts,
        heads,
        Some(receipt(&message, &ids, set_id.as_ref(), &send.to)),
    );
    verdict.follows = follows;
    verdict.budgets = carried;
    Ok(verdict)
}

/// The tasks a send opens, each as it opens; what they serve to their addresses' heads; and the
/// plane's entries that follow the send's.
type Gating = (Vec<Fact>, Vec<Served>, Vec<Entry>);

/// Returns each of `tasks` as a send opens it, in order, with what each serves and the plane's
/// entries that follow the send's: a task `capped` past a cap waits at it, served to nobody, and
/// the plane's `gate` of it, stating the line, takes the next place after `order`'s; every other is
/// served to its address's head (§6.7, §8.2).
///
/// # Errors
///
/// [`Stop::Fault`] for a task past a cap that does not wait.
fn gating(
    tasks: impl Iterator<Item = (Task, Served)>,
    capped: &[Option<Past>],
    mut order: Order,
    now: Time,
) -> Result<Gating, Stop> {
    let mut facts = Vec::new();
    let mut heads = Vec::new();
    let mut follows = Vec::new();
    for ((task, served), past) in tasks.zip(capped.iter().chain(core::iter::repeat(&None))) {
        let Some(past) = past else {
            facts.push(Fact::Task(task));
            heads.push(served);
            continue;
        };
        let declared = Declared {
            said: vec![Said::Name(Name(past.code().into()))],
            ..Declared::default()
        };
        let id = task::id(&task).clone();
        follows.push(reaction(
            Reaction::Gate,
            declared,
            order.next(),
            now,
            &[&id],
        ));
        facts.push(Fact::Task(gated(task).map_err(Stop::Fault)?));
    }
    Ok((facts, heads, follows))
}

/// Returns the address of each task a send opens, in order: each copy at its one seat, or each
/// seat of its selection once (§4.7).
#[must_use]
pub fn seats(send: &Send) -> Vec<&Seat> {
    let each = usize::try_from(send.copies).unwrap_or(usize::MAX);
    send::addresses(&send.to)
        .iter()
        .flat_map(|seat| core::iter::repeat_n(seat, each))
        .collect()
}

/// Returns the selection a send is to, frozen by the digest its entry records, where it is to one;
/// none for a send to one seat (§2, §4.7).
///
/// # Errors
///
/// [`Stop::Ask`] where the selection's digest is not known.
fn frozen(to: &Addressed, round: &mut Round<'_>) -> Result<Option<Selection>, Stop> {
    match to {
        Addressed::Seat(_) => Ok(None),
        Addressed::Selection(seats) => Ok(Some(Selection {
            seats: seats.clone(),
            digest: round.need::<kind::Digest>(seats.clone())?.clone(),
        })),
    }
}

/// Returns each of a send's tasks, under its id of `ids`, with its address: each copy at its one
/// seat, or each seat of its selection once, in order (§4.7).
fn placed(send: &Send, ids: &[Id]) -> Vec<(Id, Seat)> {
    ids.iter()
        .cloned()
        .zip(seats(send).into_iter().cloned())
        .collect()
}

/// Returns what a send's entry states (§1.1): what it stated, and for a selection the pair of
/// `selection` and its digest, the pairs in the order of their names.
fn declared(made: &Made, frozen: Option<&Selection>) -> Declared {
    let mut declared = made.stated.declared();
    if let Some(frozen) = frozen {
        declared.fields.push((
            Name("selection".into()),
            Said::Digest(frozen.digest.clone()),
        ));
        declared.fields.sort();
    }
    declared
}

/// Returns the receipt of a send of `message` that opened the tasks `ids` (§4.7, §13): by one id,
/// its set under a line, its one task, or else `message`, the root of its several copies; with the
/// outcome recorded for the set or the one task of a send to one seat, and none for the message of
/// its copies, nor for what a selection opened.
pub(crate) fn receipt(message: &Id, ids: &[Id], set: Option<&Id>, to: &Addressed) -> Receipt {
    let (refers, recorded) = match (set, ids) {
        (Some(set), _) => (Referred::One(set.clone()), true),
        (None, [one]) => (Referred::One(one.clone()), true),
        (None, _) => (Referred::Message(message.clone()), false),
    };
    let outcome = match to {
        Addressed::Seat(_) => recorded.then_some(Outcome::Admitted),
        Addressed::Selection(_) => None,
    };
    Receipt {
        refers,
        outcome,
        wake: None,
        incarnation: None,
    }
}

/// Returns the principal that made a send, to whom its set is owed.
///
/// # Errors
///
/// [`Stop::Fault`] for a send made by no principal.
fn sent_by(author: &Author) -> Result<crate::shape::parties::Principal, Stop> {
    match author {
        Author::Principal {
            principal,
            seat: _,
            capacity: _,
            chain: _,
        } => Ok(principal.clone()),
        Author::Owner(_) | Author::Plane(_) => {
            Err(Stop::Fault(Fault("a send under a line by no principal")))
        }
    }
}

/// Returns the ids the plane makes for a send's `tasks` tasks, in order, each question named at
/// once where it is not known.
///
/// # Errors
///
/// [`Stop::Ask`] where an id is not known.
fn made_ids(tasks: u32, round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    let named: Vec<Option<Id>> = (1..=tasks)
        .map(|n| round.read::<kind::Made>((Name(TASK.into()), n)).cloned())
        .collect();
    named
        .into_iter()
        .collect::<Option<Vec<Id>>>()
        .ok_or(Stop::Ask)
}
