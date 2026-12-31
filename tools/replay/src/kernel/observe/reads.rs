// SPDX-License-Identifier: Apache-2.0
//! The reads of a fact in the kit's words: a hold, who holds and how a hold ended; a task, with
//! the set it is a copy under; and a set, with its tally and its head (§13).

use kernel::saying::set as owing;
use kernel::saying::task::{self, Position};
use kernel::shape::saying::{ClosingRule, Counted, Ending as Closed, Of, Rest, Set, SetDefault};
use kernel::shape::seats::{Ending, Hold, Holder, Lapse, Region};
use kernel::shape::task::{By, Canceled, Custodian, Ending as Ended, Reason, Task};
use serde_json::{Map, Value, json};

use crate::driver::Fault;
use crate::kernel::spell::text;

/// A hold's read (§13).
///
/// # Errors
///
/// A [`Fault`] for a hold of a region, or an ending, the kit has no words for.
pub fn hold_read(
    hold: &Hold,
    tokens: &[(
        kernel::shape::parties::Principal,
        kernel::shape::seats::Token,
    )],
) -> Result<Value, Fault> {
    let (holder, region, generation, units) = match hold {
        Hold::Live(live) => (&live.holder, &live.region, live.generation, live.units),
        Hold::Ended(ended) => (&ended.holder, &ended.region, ended.generation, ended.units),
    };
    let seat = match region {
        Region::Seat(seat) => text(seat),
        Region::Prefix {
            space: _,
            role,
            prefix,
        } => format!("{}/{}", role.0, prefix.0),
        Region::Interval { .. } | Region::All { .. } => {
            return Err(Fault(
                "the kit's words for a hold of an interval or of every seat are not spelled"
                    .to_owned(),
            ));
        }
    };
    let holder = self::holder(holder);
    let (live, ended, ended_at) = match hold {
        Hold::Live(_) => (true, Value::Null, Value::Null),
        Hold::Ended(ended) => (false, json!(ending(&ended.ending)?), json!(ended.ended.0)),
    };
    let mut read = json!({
        "seat": seat, "holder": holder, "live": live, "ended": ended,
        "ended_at": ended_at, "generation": generation.0, "units": units,
    });
    if live && let Value::Object(fields) = &mut read {
        let token: Map<String, Value> = tokens
            .iter()
            .map(|(principal, token)| {
                let value = token.revision.map_or_else(
                    || json!({"generation": token.generation.0, "orders": false}),
                    |revision| json!({"generation": token.generation.0, "revision": revision.0}),
                );
                (principal.0.0.clone(), value)
            })
            .collect();
        fields.insert("token".to_owned(), Value::Object(token));
    }
    Ok(read)
}

/// Who holds, as the kit writes it: a principal by its name, a seat as `<role>/<point>`.
#[must_use]
pub fn holder(holder: &Holder) -> Value {
    match holder {
        Holder::Principal(principal) => json!(principal.0.0),
        Holder::Seat(seat) => json!(text(seat)),
    }
}

/// How a hold ended, as the kit writes it.
fn ending(ending: &Ending) -> Result<&'static str, Fault> {
    match ending {
        Ending::Release => Ok("released"),
        Ending::Lapse(Lapse::Lease) => Ok("lapsed"),
        Ending::Lapse(Lapse::Term) => Ok("expired"),
        Ending::Lapse(Lapse::Revoke) => Ok("revoked"),
        Ending::Lapse(Lapse::Restore) => Ok("generation"),
        Ending::Lapse(Lapse::Source) | Ending::Hand(_) => Err(Fault(
            "the kit's word for this ending of a hold is not spelled".to_owned(),
        )),
    }
}

/// A task's position, by the word the text gives it (§4.5).
#[must_use]
pub const fn position(position: Position) -> &'static str {
    match position {
        Position::Gated => "gated",
        Position::Waiting => "waiting",
        Position::Taken => "taken",
        Position::Working => "working",
        Position::InputRequired => "input-required",
        Position::SetAside => "set aside",
        Position::Closed => "closed",
    }
}

/// A task's read (§13), from the task, its position and whether it is unattended.
#[must_use]
pub fn task_read(found: &Task, (position, unattended, showings): (Position, bool, u32)) -> Value {
    let envelope = task::envelope(found);
    let custodian = match found {
        Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => None,
        Task::Taken(taken) => Some(&taken.custody.custodian),
        Task::Working(working) => Some(&working.custody.custodian),
    };
    let custodian = match custodian {
        Some(Custodian::Runtime(runtime)) => json!(runtime.principal.0.0),
        Some(Custodian::Seat { seat: _, principal }) => json!(principal.0.0),
        None => Value::Null,
    };
    let history = task::history(found);
    let (ending, detail) = ended(found);
    json!({
        "to": text(task::to(found)),
        "position": self::position(position),
        "generation": envelope.lifetime.generation.0,
        "custodian": custodian,
        "ending": ending,
        "detail": detail,
        "deadline": task::deadline(envelope).map(|time| time.0),
        "parent": envelope.source.parent.as_ref().map(|parent| parent.0.clone()),
        "set": history.set.as_ref().map(|set| set.0.clone()),
        "unattended": unattended,
        "input_required": position == Position::InputRequired,
        "set_aside": position == Position::SetAside
            || matches!(found, Task::Closed(closed) if closed.aside.is_some()),
        "showings": showings,
        "releases": history.releases,
        "redrives": history.redrives,
        "joined": history.joined.len(),
        "hands": (history.hands.counts.iter())
            .map(|(principal, count)| (principal.0.0.clone(), json!(count)))
            .collect::<Map<String, Value>>(),
        "turn": history.turn.as_ref().map(|turn| turn.0.clone()),
        "offer": history.offer.map(|offer| offer.0),
    })
}

/// Returns how `found` ended and the detail of its ending, as the kit writes them (§4.5): `null`
/// for each it does not have.
#[must_use]
pub fn ended(found: &Task) -> (Value, Value) {
    let ended = match found {
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
        Task::Closed(closed) => Some(closed.ending),
    };
    match ended {
        None => (Value::Null, Value::Null),
        Some(Ended::Completed(by)) => (
            json!("completed"),
            json!(match by {
                By::Attention => "attention",
                By::Answer => "answer",
                By::Report => "report",
            }),
        ),
        Some(Ended::Refused(reason)) => (
            json!("refused"),
            json!(match reason {
                Reason::Declined => "declined",
                Reason::Failed => "failed",
                Reason::Gone => "gone",
            }),
        ),
        Some(Ended::Canceled(Canceled::Party)) => (json!("canceled"), Value::Null),
        Some(Ended::Canceled(Canceled::Close)) => (json!("canceled"), json!("at the close")),
        Some(Ended::Expired) => (json!("expired"), Value::Null),
    }
}

/// A set's read (§13): whether it is open; its ending, with its detail and its reason; its line
/// as `{"n": ..}`, a number or the line's word; its `rest` and its default; an ask's parent, which a
/// set of copies has none of, and its expected set, in order, none for copies; its copies, none for
/// an ask; an ask's answers, each principal's latest kind; what it counted, in the order of their
/// names: the principals, by name, or, where it counts each address of a selection apart,
/// `[seat, principal]` for each; its late answers; and its deadline.
#[must_use]
pub fn set_read(found: &Set) -> Value {
    let ending = match found {
        Set::Open(_) => None,
        Set::Closed(closed) => Some(closed.ending),
    };
    let (said, detail, reason) = match ending {
        None => (Value::Null, Value::Null, Value::Null),
        Some(Closed::Completed) => (json!("completed"), json!("line met"), Value::Null),
        Some(Closed::Refused(default)) => (json!("refused"), json!(word(default)), json!("failed")),
        Some(Closed::Expired(default)) => (json!("expired"), json!(word(default)), Value::Null),
        Some(Closed::Canceled) => (json!("canceled"), Value::Null, Value::Null),
    };
    let closing = owing::closing(found);
    let line = match closing.line {
        ClosingRule::One => json!(1),
        ClosingRule::KOfN(k) => json!(k),
        ClosingRule::Majority => json!("majority"),
        ClosingRule::All => json!("all"),
        ClosingRule::None => json!("none"),
    };
    let tally = owing::tally(found);
    let mut counted: Vec<Value> = match &tally.counted {
        Counted::Principals(principals) => principals
            .iter()
            .map(|principal| json!(principal.0.0))
            .collect(),
        Counted::Addresses(addresses) => addresses
            .iter()
            .map(|(seat, principal)| json!([text(seat), principal.0.0]))
            .collect(),
        Counted::Answers(answers) => answers
            .iter()
            .map(|(principal, _)| json!(principal.0.0))
            .collect(),
    };
    let answers: Map<String, Value> = match &tally.counted {
        Counted::Answers(answers) => answers
            .iter()
            .map(|(principal, kind)| (principal.0.0.clone(), json!(kind.0)))
            .collect(),
        Counted::Principals(_) | Counted::Addresses(_) => Map::new(),
    };
    let (parent, expected) = match owing::held_for(found) {
        Of::Ask(asked) => (
            asked
                .parent
                .as_ref()
                .map_or(Value::Null, |parent| json!(parent.0)),
            json!(asked.expected.iter().map(text).collect::<Vec<_>>()),
        ),
        Of::Copies(_) => (Value::Null, Value::Null),
    };
    counted.sort_unstable_by_key(Value::to_string);
    json!({
        "open": owing::open(found),
        "ending": said,
        "detail": detail,
        "reason": reason,
        "line": {"n": line},
        "rest": match closing.rest {
            Rest::Cancel => "cancel",
            Rest::Detach => "detach",
        },
        "default": word(closing.default),
        "parent": parent,
        "expected": expected,
        "copies": owing::copies(found).iter().map(|id| id.0.as_str()).collect::<Vec<_>>(),
        "answers": answers,
        "counted": counted,
        "late": tally.late.iter().map(|principal| principal.0.0.as_str()).collect::<Vec<_>>(),
        "deadline": owing::deadline(found).0,
    })
}

/// A set's head as the kit reads it: the ending of each copy served to its tally, in order (§4.6).
#[must_use]
pub fn set_head(found: &Set) -> Value {
    Value::Array(
        owing::tally(found)
            .served
            .iter()
            .map(|copy| json!({"word": "ending", "fact": copy.0}))
            .collect(),
    )
}

/// A set's default, as the kit writes it.
const fn word(default: SetDefault) -> &'static str {
    match default {
        SetDefault::Stop => "stop",
        SetDefault::Proceed => "proceed",
        SetDefault::Escalate => "escalate",
    }
}

#[cfg(test)]
mod tests;
