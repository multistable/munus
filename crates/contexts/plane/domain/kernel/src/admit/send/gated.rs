// SPDX-License-Identifier: Apache-2.0
//! A send that a rule gates (§5, §8.1, step 5): admitted through every check a send makes, and then,
//! where a clause in force gates it, recorded as a gated act and not in effect. Its entry states
//! what it waits for; it is a fact under the id the plane makes for it, which expires as §5 says
//! and opens at its pass what its admission fixed: the parent its turn gave it, its task's deadline
//! counted from now, and the budget it drew, which it holds while it waits (§1.5). A wake it owes,
//! asked for or owed by the card at its address, is decided at its pass, and its receipt says so
//! (§8.4, rule 7).

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, stating};
use crate::ledger::budget;
use crate::ledger::order::next;
use crate::rules::gate;
use crate::saying::send::{Addressed, Send};
use crate::saying::{stamp, task};
use crate::shape::act::{Gated, Opens, Waiting, Waits};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::Said;
use crate::shape::ledger::{Bookmark, Budget, Carried, Fact, Name, Outcome, Time};
use crate::shape::machine::{Decision, Receipt, Referred};
use crate::shape::parties::Author;
use crate::shape::rules::Clause;
use crate::shape::seats::Seat;
use crate::shape::task::Task;
use crate::time::{expiry, gated};

/// The word of the kind of fact whose id the plane makes for a gated act (§9, clause 3).
pub const GATED: &str = "gated act";

/// What a send that a rule gates was admitted with: the one seat it is to, its author, what it
/// waits for, the task its turn gave it as its parent, the budget it gives its task on each meter,
/// each budget above at its new numbers once it drew, and whether the card at its address says
/// arrivals wake it.
#[derive(Clone, Debug)]
pub struct Gating<'a> {
    /// The seat it is to: a gated send to a selection is not built.
    pub to: &'a Seat,
    /// Its author, as its entry records it.
    pub author: Author,
    /// What it waits for.
    pub waits: Waits,
    /// Its parent, where it has one (§10).
    pub parent: Option<&'a Task>,
    /// The budget it gives its task on each meter, each with the task it was drawn on.
    pub given: Vec<Budget>,
    /// Each budget above it, at its numbers once the send drew on it.
    pub drawn: Vec<Carried>,
    /// Whether the card at its address says arrivals wake it (§8.4, rule 7).
    pub arrivals: bool,
}

/// Names the read a send needs once the rules that may match it are known, where a clause among
/// them gates it: the id the plane makes for its gated act.
pub fn reads(rules: Option<&Vec<Clause>>, round: &mut Round<'_>) {
    if rules.is_some_and(|rules| gate::gates(rules)) {
        round.read::<kind::Made>((Name(GATED.into()), 1));
    }
}

/// Returns the one seat `send`, which a rule gates, opens a task at.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a send to a selection, about a fact or of several copies, whose pass
/// would open a task at each seat, about the fact, or for each copy.
pub fn one(send: &Send) -> Result<&Seat, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let to = match &send.to {
        Addressed::Seat(to) => to,
        Addressed::Selection(_) => {
            return not_built("a gated send to a selection, whose pass opens a task at each seat");
        }
    };
    if send.about.is_some() {
        return not_built("a gated send about a fact, whose pass opens a task about it");
    }
    if send.copies != 1 {
        return not_built("a gated send of several copies, whose pass opens a task for each");
    }
    Ok(to)
}

/// Returns the verdict of `send`, which a rule gates, once every check of its admission passed
/// (§5, §8.1): its entry, `gated`, at the place after `at`, after what fell due on its way,
/// stating what it waits for and naming the gated act; the gated act, waiting from `now` until it
/// expires; each budget above it at its new numbers, and the budget it gives, held under the
/// gated act's id; and the receipt, the gated act, `gated`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
pub fn admitted_gated(
    made: &Made,
    send: &Send,
    gating: Gating<'_>,
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let id = round.need::<kind::Made>((Name(GATED.into()), 1))?.clone();
    let mut declared = made.stated.declared();
    declared
        .fields
        .push((Name("waits".into()), Said::Waits(gating.waits.clone())));
    let mut entry = stating(made, gating.author.clone(), declared, next(at), now, &[&id]);
    entry.outcome = Outcome::Gated;
    let mut opens = gated::opens(
        send,
        gating.to,
        now,
        gating.parent.map(|parent| task::id(parent).clone()),
        stamp::stamped(gating.parent),
        gating.given.clone(),
    );
    let Opens::Send(owes) = &mut opens;
    owes.wake |= gating.arrivals;
    let wake = owes.wake.then_some(Decision::AtThePass);
    let waiting = Waiting {
        id: id.clone(),
        act: made.id.clone(),
        author: gating.author,
        digest: made.digest.clone(),
        waits: gating.waits,
        expires: expiry::expires(send.expires, send.deadline, now),
        admitted: now,
        opens,
    };
    let mut held = gating.drawn;
    held.extend(
        gating
            .given
            .into_iter()
            .map(|given| budget::given(id.clone(), given)),
    );
    let mut verdict = admitted(
        entry,
        vec![Fact::Gated(Gated::Waiting(waiting))],
        Vec::new(),
        Some(Receipt {
            refers: Referred::One(id),
            outcome: Some(Outcome::Gated),
            wake,
            incarnation: None,
        }),
    );
    verdict.budgets = held;
    Ok(verdict)
}
