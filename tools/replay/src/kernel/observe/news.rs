// SPDX-License-Identifier: Apache-2.0
//! A seat's news (§4.6, §13), in the kit's words: what a head holds of each item, what the item is,
//! by the message and the task it names, and its mark.
//!
//! A mark is the driver's own spelling of what the specification says one holds, the seat, the
//! space's generation and the item's place on the seat's head: a vector names each, `@mark1`, and
//! gives it back as it came, so its spelling is compared nowhere.

use kernel::ledger::State;
use kernel::project::Seen;
use kernel::saying::{ending, task};
use kernel::shape::ledger::{Fact, Generation};
use kernel::shape::parties::Party;
use kernel::shape::seats::Seat;
use kernel::shape::turn::{Cursor, Head, Item, Served};
use serde_json::{Map, Value, json};

use crate::driver::Fault;
use crate::kernel::observe::reads::ended;
use crate::kernel::spell::text;

/// Returns what a reader sees of a seat's news, as the kit's answer to its read of `{"news": ..}`:
/// `null` for nothing. What each item says beyond its word, its fact and its mark is of the message
/// and of the task it names, as `state` holds them.
///
/// # Errors
///
/// A [`Fault`] for what is no seat's news.
pub fn seen(seen: &Seen, state: &State) -> Result<Value, Fault> {
    match seen {
        Seen::Nothing => Ok(Value::Null),
        Seen::News(news) => Ok(news.iter().map(|(at, it)| item(*at, it, state)).collect()),
        Seen::Hold { .. }
        | Seen::Seat { .. }
        | Seen::Head(_)
        | Seen::Task { .. }
        | Seen::Message(_)
        | Seen::Budget(_)
        | Seen::Turn { .. }
        | Seen::Gated(_)
        | Seen::Set(_)
        | Seen::Door { .. }
        | Seen::Wakes(_) => Err(Fault("a seat's news read of what is none".to_owned())),
    }
}

/// Returns the item `served`, whose mark holds `at`.
fn item(at: Cursor, served: &Served, state: &State) -> Value {
    let mut item = Map::new();
    let mut says = |key: &str, value: Value| item.insert(key.to_owned(), value);
    says("word", json!(super::item(served.word)));
    says("fact", json!(served.fact.0));
    match (served.word, state.facts.get(&served.fact)) {
        (Item::Joined, Some(Fact::Message(message))) => {
            let about = message.envelope.about.as_ref();
            says("about", json!(about.map(|about| about.fact.0.clone())));
        }
        (Item::Ending, Some(Fact::Task(found))) => {
            let from = match task::sender(task::envelope(found)) {
                Some(Party::Seat(seat)) => json!(text(seat)),
                Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => Value::Null,
            };
            let (ending, detail) = ended(found);
            says("from", from);
            says("to", json!(text(task::to(found))));
            says("ending", ending);
            if !detail.is_null() {
                says("detail", detail);
            }
            says("message", json!(task::message(found).0));
            if let Some(answer) = ending::answered_among(found).last() {
                says("answer", json!(answer.0));
            }
        }
        _ => {}
    }
    says("mark", json!(mark(&served.seat, at)));
    Value::Object(item)
}

/// Returns the mark of the item of the news of `seat` at `at`.
fn mark(seat: &Seat, at: Cursor) -> String {
    format!("{}.{}@{}", at.generation.0, at.position.0, text(seat))
}

/// Returns what `mark` holds, where it is one of the news of `seat`.
#[must_use]
pub fn read(seat: &Seat, given: &str) -> Option<Cursor> {
    let (generation, position) = given.split_once('@')?.0.split_once('.')?;
    let at = Cursor {
        generation: Generation(generation.parse().ok()?),
        position: Head(position.parse().ok()?),
    };
    (mark(seat, at) == given).then_some(at)
}
