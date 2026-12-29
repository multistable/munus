// SPDX-License-Identifier: Apache-2.0
//! What falls due on the facts an act names, recorded before it is decided (§8.1, step 4): for
//! each live hold whose lease's silence or term has run out by the act's time, the plane's own
//! `end`, in the order of the takes that began them (§8.2), the hold as it stands after, and each
//! task held under it, returned to its seat (§3.3, rule 5); and, after the holds, as §8.2 orders
//! them, a question gone unanswered and then a task's end at its deadline, which `task` records. The
//! ends of holds stay when the act is refused (§1.1).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::refused;
use crate::parties::acting;
use crate::saying::custody::returned;
use crate::saying::task;
use crate::seats::end;
use crate::seats::read::Broken;
use crate::seats::region;
use crate::shape::act::Act;
use crate::shape::ask::{Fault, NotBuilt, Reacted, Round, Stop, Verdict, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{
    Bookmark, Carried, Digest, Effect, Entry, Fact, Id, Name, Outcome, Revision, Signal, Time,
};
use crate::shape::machine::Reaction;
use crate::shape::parties::{Author, Chain, Plane, Principal};
use crate::shape::saying::Set;
use crate::shape::seats::{Breaks, Ending, Hold, Holder, Lapse, Live, Role, Seat};
use crate::shape::task::Task;
use crate::shape::turn::Served;

/// What fell due on the facts an act names: the plane's entries, each hold as it stands after
/// them, the tasks their ends returned, and what a task's end at its deadline made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fallen {
    /// The plane's `end` of each hold that lapsed and of each task that expired, with the overruns
    /// an expiry records, in order.
    pub due: Vec<Entry>,
    /// Each hold named, at its value after them.
    pub holds: Vec<Hold>,
    /// Each task held under a hold that lapsed, back with the plane at its seat (§3.3, rule 5).
    pub returned: Vec<Task>,
    /// Each task and each gated act that expired, closed, and each task above whose budget its
    /// expiry records an overrun, as it stands (§1.5, §5); and each set that closed at its
    /// deadline, with the copies its close ended (§4.7).
    pub expired: Vec<Fact>,
    /// Each task whose question went unanswered, its clock running again (§5).
    pub resumed: Vec<Task>,
    /// What the questions and the expiries serve: `unanswered` to the address of each task whose
    /// question went unanswered, and an `ending` to each expired task's sender (§4.6).
    pub served: Vec<Served>,
    /// What the expiries move of each budget (§1.5).
    pub budgets: Vec<Carried>,
}

impl Fallen {
    /// Returns whether the hold `id` ended on the way.
    #[must_use]
    pub fn ended(&self, id: &Id) -> bool {
        self.due
            .iter()
            .any(|entry| entry.effects.iter().any(|effect| effect.fact == *id))
    }

    /// Returns the place in the order after the last entry recorded so far, from `at`.
    #[must_use]
    pub fn after(&self, at: Bookmark) -> Bookmark {
        Bookmark {
            generation: at.generation,
            revision: Revision(
                at.revision
                    .0
                    .saturating_add(u64::try_from(self.due.len()).unwrap_or(u64::MAX)),
            ),
        }
    }

    /// Returns the task `id` as a hold's end on the way returned it to its seat; none where no end
    /// returned it. A task's own end at its deadline comes after the ends of holds (§8.2), and its
    /// recorder hands on the task it closes.
    #[must_use]
    pub fn task(&self, id: &Id) -> Option<&Task> {
        self.returned
            .iter()
            .rev()
            .find(|found| task::id(found) == id)
    }

    /// Returns the task `id` with its clock running again, as its question gone unanswered on the
    /// way left it; none where no question of it did (§5).
    #[must_use]
    pub fn running(&self, id: &Id) -> Option<&Task> {
        self.resumed.iter().find(|found| task::id(found) == id)
    }

    /// Returns the set `id` as its close at its deadline on the way left it; none where it did not
    /// close on the way (§4.7).
    #[must_use]
    pub fn set(&self, id: &Id) -> Option<&Set> {
        self.expired
            .iter()
            .rev()
            .filter_map(crate::saying::set::of)
            .find(|found| crate::saying::set::id(found) == id)
    }

    /// Returns `verdict` with what fell due on its way: the plane's entries first; each hold they
    /// ended, each task they returned or expired and each task an overrun names, among its facts;
    /// and what they serve and move of a budget, before the verdict's own (§1.1). A refusal carries
    /// only what fell due on its author's own facts, the holds of its chain and the tasks their ends
    /// returned, and nothing of what it acts on: what a refused act commits depends only on what its
    /// author may see, and an expiry is the plane's own step to record (§8.1, "Whose before what").
    #[must_use]
    pub fn carried(&self, verdict: Verdict) -> Verdict {
        if verdict.act.is_err() {
            self.own().carry(verdict)
        } else {
            self.carry(verdict)
        }
    }

    /// What fell due on the holds it keeps alone: each one's end and the tasks that end returned,
    /// with no end of another hold, no question gone unanswered, no expiry of a task, a set or a
    /// gated act, nor what these serve or move. The ends it keeps take the next revisions one by
    /// one from where the first entry on the way took its own, so that what a refusal commits leaves
    /// no gap (§1.1; §9, clause 2).
    fn own(&self) -> Self {
        let ids: Vec<&Id> = self
            .holds
            .iter()
            .map(|hold| match hold {
                Hold::Ended(ended) => &ended.id,
                Hold::Live(live) => &live.id,
            })
            .collect();
        let ends = |entry: &&Entry| {
            entry
                .effects
                .iter()
                .any(|effect| ids.contains(&&effect.fact))
        };
        let back = |found: &&Task| {
            task::history(found)
                .formers
                .last()
                .is_some_and(|former| ids.contains(&&former.custody.source))
        };
        let mut due: Vec<Entry> = self.due.iter().filter(ends).cloned().collect();
        if let Some(first) = self.due.first() {
            let mut next = first.revision;
            for entry in &mut due {
                entry.revision = next;
                next = Revision(next.0.saturating_add(1));
            }
        }
        Self {
            due,
            holds: self.holds.clone(),
            returned: self.returned.iter().filter(back).cloned().collect(),
            ..Self::default()
        }
    }

    /// Returns what fell due as the courier's pass records it, with no act after it (§8.2): the
    /// plane's entries, the facts they make or move as [`Fallen::carried`] lists them, what they
    /// serve and what they move of each budget.
    #[must_use]
    pub fn reacted(self) -> Reacted {
        Reacted {
            facts: self.facts(),
            due: self.due,
            heads: self.served,
            budgets: self.budgets,
            doors: Vec::new(),
            ended: Vec::new(),
            calls: Vec::new(),
            later: Vec::new(),
            held: Vec::new(),
        }
    }

    /// The facts what fell due makes or moves: each hold its entries ended, each task their ends
    /// returned, each task whose clock runs again, and then each task, gated act or set an expiry
    /// moved, so that a task moved twice stands last as its last move left it.
    fn facts(&self) -> Vec<Fact> {
        let ended = self.holds.iter().filter(|hold| match hold {
            Hold::Ended(ended) => self.ended(&ended.id),
            Hold::Live(_) => false,
        });
        let mut facts: Vec<Fact> = ended.cloned().map(Fact::Hold).collect();
        facts.extend(self.returned.iter().cloned().map(Fact::Task));
        facts.extend(self.resumed.iter().cloned().map(Fact::Task));
        facts.extend(self.expired.iter().cloned());
        facts
    }

    /// Returns `verdict` with all that fell due on its way, as [`Fallen::carried`] lists it.
    fn carry(&self, mut verdict: Verdict) -> Verdict {
        if self.due.is_empty() {
            return verdict;
        }
        let mut facts = self.facts();
        facts.append(&mut verdict.facts);
        verdict.facts = facts;
        let mut due = self.due.clone();
        due.append(&mut verdict.due);
        verdict.due = due;
        let mut heads = self.served.clone();
        heads.append(&mut verdict.heads);
        verdict.heads = heads;
        let mut budgets = self.budgets.clone();
        budgets.append(&mut verdict.budgets);
        verdict.budgets = budgets;
        verdict
    }
}

/// Names the reads that what falls due on the live holds `holds` of `role` needs: the last
/// heartbeat about each, where the role keeps a lease alive by one; the last work under each, where
/// work breaks the lease; and, for a binding whose
/// lease presence breaks, the holds that cover the seat that holds it. The tasks held under a
/// hold are asked once its end is decided.
pub fn reads(role: &Role, holds: &[Hold], round: &mut Round<'_>) {
    let Some(lease) = role.lease else {
        return;
    };
    for live in holds.iter().filter_map(live) {
        if role.keepalive {
            round.read::<kind::Signal>((Signal::Heartbeat, live.id.clone()));
        }
        if let Breaks::Work = lease.breaks {
            round.read::<kind::Worked>(live.id.clone());
        }
        if let (Breaks::Presence, Holder::Seat(seat)) = (lease.breaks, &live.holder) {
            round.read::<kind::Holders>(seat.clone());
        }
    }
}

/// Names the reads that what falls due on the chain at the seat an act is made as needs, where it
/// is made as one: the chain, the seat's role and its holders, and what the end of each
/// registration of the act's principal that covers it rests on.
pub fn chained(made: &Made, principal: &Principal, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    let chain = round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
    let acting = round.read::<kind::Role>(seat.role.clone());
    let holders = round.read::<kind::Holders>(seat.clone());
    if let (Some(chain), Some(Some(acting)), Some(holders)) = (chain, acting, holders) {
        registrations(principal, seat, chain.as_ref(), holders, acting, round);
    }
}

/// Names the reads that the ends of the registrations of `principal` that cover `seat` rest on,
/// each of the role `role`, as `acting::made_as` finds them among the seat's `holders` beside the
/// chain `found`.
pub fn registrations(
    principal: &Principal,
    seat: &Seat,
    found: Option<&Chain>,
    holders: &[Hold],
    role: &Role,
    round: &mut Round<'_>,
) {
    if let Ok(Some(attending)) = acting::made_as(principal, seat, found, holders) {
        let lives: Vec<Hold> = (attending.registrations().into_iter())
            .map(|live| Hold::Live(live.clone()))
            .collect();
        reads(role, &lives, round);
    }
}

/// Returns what fell due by `now` on every registration by which an act's author attends the
/// seat it is made as, where `attends` names them, as `entry::by_owner_or_seat` finds them, by
/// `covered::brought`; nothing for the scope's owner acting in no seat (§8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a seat whose role is not declared.
pub fn registered(
    attends: Option<&(&Seat, Vec<Live>)>,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let Some((seat, registrations)) = attends else {
        return Ok(Fallen::default());
    };
    if round.need::<kind::Role>(seat.role.clone())?.is_none() {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    let lives: Vec<&Live> = registrations.iter().collect();
    crate::admit::task::covered::brought(&lives, Fallen::default(), at, now, round)
}

/// Returns the revision an act's answers are read at and what fell due by `now` on every
/// registration by which its author attends the seat it is made as, where `attends` names them,
/// as [`registered`] brings them; or the act's refusal `not_holder`, carrying those ends, where
/// none of them survives, and its author attends the seat no longer (§2; §8.1, step 4).
///
/// # Errors
///
/// As [`registered`].
pub fn survived(
    attends: Option<&(&Seat, Vec<Live>)>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Result<(Bookmark, Fallen), Verdict>, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let fallen = registered(attends, at, now, round)?;
    let unattended = attends.is_some_and(|(_, registrations)| {
        registrations
            .iter()
            .all(|registration| fallen.ended(&registration.id))
    });
    if unattended {
        return Ok(Err(fallen.carried(refused("not_holder", None))));
    }
    Ok(Ok((at, fallen)))
}

/// Returns what fell due by `now` on `holds`, each of `role`, after `fallen`: the end of each live
/// hold whose lease or term has run out, ordered by the takes that began them, and each task held
/// under it returned to its seat at that end (§8.1, step 4; §8.2; §3.3, rule 5). One pass over
/// them: `covered::brought`, its one caller, repeats it until none is left.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence that states a silence, whose silence the model starts when the courier first
/// looks; [`Stop::Fault`] for a task held under a hold that no holder has in hand.
pub fn fallen(
    role: &Role,
    holds: &[Hold],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let mut lives: Vec<&Live> = holds.iter().filter_map(live).collect();
    lives.sort_by_key(|live| taken(live));
    for hold in holds {
        if let Hold::Ended(_) = hold {
            fallen.holds.push(hold.clone());
        }
    }
    for live in lives {
        let Some((when, lapse)) = lapsed(role, live, &fallen, now, round)? else {
            fallen.holds.push(Hold::Live(live.clone()));
            continue;
        };
        let ending = Ending::Lapse(lapse);
        let place = crate::ledger::order::next(fallen.after(at));
        fallen.due.push(end_of(live, &ending, place, (now, when)));
        fallen.holds.push(end::ended(live, when, ending));
        let held = round.need::<kind::Sourced>(live.id.clone())?;
        fallen
            .returned
            .extend(returned(held, when).map_err(Stop::Fault)?);
    }
    Ok(fallen)
}

/// Returns the plane's `end` of `live` as `ending` says, at `place` in the order, recorded at
/// `now` and due at `when`: the one entry the plane records of a hold's end, on an act's way, in a
/// pass or at a restore, under an id derived from the hold and the space's generation (§8.2).
#[must_use]
pub fn end_of(live: &Live, ending: &Ending, place: Bookmark, (now, when): (Time, Time)) -> Entry {
    Entry {
        generation: place.generation,
        revision: place.revision,
        time: now,
        author: Author::Plane(Plane),
        act: Act::Reaction(Reaction::End),
        declared: Declared {
            said: vec![Said::Name(Name(end::word(ending).into()))],
            ..Declared::default()
        },
        id: Id(format!("end:{}:{}", live.id.0, place.generation.0)),
        digest: Digest(alloc::string::String::new()),
        outcome: Outcome::Applied { due: when },
        effects: vec![Effect::from(live.id.clone())],
    }
}

/// Names the read of the tasks held under a live hold of `role` whose end has come by `now`, as
/// what is known so far decides it: where it ends, they are asked beside the rest, and not one
/// round after its end is decided. What it cannot decide yet names nothing.
pub fn sourced(role: &Role, live: &Live, now: Time, round: &mut Round<'_>) {
    if let Ok(Some(_)) = lapsed(role, live, &Fallen::default(), now, round) {
        round.read::<kind::Sourced>(live.id.clone());
    }
}

/// Returns when and how a live hold of `role` has ended by `now`, after what `fallen` holds, by
/// `end::due` over its last heartbeat, its last work and whether its seat is attended; none where
/// it has not.
///
/// # Errors
///
/// As [`fallen`], but for the tasks held under it, which it does not read.
fn lapsed(
    role: &Role,
    live: &Live,
    fallen: &Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<(Time, Lapse)>, Stop> {
    let beat = if role.lease.is_some() && role.keepalive {
        *round.need::<kind::Signal>((Signal::Heartbeat, live.id.clone()))?
    } else {
        None
    };
    let work = match role.lease {
        Some(lease) if lease.breaks == Breaks::Work => {
            *round.need::<kind::Worked>(live.id.clone())?
        }
        Some(_) | None => None,
    };
    let attended = attended(role, live, fallen, round)?;
    end::due(role, live, Broken { beat, work }, attended, now)
        .map_err(|what| Stop::NotBuilt(NotBuilt(what)))
}

/// Returns whether the seat that holds a binding whose lease presence breaks is attended, by the
/// live registrations that cover it, those that fell due on the way not among them; none where the
/// lease is not one presence breaks, or the hold is a registration, whose holder is present.
fn attended(
    role: &Role,
    live: &Live,
    fallen: &Fallen,
    round: &mut Round<'_>,
) -> Result<Option<bool>, Stop> {
    let (Some(lease), Holder::Seat(seat)) = (role.lease, &live.holder) else {
        return Ok(Some(true));
    };
    if let Breaks::Work = lease.breaks {
        return Ok(None);
    }
    let covering = round.need::<kind::Holders>(seat.clone())?;
    Ok(Some(covering.iter().filter_map(self::live).any(
        |registration| {
            matches!(registration.holder, Holder::Principal(_)) && !fallen.ended(&registration.id)
        },
    )))
}

/// The bookmark of the take that began `live`, the one order in which holds are brought up to
/// date, by an act and by the courier (§8.1, step 4; §8.2): its token's generation, which a new
/// start moves only within the generation it began in, since a restore ends every hold made under
/// an earlier one (§9, clause 4), and the take's revision.
#[must_use]
pub const fn taken(live: &Live) -> Bookmark {
    Bookmark {
        generation: live.token.generation,
        revision: live.taken,
    }
}

/// A hold, where it is live.
const fn live(hold: &Hold) -> Option<&Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}

/// Returns the declaration of the role of the hold `live`.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] in `words` for a role that is not
/// declared.
pub fn declared<'r>(
    live: &Live,
    words: &'static str,
    round: &mut Round<'r>,
) -> Result<&'r Role, Stop> {
    round
        .need::<kind::Role>(region::of(&live.region).1.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault(words)))
}
