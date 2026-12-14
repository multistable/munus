// SPDX-License-Identifier: Apache-2.0
//! The default guards (§6.7): the grammar's lines, which a send meets, in which order, the repeats
//! guard, the groups of the measures over live facts a task and a gated act count in, and the line
//! on a selection's size.
//!
//! A guard in force is a clause of the grammar named for it, which reads a line on its measure and
//! has the grammar's effect, or the clause of the charter that the owner's limit put for it, which
//! replaces the grammar's (§6.7: "sets another value"); a guard whose line is set to none is no
//! clause at all, and holds nothing. Of the guards a send meets at its admission, hops and repeats
//! are built here, the rate, the burst and the limit for a pair in `rules::messages`, and the caps
//! on open tasks and the share in `rules::caps`. A send to a selection meets each guard once for
//! each address, and the line on its size, a line like any other.

use alloc::vec;
use alloc::vec::Vec;

use crate::rules::caps;
use crate::saying::stamp;
use crate::saying::task::{self, Position};
use crate::shape::act::{Opens, Waiting};
use crate::shape::ask::{Fault, NotBuilt, Stop};
use crate::shape::ledger::{Counts, Digest, Grouped, Id, Measure, Name};
use crate::shape::parties::{Author, Party};
use crate::shape::rules::{Bound, Clause, Effect, Gate, Layer, Line, Reads};
use crate::shape::saying::Message;
use crate::shape::seats::Seat;
use crate::shape::task::Task;

/// A guard of the grammar, by its name in §6.7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Guard {
    /// `hops`: how deep a chain of sends may go.
    Hops,
    /// `repeats`: a message said again while the first is unattended.
    Repeats,
    /// `rate`: the messages one principal says in an hour.
    Rate,
    /// `burst`: the messages one principal says in a minute.
    Burst,
    /// `limit for a pair`: the exchanges between two parties.
    Pair,
    /// `unattended`: the cap of an address's unattended tasks.
    Unattended,
    /// `gated`: the cap of an address's gated tasks.
    Gated,
    /// `share`: a principal's share of each cap.
    Share,
    /// `selections`: how many seats a selection may name.
    Selections,
    /// `showings`: the turns that may show a task and end with nothing about it.
    Showings,
    /// `releases`: how often a task may be given back.
    Releases,
    /// `turns`: how long a turn may stay open.
    Turns,
    /// `taken, not fetched`: how long a task taken at a door may go unfetched.
    Unfetched,
    /// `wakes`: how often a sleeping agent is started.
    Wakes,
    /// `fold`: how close arrivals fold into one wake.
    Fold,
    /// `wakes share`: a principal's share of the wakes.
    WakesShare,
    /// `spend on wakes`: the estimated cost of a wake.
    SpendOnWakes,
}

/// Each guard with its name in §6.7, which names its clause.
const NAMES: [(Guard, &str); 17] = [
    (Guard::Hops, "hops"),
    (Guard::Repeats, "repeats"),
    (Guard::Rate, "rate"),
    (Guard::Burst, "burst"),
    (Guard::Pair, "limit for a pair"),
    (Guard::Unattended, "unattended"),
    (Guard::Gated, "gated"),
    (Guard::Share, "share"),
    (Guard::Selections, "selections"),
    (Guard::Showings, "showings"),
    (Guard::Releases, "releases"),
    (Guard::Turns, "turns"),
    (Guard::Unfetched, "taken, not fetched"),
    (Guard::Wakes, "wakes"),
    (Guard::Fold, "fold"),
    (Guard::WakesShare, "wakes share"),
    (Guard::SpendOnWakes, "spend on wakes"),
];

/// The guards a send meets, in admission's order (§8.1): hops last of its parent and turn,
/// then the guards on messages, repeats, the rate, the burst and the limit for a pair, then the
/// caps on open tasks, each cap before its share.
pub const SEND: [Guard; 8] = [
    Guard::Hops,
    Guard::Repeats,
    Guard::Rate,
    Guard::Burst,
    Guard::Pair,
    Guard::Unattended,
    Guard::Gated,
    Guard::Share,
];

impl Guard {
    /// Returns its name in §6.7.
    #[must_use]
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(guard, _)| *guard == self)
            .map_or("", |(_, name)| *name)
    }

    /// Returns the guard a clause of the grammar is the line of, where it is one.
    #[must_use]
    pub fn of(clause: &Clause) -> Option<Self> {
        Self::named(&clause.name.0)
    }

    /// Returns the guard §6.7 names `name`, where it names one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find(|(_, named)| name == *named)
            .map(|(guard, _)| *guard)
    }
}

/// Returns the name of each line of §6.7, in §6.7's order: the names an owner's limit may set.
pub fn names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().map(|(_, name)| *name)
}

/// Returns each guard whose line an admission reads, in §6.7's order: those with a [`shape`], the
/// lines a send, an ask, a selection or a wake meets. A line by the clock is left out. The machine
/// reads an owner's clause for each, and the replayer starts a space with each line its settings
/// give.
pub fn read() -> impl Iterator<Item = Guard> {
    NAMES
        .iter()
        .map(|(guard, _)| *guard)
        .filter(|guard| shaped(*guard).is_some())
}

/// The most seats of a selection whose own reads a send names before it knows the rules: the
/// grammar's line on a selection's size (§6.7, `selections`). A larger selection waits for the
/// rules, so that one its line refuses costs no read for each of its seats.
pub const READ_AHEAD: usize = 10_000;

/// Returns the guards in force among `clauses` that a send to one seat meets, in admission's
/// order; a guard it never meets at its admission, such as the line on a selection's size, or
/// one that bounds wakes, is left out, and so is a clause that gates the act on an approval,
/// whatever its name, which `rules::gate` reads (§5).
///
/// # Errors
///
/// [`NotBuilt`] for a clause that is none of the grammar's guards and gates nothing on an approval:
/// a rule that may match a send.
pub fn met(clauses: &[Clause]) -> Result<Vec<Guard>, NotBuilt> {
    let mut held = Vec::new();
    for clause in clauses {
        match &clause.effect {
            Effect::Gate(Gate::Approval(_)) => continue,
            Effect::Gate(Gate::Cap) | Effect::Refuse => {}
        }
        held.push(Guard::of(clause).ok_or(NotBuilt("a rule that may match a send"))?);
    }
    Ok(SEND
        .into_iter()
        .filter(|guard| held.contains(guard))
        .collect())
}

/// The shape of a guard's bound (§6.7), by the shape of its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// [`Bound::Count`].
    Count,
    /// [`Bound::PerWindow`].
    PerWindow,
    /// [`Bound::Length`].
    Length,
    /// [`Bound::Share`].
    Share,
    /// [`Bound::Spend`].
    Spend,
}

/// Returns the grammar's effect for a guard's line at admission (§6.7): a cap that holds tasks
/// unattended, and a principal's share of each cap, make the task wait; every other line a send or
/// an ask meets refuses it, and the lines on wakes refuse the wake, never the send, which is
/// deferred (`rules::wakes`). None for a line by the clock, which has a reaction instead (§8.2).
#[must_use]
pub fn effect(guard: Guard) -> Option<Effect> {
    shaped(guard).map(|(_, effect)| effect)
}

/// Returns the shape of a guard's bound, for a guard admission reads (§6.7); none for a line by the
/// clock.
#[must_use]
pub fn shape(guard: Guard) -> Option<Shape> {
    shaped(guard).map(|(shape, _)| shape)
}

/// The shape of a guard's bound and the grammar's effect for it at admission, as [`effect`] says.
const fn shaped(guard: Guard) -> Option<(Shape, Effect)> {
    match guard {
        Guard::Hops | Guard::Gated | Guard::Selections | Guard::Wakes => {
            Some((Shape::Count, Effect::Refuse))
        }
        Guard::Rate | Guard::Burst | Guard::Pair => Some((Shape::PerWindow, Effect::Refuse)),
        Guard::Repeats | Guard::Fold => Some((Shape::Length, Effect::Refuse)),
        Guard::Unattended => Some((Shape::Count, Effect::Gate(Gate::Cap))),
        Guard::Share => Some((Shape::Share, Effect::Gate(Gate::Cap))),
        Guard::WakesShare => Some((Shape::Share, Effect::Refuse)),
        Guard::SpendOnWakes => Some((Shape::Spend, Effect::Refuse)),
        Guard::Showings | Guard::Releases | Guard::Turns | Guard::Unfetched => None,
    }
}

/// Returns the shape of `bound`.
#[must_use]
pub const fn shape_of(bound: &Bound) -> Shape {
    match bound {
        Bound::Count(_) => Shape::Count,
        Bound::PerWindow {
            count: _,
            window: _,
        } => Shape::PerWindow,
        Bound::Length(_) => Shape::Length,
        Bound::Share(_) => Shape::Share,
        Bound::Spend(_) => Shape::Spend,
    }
}

/// Returns the line of `guard` in force among `clauses`: none where no clause names it; the line of
/// the charter's clause where the owner set one, which replaces the grammar's (§6.7: "sets another
/// value"), whichever comes first; and else the line of the grammar's clause. A clause that gates
/// the act on an approval is no line, whatever its name, as [`met`] leaves it out: `rules::gate`
/// reads it (§5).
///
/// Each clause named for the guard is read by its layer first, then by what it reads and its
/// effect: a clause of the conventions or the commitments is not built, whatever it holds; an
/// owner's clause that reads no line, or whose effect is not the grammar's, is an owner's statement
/// of another kind than a line (§6.2), not built; a clause of the grammar so made, and a line of
/// either layer whose bound has another shape than the guard's, are faults: the grammar's clauses
/// are the text's, and an owner's line has its guard's shape when the act that sets it is admitted.
///
/// # Errors
///
/// [`Stop::Fault`] for a clause of the grammar that reads no line or whose effect is not the
/// grammar's (§6.7), for a line of another shape than the guard's, and for a guard that no admission
/// reads; [`Stop::NotBuilt`] for a clause of the conventions or the commitments, for an owner's
/// clause that reads no line or has another effect, and for two clauses of one layer for the guard.
pub fn line(clauses: &[Clause], guard: Guard) -> Result<Option<&Line>, Stop> {
    let Some((held, effect)) = shaped(guard) else {
        return Err(Stop::Fault(Fault("a line no admission reads")));
    };
    let (mut grammar, mut charter) = (None, None);
    for clause in clauses
        .iter()
        .filter(|clause| Guard::of(clause) == Some(guard))
    {
        match &clause.effect {
            Effect::Gate(Gate::Approval(_)) => continue,
            Effect::Gate(Gate::Cap) | Effect::Refuse => {}
        }
        let found = match clause.layer {
            Layer::Grammar => &mut grammar,
            Layer::Charter => &mut charter,
            Layer::Conventions | Layer::Commitments => {
                return Err(Stop::NotBuilt(NotBuilt(
                    "a clause for a guard of §6.7 in the conventions or the commitments",
                )));
            }
        };
        let owner = clause.layer == Layer::Charter;
        let read = match &clause.reads {
            Reads::Line(line) if clause.effect == effect => Ok(line),
            Reads::Line(_) | Reads::Nothing if owner => Err(Stop::NotBuilt(NotBuilt(
                "an owner's clause for a guard of §6.7 that is no line at the grammar's effect",
            ))),
            Reads::Nothing => Err(Stop::Fault(Fault("a guard's clause that reads no line"))),
            Reads::Line(_) => Err(Stop::Fault(Fault(
                "a guard's clause whose effect is not the grammar's",
            ))),
        };
        let line = read?;
        if shape_of(&line.bound) != held {
            return Err(Stop::Fault(Fault(
                "a guard's line of another shape than its own",
            )));
        }
        if found.replace(line).is_some() {
            return Err(Stop::NotBuilt(NotBuilt(
                "two lines of one layer for one guard",
            )));
        }
    }
    Ok(charter.or(grammar))
}

/// Returns the line of `guard` in force among `clauses`, as a count; none where it has no line.
///
/// # Errors
///
/// As [`line()`], and [`Stop::Fault`] for a bound that is no count.
pub(crate) fn count(clauses: &[Clause], guard: Guard) -> Result<Option<u32>, Stop> {
    match line(clauses, guard)?.map(|line| &line.bound) {
        None => Ok(None),
        Some(Bound::Count(count)) => Ok(Some(*count)),
        Some(
            Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Length(_)
            | Bound::Share(_)
            | Bound::Spend(_),
        ) => Err(Stop::Fault(Fault(
            "a guard's line of another shape than its own",
        ))),
    }
}

/// Returns the line of the guard on hops in force among `clauses`, as a count; none where it has
/// no line.
///
/// # Errors
///
/// As [`line()`].
pub fn hops(clauses: &[Clause]) -> Result<Option<u32>, Stop> {
    count(clauses, Guard::Hops)
}

/// Returns the line on a selection's size in force among `clauses`, as a count of seats; none
/// where it has no line.
///
/// # Errors
///
/// As [`line()`].
pub fn selections(clauses: &[Clause]) -> Result<Option<u32>, Stop> {
    count(clauses, Guard::Selections)
}

/// Returns whether a task opened under `parent` is past the guard on hops at `line` (§6.7, §10): its
/// depth, one more than its parent's, is more than the line. A task with no parent is never past
/// it, whatever the line.
#[must_use]
pub fn past_hops(parent: Option<&Task>, line: u32) -> bool {
    parent.is_some_and(|parent| stamp::stamped(Some(parent)).depth > line)
}

/// Returns why a guard in force with a line stops a send to one seat as not built, or none for
/// each guard a send meets, all built: hops, the repeats guard, the guards on messages that count
/// what is said and the caps on open tasks with the share.
#[must_use]
pub const fn not_built(guard: Guard) -> Option<NotBuilt> {
    match guard {
        Guard::Hops
        | Guard::Repeats
        | Guard::Rate
        | Guard::Burst
        | Guard::Pair
        | Guard::Unattended
        | Guard::Gated
        | Guard::Share => None,
        Guard::Selections
        | Guard::Showings
        | Guard::Releases
        | Guard::Turns
        | Guard::Unfetched
        | Guard::Wakes
        | Guard::Fold
        | Guard::WakesShare
        | Guard::SpendOnWakes => Some(NotBuilt("a guard a send does not meet")),
    }
}

/// The measure the repeats guard counts in (§6.7).
#[must_use]
pub fn repeats() -> Measure {
    measure(Guard::Repeats)
}

/// The measure a guard counts in, by its name (§1.4, §6.7): over live facts for repeats and the
/// caps, over a window for the guards on messages that count what is said.
pub(crate) fn measure(guard: Guard) -> Measure {
    Measure {
        name: Name(guard.name().into()),
    }
}

/// Returns each group a task counts in, with what it counts there once and since when (§1.4,
/// §6.7): while it is unattended, in `unattended`, and while it reads as gated, in `gated`, each at
/// its address and at its address and the principal that sent it (`caps`); and while it is either,
/// where its sender is a seat, in `repeats` by [`group`], by what its message said as the task
/// keeps it, else as `message`, its message, says, its message once whatever its copies: a task
/// gated at a cap counts for the repeats guard (§6.7). Each count runs since it started.
#[must_use]
pub fn counts(task: &Task, message: Option<&Message>) -> Vec<Counts> {
    let envelope = task::envelope(task);
    let to = task::to(task);
    let since = envelope.lifetime.started;
    let principal = crate::parties::principal(&envelope.source.author);
    let at = |guard: Guard| {
        let once = task::id(task);
        let mut groups = vec![caps::at(to)];
        groups.extend(principal.map(|principal| caps::mine(to, principal)));
        groups.into_iter().map(move |group| Counts {
            measure: measure(guard),
            group,
            once: once.clone(),
            since,
        })
    };
    let gated = task::position(task) == Position::Gated;
    let mut counts = Vec::new();
    if task::unattended(task) {
        counts.extend(at(Guard::Unattended));
    }
    if gated {
        counts.extend(at(Guard::Gated));
    }
    let said = (task::history(task).said.as_ref()).or_else(|| {
        message
            .filter(|message| message.id == *task::message(task))
            .map(|message| &message.content)
    });
    if let (true, Some(Party::Seat(from)), Some(content)) = (
        task::unattended(task) || gated,
        task::sender(envelope),
        said,
    ) {
        let about = envelope.about.as_ref().map(|about| &about.fact);
        counts.push(Counts {
            measure: repeats(),
            group: group(from, to, content, about),
            once: task::message(task).clone(),
            since,
        });
    }
    counts
}

/// Returns each group a gated act that waits at its gate counts in (§5, §6.7): where its author
/// acts as a seat, in `repeats` by [`group`] about nothing, itself once, since its admission.
#[must_use]
pub fn counts_waiting(waiting: &Waiting) -> Vec<Counts> {
    let Opens::Send(send) = &waiting.opens;
    match &waiting.author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => vec![Counts {
            measure: repeats(),
            group: group(seat, &send.to, &send.content, None),
            once: waiting.id.clone(),
            since: waiting.admitted,
        }],
        Author::Owner(_) | Author::Plane(_) => Vec::new(),
    }
}

/// Returns the group a message counts in for the repeats guard (§6.7): from the seat it is
/// made as, to its address, with the digest of its content, about what it is about.
#[must_use]
pub fn group(from: &Seat, to: &Seat, content: &Digest, about: Option<&Id>) -> Vec<Grouped> {
    vec![
        Grouped::Party(Party::Seat(from.clone())),
        Grouped::Party(Party::Seat(to.clone())),
        Grouped::Digest(content.clone()),
        Grouped::About(about.cloned()),
    ]
}

/// Returns whether a send is past the repeats guard: its number is 0 and it counts without the
/// act, so a send is past it when one such message already counts (§6.7).
#[must_use]
pub const fn past(counted: i64) -> bool {
    counted > 0
}

/// Returns whether a selection of `seats` is past the line on a selection's size at `line`, and so
/// refused whole (§6.7).
#[must_use]
pub fn past_selections(seats: usize, line: u32) -> bool {
    u32::try_from(seats).map_or(true, |seats| seats > line)
}
