// SPDX-License-Identifier: Apache-2.0
//! An act as the wire carries it (`wire::Act`), read as the kernel's (`Made`), admitted, and
//! answered in the wire's words: a receipt (`wire::Receipt`) where it landed or was a retry under
//! its id, and a refusal (`wire::Refusal`) with the guard that refused where the plane refused it.
//! It is the one place where the kernel's words meet the wire's, apart from `spell`, which writes
//! what the store holds and is never the wire's; so a driving adapter names no kernel type.
//!
//! What an act is made as, its `as`, is the kernel's closed choice (§2, §1.1): a seat, which the
//! act is made as; or `owner`, no seat. A take of a seat made as the seat it takes is a
//! registration in its taker's own name, which the kernel makes as no seat and records under the
//! seat taken (`Made::key`); a take of a seat made as another seat is made as that seat, and one
//! made as the owner stops, a registration saying the seat it takes. What each act states is read
//! from its `declared` (`speak/forms.rs`). An act this version does not know, one the machine does
//! not read from the wire, a form of one it reads that it does not, and an act that names a
//! capacity or states a generation stop as not built before the plane reads them, writing nothing; and so does one that says a hold it is made `under` where none is read (`speak/under.rs`).
//!
//! A refusal of an act is answered once the plane has counted it and committed what fell due on its
//! author's own facts on its way, such as the end of a hold of its author's whose term ran out
//! (§8.1, step 4): as the refusal of the reason its code names, where the wire's registry holds
//! one, and as a stop as not built otherwise, naming the code and the guard that refused, where one
//! did. Such a stop is no promise that nothing was written. A late act's receipt says how its task
//! had ended (`speak/late.rs`).
//!
//! A signal, a pull or a cursor, is heard and answered so in `speak/signals.rs`, by the same
//! reasons (`speak::reason`); it brings nothing up to date, so its stop is such a promise. A read and a
//! wait, which write nothing, are in `speak/reads.rs`; what is seen of a message, by a read and by
//! a pull alike, is in `speak/message.rs`.
//!
//! What a driving adapter asks of a machine, each of these in the wire's words alone, is [`Speak`],
//! in `speak/asks.rs`, which every machine speaks. The roles a server's settings declare are made
//! to stand by the owner's own `rule`s, as the wire carries them, in `speak/charter.rs`.

mod asks;
mod cards;
mod charter;
mod forms;
pub(crate) mod landed;
mod late;
mod limits;
mod message;
mod reads;
mod signals;
#[cfg(test)]
mod tests;
mod under;

pub use asks::Speak;
pub use charter::{Admits, Change, Changed, Charted, Said, failure};
pub use landed::{Landed, TaskEnded};
pub use limits::{Extra, Limited, Line, LineChanged, written};
pub use reads::{Awaited, Naming, SentTask, TaskWithMessages, TasksSent};
pub use signals::Heard;

use std::collections::BTreeMap;

use kernel::acts::{Made, Stated, Taking};
use kernel::shape::ledger::{Digest, Generation, Id, Name, Outcome, Space};
use kernel::shape::machine::{self, Decision, Referred, Values};
use kernel::shape::parties::{Attributes, Credential, Principal};
use kernel::shape::seats::{Holder, Seat};
use kernel::shape::task::Deferral;
use store::{Anchor, Beside, Ledger};
use wire::{
    Act, ActOutcome, Fact, FactKind, MadeAs, Open, Receipt, Refusal, Text, Wake, WakeDecision,
};

use crate::machine::{Admission, Failed, Machine};

/// What the machine answers an act the wire carried, in the wire's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acted {
    /// The act landed, or was a retry under its id of an act recorded with the same digest, which
    /// is answered as it was recorded: its receipt.
    Receipt(Receipt),
    /// The plane refused it (§8.1): the refusal, its reason the kernel's code, and the guard that
    /// refused, by its name in §6.7, where one did; or the host's settings did, `chartered`, a
    /// `rule` of a role they declare, by no guard.
    Refused {
        /// The refusal.
        refusal: Refusal,
        /// The guard that refused, where one did.
        rule: Option<Text>,
    },
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Admits the act `act` as the wire carries it, made by the principal named `principal`, for
    /// which the identity seam asserts `asserted`, by name, in the space the machine serves: read
    /// as the kernel's act ([`made`]), admitted ([`Machine::admit_asserted`]) with its content's
    /// bytes as the JSON library writes them, and answered in the wire's words.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the machine does not read the act from the wire, as
    /// [`made`] says, writing nothing; or where the plane refused it with a code the wire's
    /// registry does not hold, once it was counted and what fell due on its way committed; and
    /// whatever [`Machine::admit`] fails with.
    pub async fn act(
        &self,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        act: &Act,
    ) -> Result<Acted, Failed> {
        let made = made(&self.setting.space, principal, act)?;
        let content = match &act.content {
            Some(content) => serde_json::to_vec(content)
                .map_err(|error| Failed::Fault(format!("an act's content: {error}")))?,
            None => Vec::new(),
        };
        let acting = Principal(Name(principal.as_str().to_owned()));
        let asserted: Attributes = (asserted.iter())
            .map(|(name, value)| (Name(name.clone()), value.clone()))
            .collect();
        let admission = (self.admit_asserted(&acting, &asserted, &made, &content)).await?;
        let late = self.late(&admission).await?;
        Ok(acted(act, &made, admission)?.saying(late))
    }
}

/// Returns the kernel's act that `act`, as the wire carries it, made by the principal named
/// `principal` in `space`, is: what it is made as, its id and its digest, the wire's, and what it
/// states.
///
/// # Errors
///
/// Not built, naming what the machine reads, for an act this version does not know, one the machine does not read from the wire, a form of one it reads that it does not, a seat not written `<role>/<key>`,
/// a take of a seat made as the owner, an act that names a capacity or states the generation it read, and one that says a hold it is made under where none is read.
pub fn made(space: &Space, principal: &Text, act: &Act) -> Result<Made, Failed> {
    if act.capacity.is_some() {
        return Err(Failed::NotBuilt(
            "the machine reads no act from the wire that names a capacity".to_owned(),
        ));
    }
    if act.generation.is_some() {
        return Err(Failed::NotBuilt(
            "the machine reads no act from the wire that states the generation it read".to_owned(),
        ));
    }
    let stated = forms::stated(space, act)?;
    let seat = made_as(space, &act.made_as, &stated)?;
    let digest = act
        .digest()
        .map_err(|error| Failed::NotBuilt(error.to_string()))?;
    Ok(Made {
        credential: Credential(principal.as_str().to_owned()),
        space: space.clone(),
        seat,
        capacity: None,
        under: under::read(act, &stated)?,
        id: Id(act.id.as_str().to_owned()),
        digest: Digest(digest.as_str().to_owned()),
        stated,
    })
}

/// Returns the seat an act that states `stated` is made as, from its `as`: the seat it names, but
/// none for a registration, a take of the seat it is made as; none for the owner, but a take of a
/// seat, which stops.
fn made_as(space: &Space, made_as: &MadeAs, stated: &Stated) -> Result<Option<Seat>, Failed> {
    let taken = if let Stated::Take(Taking::Seat(take)) = stated {
        Some(&take.seat)
    } else {
        None
    };
    if let MadeAs::Seat(text) = made_as {
        let seat = forms::seat(space, text)?;
        return Ok((taken != Some(&seat)).then_some(seat));
    }
    if *made_as == MadeAs::Owner {
        return match taken {
            Some(_) => Err(Failed::NotBuilt(
                "a take of a seat is made as the seat it takes, `{\"seat\":\"<role>/<key>\"}`, never as `owner`"
                    .to_owned(),
            )),
            None => Ok(None),
        };
    }
    Err(Failed::NotBuilt(format!(
        "the machine reads an act made as a seat or as `owner`, and no other: {made_as:?}"
    )))
}

/// Returns what the machine answers `act`, read as `made`, that came to `admission`.
fn acted(act: &Act, made: &Made, admission: Admission) -> Result<Acted, Failed> {
    match admission {
        Admission::Landed { verdict, .. } | Admission::Retried { verdict } => {
            receipt(act, made, verdict.receipt.as_ref()).map(Acted::Receipt)
        }
        Admission::Chartered { role } => Ok(Acted::Refused {
            refusal: Refusal::chartered(
                &Text::new(&role.0)
                    .map_err(|error| Failed::Fault(format!("a role `{}`: {error}", role.0)))?,
            ),
            rule: None,
        }),
        Admission::LimitChartered { line } => Ok(Acted::Refused {
            refusal: Refusal::limit_chartered(
                &Text::new(&line.0)
                    .map_err(|error| Failed::Fault(format!("a line `{}`: {error}", line.0)))?,
            ),
            rule: None,
        }),
        Admission::Refused { verdict, .. } => match verdict.act {
            Err(refusal) => refused(&refusal),
            Ok(entry) => Err(Failed::Fault(format!(
                "a refused act whose verdict carries its entry `{}`",
                entry.id.0
            ))),
        },
    }
}

/// Returns the wire's receipt of `act`, read as `made`, from what the kernel answered it: its id
/// and its digest, the outcome recorded with what it opened, each fact it opened or holds, of the
/// kind its act opens, or the message that joined a task, the decision on the wake it asked for or owed, where it decided one, and the incarnation of the hold a take of a seat began or joined.
fn receipt(act: &Act, made: &Made, answered: Option<&machine::Receipt>) -> Result<Receipt, Failed> {
    let mut receipt = Receipt::new(act).map_err(|error| Failed::NotBuilt(error.to_string()))?;
    let Some(answered) = answered else {
        return Ok(receipt);
    };
    let Some(kind) = opens(&made.stated, answered.outcome) else {
        return Err(Failed::Fault(
            "the kernel answered a receipt for an act that opens and holds nothing".to_owned(),
        ));
    };
    let (kind, ids) = match &answered.refers {
        Referred::One(id) => (kind, std::slice::from_ref(id)),
        Referred::Message(id) => (FactKind::Message, std::slice::from_ref(id)),
        Referred::Several(ids) => (kind, ids.as_slice()),
    };
    for id in ids {
        let fact = Text::new(&id.0)
            .map_err(|error| Failed::Fault(format!("a fact's id `{}`: {error}", id.0)))?;
        receipt.opened.push(Fact::new(kind, fact));
    }
    receipt.outcome = answered.outcome.map(|outcome| {
        Open::Known(match outcome {
            Outcome::Admitted => ActOutcome::Admitted,
            Outcome::Gated => ActOutcome::Gated,
            Outcome::Applied { due: _ } => ActOutcome::Applied,
        })
    });
    receipt.wake = answered.wake.map(wake);
    receipt.incarnation = answered.incarnation.map(|Generation(at)| at.into());
    Ok(receipt)
}

/// Returns the wire's words for the decision on a wake that a receipt carries (§13, `{receipt}`
/// `wake`): `granted`, and `at the pass` for a gated send's, with no reason; `folded`, by the
/// fold; and `deferred`, by the guard, the principal's share or the card.
fn wake(decision: Decision) -> Wake {
    let (decision, why) = match decision {
        Decision::Granted => (WakeDecision::Granted, None),
        Decision::AtThePass => (WakeDecision::AtThePass, None),
        Decision::Folded => (WakeDecision::Folded, Some("fold")),
        Decision::Deferred(Deferral::Guard) => (WakeDecision::Deferred, Some("guard")),
        Decision::Deferred(Deferral::Share) => (WakeDecision::Deferred, Some("share")),
        Decision::Deferred(Deferral::Card) => (WakeDecision::Deferred, Some("card")),
    };
    let mut wake = Wake::new(decision);
    wake.why = why.and_then(|why| Text::new(why).ok());
    wake
}

/// Returns the kind of what an act that states `stated` and was recorded with `outcome` opens or
/// holds, which its receipt refers to: the gated act a send gated at its admission waits as (§5);
/// a send's tasks, or its set where it states a line; the hold a take of a seat begins; the task a
/// take of one takes; none for any other act (§13).
const fn opens(stated: &Stated, outcome: Option<Outcome>) -> Option<FactKind> {
    match stated {
        Stated::Send(_) if matches!(outcome, Some(Outcome::Gated)) => Some(FactKind::GatedAct),
        Stated::Send(send) if send.set.is_some() => Some(FactKind::Set),
        Stated::Send(_) | Stated::Take(Taking::Task(_) | Taking::Amendment(_)) => {
            Some(FactKind::Task)
        }
        Stated::Take(Taking::Seat(_)) => Some(FactKind::Hold),
        Stated::Amend(_)
        | Stated::Answer(_)
        | Stated::Ask(_)
        | Stated::Assign(_)
        | Stated::Attend(_)
        | Stated::Cancel(_)
        | Stated::Refuse(_)
        | Stated::Release(_)
        | Stated::Report(_)
        | Stated::Revoke(_)
        | Stated::Rule(_)
        | Stated::Witness(_) => None,
    }
}

/// A code of the kernel's refusals, with what makes the wire's refusal of the reason it names
/// from the values the kernel's refusal carries.
type Reasoned = (&'static str, fn(&Values) -> Result<Refusal, Failed>);

/// Each code of the kernel's refusals, of an act or of a signal, that the wire's registry holds,
/// with what makes its refusal. `not_held` and `fetch_unnamed` are a pull's alone; `built_in` an
/// act's on the scope's built-in role, `owner` (§6.1), and on a built-in meter (§1.5), which no
/// act the machine reads from the wire declares; `closed` an act's on what has ended; and
/// `not_eligible`, `undeclared` and `no_power` an act's against what the charter holds, the second
/// with the declared names nearest the one it gave; and `superseded` an act's, a take of a seat or any other, that says an incarnation a new start replaced (§3.3).
const REASONS: [Reasoned; 53] = [
    ("id_conflict", conflict),
    ("pair", |_| Ok(Refusal::pair())),
    ("turn_ended", |_| Ok(Refusal::turn_ended())),
    ("repeat", |_| Ok(Refusal::repeat())),
    ("not_holder", |_| Ok(Refusal::not_holder())),
    ("not_custodian", |_| Ok(Refusal::not_custodian())),
    ("not_owed", |_| Ok(Refusal::not_owed())),
    ("no_such_turn", |_| Ok(Refusal::no_such_turn())),
    ("not_held", |_| Ok(Refusal::not_held())),
    ("fetch_unnamed", |_| Ok(Refusal::fetch_unnamed())),
    ("built_in", |_| Ok(Refusal::built_in())),
    ("closed", |_| Ok(Refusal::closed())),
    ("not_eligible", |_| Ok(Refusal::not_eligible())),
    ("undeclared", undeclared),
    ("no_power", |_| Ok(Refusal::no_power())),
    ("superseded", |_| Ok(Refusal::superseded())),
    ("rate", |_| Ok(Refusal::rate())),
    ("burst", |_| Ok(Refusal::burst())),
    ("hops", |_| Ok(Refusal::hops())),
    ("cap", |_| Ok(Refusal::cap())),
    ("share", |_| Ok(Refusal::share())),
    ("selection_cap", |_| Ok(Refusal::selection_cap())),
    ("selection_repeats", |_| Ok(Refusal::selection_repeats())),
    ("line_below_one", |_| Ok(Refusal::line_below_one())),
    ("line_over_one_copy", |_| Ok(Refusal::line_over_one_copy())),
    ("line_past_copies", |_| Ok(Refusal::line_past_copies())),
    ("more_copies_than_places", |_| {
        Ok(Refusal::more_copies_than_places())
    }),
    ("full", full),
    ("gated", |_| Ok(Refusal::gated())),
    ("taken", |_| Ok(Refusal::taken())),
    ("revoked", |_| Ok(Refusal::revoked())),
    ("one_copy_each", |_| Ok(Refusal::one_copy_each())),
    ("not_a_registration", |_| Ok(Refusal::not_a_registration())),
    ("capacity_ended", capacity_ended),
    ("no_such_fact", |_| Ok(Refusal::no_such_fact())),
    ("no_change", |_| Ok(Refusal::no_change())),
    ("no_offer", |_| Ok(Refusal::no_offer())),
    ("cancel_the_root", |_| Ok(Refusal::cancel_the_root())),
    ("not_set_aside", |_| Ok(Refusal::not_set_aside())),
    ("reason_class", |_| Ok(Refusal::reason_class())),
    ("answer_a_copy", |_| Ok(Refusal::answer_a_copy())),
    ("not_an_ask", |_| Ok(Refusal::not_an_ask())),
    ("not_asked", |_| Ok(Refusal::not_asked())),
    ("not_distinct", |_| Ok(Refusal::not_distinct())),
    ("turn_unnamed", |_| Ok(Refusal::turn_unnamed())),
    (
        "parent_without_turn",
        |_| Ok(Refusal::parent_without_turn()),
    ),
    ("not_fetched", |_| Ok(Refusal::not_fetched())),
    ("parent_unnamed", |_| Ok(Refusal::parent_unnamed())),
    ("over_budget", over_budget),
    ("overrun", |_| Ok(Refusal::overrun())),
    (
        "budget_without_task",
        |_| Ok(Refusal::budget_without_task()),
    ),
    ("undeclared_meter", |_| Ok(Refusal::undeclared_meter())),
    ("negative_cost", |_| Ok(Refusal::negative_cost())),
];

/// Returns whether the wire's registry holds a reason for the kernel's refusal code `code`: each
/// code the plane answers in the wire's words; any other stops as not built.
///
/// # Examples
///
/// ```
/// assert!(munus_machine::speak::worded("burst"));
/// assert!(!munus_machine::speak::worded("plan_ended"));
/// ```
#[must_use]
pub fn worded(code: &str) -> bool {
    REASONS.iter().any(|(known, _)| *known == code)
}

/// Returns the refusal `undeclared`, with the declared names nearest the one the act gave, which
/// the kernel's refusal carries (§8.1), nearest first; none where it carries none.
fn undeclared(values: &Values) -> Result<Refusal, Failed> {
    Ok(Refusal::undeclared(&named(values)?))
}

/// Returns the refusal `capacity_ended`, with the capacities its author holds at the seat it acts
/// as, nearest the one it named first, which the kernel's refusal carries (§8.1); none where it
/// carries none.
fn capacity_ended(values: &Values) -> Result<Refusal, Failed> {
    Ok(Refusal::capacity_ended(&named(values)?))
}

/// Returns the names `values` carries as the nearest of a lookup that missed, each a text, nearest
/// first; none where it carries none.
fn named(values: &Values) -> Result<Vec<Text>, Failed> {
    let nearest = match values {
        Values::Nearest(names) => names.as_slice(),
        Values::None | Values::Recorded(_) | Values::Left(_) | Values::Holders(_) => &[],
    };
    (nearest.iter())
        .map(|name| {
            Text::new(&name.0)
                .map_err(|error| Failed::Fault(format!("a nearest name `{}`: {error}", name.0)))
        })
        .collect()
}

/// Returns the refusal `full`, naming who holds the seat's places, which the kernel's refusal
/// carries as its role's `listed` lets the taker read (§3.3): a principal by its name, the agent's
/// seat of a binding as `<role>/<key>`.
fn full(values: &Values) -> Result<Refusal, Failed> {
    let holders = match values {
        Values::Holders(holders) => holders.as_slice(),
        Values::None | Values::Nearest(_) | Values::Recorded(_) | Values::Left(_) => &[],
    };
    let named = (holders.iter())
        .map(|holder| {
            let said = match holder {
                Holder::Principal(principal) => principal.0.0.clone(),
                Holder::Seat(seat) => format!("{}/{}", seat.role.0, seat.point.0),
            };
            Text::new(&said).map_err(|error| Failed::Fault(format!("a holder `{said}`: {error}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Refusal::full(&named))
}

/// Returns the refusal `over_budget`, saying what is left of the budget the send would draw on,
/// which the kernel's refusal carries (§1.5).
fn over_budget(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Left(left) => Text::new(&left.0.to_string())
            .map(|left| Refusal::over_budget(&left))
            .map_err(|error| Failed::Fault(format!("what is left `{}`: {error}", left.0))),
        Values::None | Values::Nearest(_) | Values::Recorded(_) | Values::Holders(_) => {
            Err(Failed::Fault(
                "the kernel refused a send `over_budget` that says nothing of what is left"
                    .to_owned(),
            ))
        }
    }
}

/// Returns the refusal `id_conflict`, naming what the act recorded under the id refers to, which
/// the kernel's refusal carries, as a retry would see it (§8.1, step 2; §9, clause 3).
fn conflict(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Recorded(id) => Text::new(&id.0)
            .map(|recorded| Refusal::id_conflict(Some(&recorded)))
            .map_err(|error| Failed::Fault(format!("a recorded fact's id `{}`: {error}", id.0))),
        Values::None | Values::Nearest(_) | Values::Left(_) | Values::Holders(_) => {
            Err(Failed::Fault(
                "the kernel refused an act `id_conflict` that names nothing recorded under its id"
                    .to_owned(),
            ))
        }
    }
}

/// Returns the wire's answer to an act the kernel refused with `refusal`.
///
/// # Errors
///
/// As [`reason`]: the plane has counted the refusal by then, and committed what fell due on its
/// author's own facts.
fn refused(refusal: &machine::Refusal) -> Result<Acted, Failed> {
    let (refusal, rule) = reason("act", refusal)?;
    Ok(Acted::Refused { refusal, rule })
}

/// Returns the wire's refusal of the reason the kernel's code in `refusal` names, of what is named
/// `what`, an act or a signal, and the guard that refused, where one did: the one place where a
/// kernel's code finds its reason.
///
/// # Errors
///
/// Not built, naming the code and the guard that refused, where one did, for a code the wire's
/// registry does not hold; and a fault, where the kernel's refusal does not carry what its reason
/// names, or the guard's name is no text.
pub(super) fn reason(
    what: &str,
    refusal: &machine::Refusal,
) -> Result<(Refusal, Option<Text>), Failed> {
    let code = refusal.code.0.as_str();
    let Some((_, made)) = REASONS.iter().find(|(known, _)| *known == code) else {
        let by = (refusal.rule.as_ref())
            .map_or_else(String::new, |rule| format!(", by the guard `{}`", rule.0));
        return Err(Failed::NotBuilt(format!(
            "the plane refused the {what} `{code}`, a code the wire's registry does not hold{by}"
        )));
    };
    let rule = match &refusal.rule {
        Some(rule) => Some(
            Text::new(&rule.0)
                .map_err(|error| Failed::Fault(format!("a refusal's rule: {error}")))?,
        ),
        None => None,
    };
    Ok((made(&refusal.values)?, rule))
}
