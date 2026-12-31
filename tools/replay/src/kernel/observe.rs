// SPDX-License-Identifier: Apache-2.0
//! The kernel's outputs in the kit's words: a verdict as a step's observation, and what a
//! reader sees as a read's answer. Only words are spelled here: every value is the kernel's. Each
//! fact's read is spelled in [`reads`].
//!
//! A task's read holds one field whose state no input the kernel takes yet can move: the hands at
//! its doors. It reads as it stands at a task's opening, which is what the model gives, until the
//! input that moves it is built and gives it state.

use kernel::ledger::State;
use kernel::ledger::budget;
use kernel::project::Seen;
use kernel::saying;
use kernel::saying::task;
use kernel::shape::act::Act;
use kernel::shape::ask::{Heard, Reacted, Replied, Verdict};
use kernel::shape::envelope::{Kind, Said};
use kernel::shape::ledger::{Entry, Fact, Outcome};
use kernel::shape::machine::Values;
use kernel::shape::parties::{Author, Capacity, Party};
use kernel::shape::seats::Hold;
use kernel::shape::turn::Item;
use serde_json::{Map, Value, json};

use crate::driver::{Fault, Observation};
use crate::kernel::observe::reads::{hold_read, holder, set_head, set_read, task_read};
use crate::kernel::spell::text;

/// Returns the observation a verdict gives (§13): its outcome, its refusal, its receipt and the
/// entries it appends. An act whose own entry is the plane's was admitted, and recorded only what
/// the plane did on its way: an apply whose plan's pass failed records the plane's `end` (§5).
///
/// # Errors
///
/// A [`Fault`] for an entry whose effect names a fact the verdict does not carry.
pub fn observation(verdict: &Verdict) -> Result<Observation, Fault> {
    let (outcome, refusal) = match &verdict.act {
        Ok(entry) => match entry.author {
            Author::Plane(_) => ("admitted", None),
            Author::Principal { .. } | Author::Owner(_) => (outcome(entry.outcome), None),
        },
        Err(refusal) => {
            let mut said = Map::new();
            said.insert("code".to_owned(), json!(refusal.code.0));
            if let Some(rule) = &refusal.rule {
                said.insert("rule".to_owned(), json!(rule.0));
            }
            if let Some((key, value)) = values(&refusal.values) {
                said.insert(key.to_owned(), value);
            } else if refusal.code.0 == UNDECLARED {
                said.insert("nearest".to_owned(), json!([]));
            }
            ("refused", Some(Value::Object(said)))
        }
    };
    let receipt = verdict.receipt.as_ref().map(receipt::said);
    let entries = verdict
        .entries()
        .map(|entry| self::entry(entry, &verdict.facts))
        .collect::<Result<Vec<_>, Fault>>()?;
    Ok(Observation {
        outcome: outcome.to_owned(),
        refusal,
        receipt,
        entries,
    })
}

/// Returns the observation of a step that decides nothing: `ok`, and no entry.
#[must_use]
pub fn nothing() -> Observation {
    Observation {
        outcome: "ok".to_owned(),
        refusal: None,
        receipt: None,
        entries: Vec::new(),
    }
}

/// Returns the observation a signal's outcome gives (§13): `ok`, or `refused` with its refusal,
/// and the entries that followed on its way.
///
/// # Errors
///
/// A [`Fault`] for an entry whose effect names a fact the outcome does not carry.
pub fn heard(heard: &Heard) -> Result<Observation, Fault> {
    let entries = followed(&heard.due, &heard.facts)?;
    let refusal = heard.kept.as_ref().err().map(|refusal| {
        let mut said = Map::new();
        said.insert("code".to_owned(), json!(refusal.code.0));
        Value::Object(said)
    });
    Ok(Observation {
        outcome: if refusal.is_some() { "refused" } else { "ok" }.to_owned(),
        refusal,
        receipt: None,
        entries,
    })
}

/// Returns the observation the courier's pass over `before` gives (§8.2): `ok`, and the entries it
/// recorded. An entry at a door names a fact the pass need not move, a task a hand's run-out
/// leaves where it is and a registration whose door's status changes, and so is read off `before`.
///
/// # Errors
///
/// A [`Fault`] for an entry whose effect names a fact neither the pass nor `before` carries.
pub fn reacted(reacted: &Reacted, before: &State) -> Result<Observation, Fault> {
    Ok(Observation {
        outcome: "ok".to_owned(),
        refusal: None,
        receipt: None,
        entries: followed(&reacted.due, &carried(&reacted.facts, before))?,
    })
}

/// Returns the observation a door's reply to a hand gives (§8.4): `ok`, and the entries it
/// recorded, each effect read as [`reacted`] reads one; or `refused` with the refusal of the take
/// it made, and no entry.
///
/// # Errors
///
/// As [`reacted`].
pub fn replied(replied: &Replied, before: &State) -> Result<Observation, Fault> {
    let refusal = replied
        .refused
        .as_ref()
        .map(|refusal| json!({"code": refusal.code.0}));
    Ok(Observation {
        outcome: if refusal.is_some() { "refused" } else { "ok" }.to_owned(),
        refusal,
        receipt: None,
        entries: followed(&replied.entries, &carried(&replied.facts, before))?,
    })
}

/// Returns `facts`, then each fact of `before`, for the kinds of the effects of entries.
fn carried(facts: &[Fact], before: &State) -> Vec<Fact> {
    facts
        .iter()
        .cloned()
        .chain(before.facts.values().cloned())
        .collect()
}

/// The plane's entries `due` as the kit writes them, each effect's kind read off `facts`.
fn followed(due: &[Entry], facts: &[Fact]) -> Result<Vec<Value>, Fault> {
    due.iter().map(|entry| self::entry(entry, facts)).collect()
}

/// An entry as the kit writes it (§1.1).
fn entry(entry: &Entry, facts: &[Fact]) -> Result<Value, Fault> {
    let effects = entry
        .effects
        .iter()
        .map(|effect| {
            let kind = facts
                .iter()
                .find_map(|fact| kind_of(fact, &effect.fact))
                .ok_or_else(|| Fault(format!("the verdict carries no fact `{}`", effect.fact.0)))?;
            Ok(json!({"kind": kind, "id": effect.fact.0}))
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let mut declared: Vec<Value> = entry.declared.said.iter().map(said).collect();
    let mut fields = entry.declared.fields.clone();
    fields.sort();
    declared.extend(
        fields
            .iter()
            .map(|(name, value)| json!([name.0, said(value)])),
    );
    if !entry.declared.budgets.is_empty() {
        return Err(Fault(
            "the kit's words for a budget declared are not spelled".to_owned(),
        ));
    }
    let mut said = json!({
        "generation": entry.generation.0,
        "revision": entry.revision.0,
        "time": entry.time.0,
        "author": author(&entry.author),
        "act": act(entry.act),
        "declared": declared,
        "outcome": outcome(entry.outcome),
        "effects": effects,
    });
    // A reaction's entry also says when it was due, and the id the plane derived for it.
    if let (Outcome::Applied { due }, Value::Object(fields)) = (entry.outcome, &mut said) {
        fields.insert("due".to_owned(), json!(due.0));
        fields.insert("id".to_owned(), json!(entry.id.0));
    }
    Ok(said)
}

/// One thing an act stated, as `declared` writes it (§1.1).
fn said(said: &Said) -> Value {
    match said {
        Said::Name(name) => json!(name.0),
        Said::Seat(seat) => json!(text(seat)),
        Said::Seats(seats) => Value::Array(seats.iter().map(|seat| json!(text(seat))).collect()),
        Said::Digest(digest) => json!(digest.0),
        Said::Number(number) => json!(number),
        Said::Waits(waits) => gated::waits(waits),
        Said::Lines(lines) => lines::written(lines),
    }
}

/// The code of a name that is not declared, whose refusal states its nearest valid names even
/// where none is near, as the kit writes it (§8.1); a capacity not held states none then.
const UNDECLARED: &str = "undeclared";

/// The values a refusal carries, by the kit's key for their kind; none where it carries none, or
/// no nearest name, and none for the line a message is past, nor for the address, the line and
/// the count a refusal of a send to several addresses names, which §13 does not observe (§8.1);
/// the nearest names of an address whose role is not declared as a missed name's; how a plan
/// stopped waiting as `state` (§5).
fn values(values: &Values) -> Option<(&'static str, Value)> {
    match values {
        Values::None
        | Values::Past { line: _, until: _ }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        } => None,
        Values::Nearest(names)
        | Values::Missed {
            address: _,
            nearest: names,
        } if names.is_empty() => None,
        Values::Nearest(names)
        | Values::Missed {
            address: _,
            nearest: names,
        } => Some(("nearest", names.iter().map(|name| json!(name.0)).collect())),
        Values::Recorded(id) => Some(("recorded", json!(id.0))),
        Values::Left(left) => Some(("left", json!(left.0))),
        Values::Holders(holders) => Some(("holders", holders.iter().map(holder).collect())),
        Values::State(state) => Some(("state", json!(state.0))),
    }
}

/// The kind of `fact`, as an effect names it, where its id is `id`.
fn kind_of(fact: &Fact, id: &kernel::shape::ledger::Id) -> Option<&'static str> {
    match fact {
        Fact::Hold(Hold::Live(live)) if live.id == *id => Some("hold"),
        Fact::Hold(Hold::Ended(ended)) if ended.id == *id => Some("hold"),
        Fact::Message(message) if message.id == *id => Some("message"),
        Fact::Task(found) if task::id(found) == id => Some("task"),
        Fact::Gated(found) if kernel::time::gated::id(found) == id => Some("gated act"),
        Fact::Set(found) if kernel::saying::set::id(found) == id => Some("set"),
        Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Role(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// An entry's author: `plane`, or the principal, the seat and the capacity.
fn author(author: &Author) -> Value {
    match author {
        Author::Plane(_) => json!("plane"),
        Author::Owner(principal) => {
            json!({"principal": principal.0.0, "seat": null, "capacity": null})
        }
        Author::Principal {
            principal,
            seat,
            capacity,
            chain: _,
        } => json!({
            "principal": principal.0.0,
            "seat": text(seat),
            "capacity": capacity.as_ref().map(|capacity| match capacity {
                Capacity::Seat(seat) => text(seat),
                Capacity::Hold(id) | Capacity::Grant(id) => id.0.clone(),
            }),
        }),
    }
}

/// An outcome's word (§1.1).
const fn outcome(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Admitted => "admitted",
        Outcome::Gated => "gated",
        Outcome::Applied { .. } => "applied",
    }
}

/// An act's word of §7's closed set, or a reaction's of §8.2's closed sum.
const fn act(act: Act) -> &'static str {
    match act {
        Act::Take => "take",
        Act::Hand => "transfer",
        Act::Send => "send",
        Act::Ask => "ask",
        Act::Promise => "promise",
        Act::Assign => "assign",
        Act::Amend => "amend",
        Act::Release => "release",
        Act::Refuse => "refuse",
        Act::Answer => "answer",
        Act::Report => "report",
        Act::Attend => "attend",
        Act::Cancel => "cancel",
        Act::Revoke => "revoke",
        Act::Post => "post",
        Act::Witness => "witness",
        Act::Apply => "apply",
        Act::Watch => "watch",
        Act::Rule => "rule",
        Act::Grant => "grant",
        Act::Open => "open",
        Act::Redact => "redact",
        Act::Reaction(reaction) => reaction.word(),
    }
}

/// Returns what a reader sees of a set's head, as the kit's answer to its read of `{"head": {"set":
/// ..}}` (§4.6, §13): `null` for nothing.
///
/// # Errors
///
/// A [`Fault`] for what is no set.
pub fn set_seen(seen: &Seen) -> Result<Value, Fault> {
    match seen {
        Seen::Nothing => Ok(Value::Null),
        Seen::Set(found) => Ok(set_head(found)),
        Seen::Hold { .. }
        | Seen::Seat { .. }
        | Seen::Head(_)
        | Seen::News(_)
        | Seen::Task { .. }
        | Seen::Message(_)
        | Seen::Budget(_)
        | Seen::Turn { .. }
        | Seen::Gated(_)
        | Seen::Door { .. }
        | Seen::Wakes(_) => Err(Fault("a set's head read of what is no set".to_owned())),
    }
}

/// Returns what a reader sees, as the kit's answer to its read (§13): `null` for nothing.
///
/// # Errors
///
/// A [`Fault`] for a value the kit has no word for.
pub fn seen(seen: &Seen) -> Result<Value, Fault> {
    Ok(match seen {
        Seen::Nothing => Value::Null,
        Seen::Hold { hold, tokens } => hold_read(hold, tokens)?,
        Seen::Seat {
            unattended,
            gated,
            vacant,
        } => json!({"unattended": unattended, "gated": gated, "vacant": vacant}),
        Seen::Head(served) => Value::Array(
            served
                .iter()
                .map(|served| json!({"word": item(served.word), "fact": served.fact.0}))
                .collect(),
        ),
        Seen::News(_) => return Err(Fault("a seat's news is spelled with its facts".to_owned())),
        Seen::Task {
            task,
            position,
            unattended,
            showings,
        } => task_read(task, (*position, *unattended, *showings)),
        Seen::Gated(found) => gated::read(found),
        Seen::Set(found) => set_read(found),
        Seen::Turn { turn, open } => json!({
            "open": open,
            "fetched": (saying::turn::tasks(saying::turn::fetched(turn)).into_iter())
                .map(|task| task.0.clone())
                .collect::<Vec<_>>(),
        }),
        Seen::Wakes(owed) => Value::Array(owed.iter().map(|id| json!(id.0)).collect()),
        Seen::Door { door, hands } => json!({
            "state": if hands.unreached { "unreached" } else { "present" },
            "outstanding": (hands.outstanding.iter())
                .map(|hand| json!([hand.task.0, hand.attempt]))
                .collect::<Vec<_>>(),
            "wait": door.wait.0,
            "push": door.carries == kernel::shape::hand::Carries::Push,
        }),
        Seen::Budget(carried) => json!({
            "amount": carried.budget.amount.0,
            "drawn_on": carried.budget.drawn_on.as_ref().map(|task| task.0.clone()),
            "allotted": carried.allotted.0,
            "used": carried.used.0,
            "left": budget::left(carried).0,
            "overrun": carried.overrun,
        }),
        Seen::Message(message) => {
            let author = match &message.envelope.source.author {
                Author::Principal { seat, .. } => json!(text(seat)),
                Author::Owner(_) | Author::Plane(_) => Value::Null,
            };
            let kind = match &message.envelope.kind {
                Kind::Message(Some(name)) => json!(name.0),
                Kind::Message(None) => Value::Null,
                Kind::Scope
                | Kind::Seat
                | Kind::Registration
                | Kind::Binding
                | Kind::Grant
                | Kind::Selection
                | Kind::Subscription
                | Kind::Task(_)
                | Kind::Report(_)
                | Kind::Record(_)
                | Kind::Clause
                | Kind::DeclaredName
                | Kind::Protocol => return Err(Fault("a message of no message's kind".to_owned())),
            };
            json!({
                "author": author,
                "to": party(&message.to)?,
                "about": message.envelope.about.as_ref().map(|about| about.fact.0.clone()),
                "kind": kind,
                "audience": null,
            })
        }
    })
}

/// A party as the kit writes it.
fn party(party: &Party) -> Result<Value, Fault> {
    match party {
        Party::Seat(seat) => Ok(json!(text(seat))),
        Party::Selection(selection) => Ok(Value::Array(
            selection
                .seats
                .iter()
                .map(|seat| json!(text(seat)))
                .collect(),
        )),
        Party::Scope(_) | Party::Plane(_) => Err(Fault("a party the kit writes no way".to_owned())),
    }
}

/// A head's word (§4.6).
const fn item(item: Item) -> &'static str {
    match item {
        Item::Task => "task",
        Item::Joined => "joined",
        Item::Ending => "ending",
        Item::Crossing => "crossing",
        Item::Aside => "aside",
        Item::Unreached => "unreached",
        Item::Ask => "ask",
        Item::JudgedGate => "judged-gate",
        Item::Unanswered => "unanswered",
        Item::RecordBelowFloor => "record-below-floor",
        Item::Notice => "notice",
    }
}

pub mod custodies;
mod gated;
mod lines;
pub mod news;
pub mod reads;
mod receipt;
pub mod seat;
#[cfg(test)]
mod tests;
