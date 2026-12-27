// SPDX-License-Identifier: Apache-2.0
//! The tasks a read of a seat names (§13, the read `{seat}`), in the kit's words: those that wait
//! there and those it sent, each list by the kernel's own functions over the state the space holds,
//! as the machine makes them over the store. `held` is none: it is what the registration a read is
//! made as holds, and the kit's read names none.

use kernel::ledger::State;
use kernel::project::seat;
use kernel::saying::task::{self, Position};
use kernel::shape::ledger::Id;
use kernel::shape::seats::Seat;
use kernel::shape::task::Task;
use serde_json::{Value, json};

use crate::driver::Built;
use crate::kernel::observe::reads::position;
use crate::kernel::spell::text;

/// Returns `read`, the counts a reader sees of `at`, with the tasks that `state` names there; as it is
/// where the reader sees no seat, or the read is not built.
#[must_use]
pub fn named(read: Built<Value>, at: Option<&Seat>, state: &State) -> Built<Value> {
    let (Built::Answered(Value::Object(mut read)), Some(at)) = (read.clone(), at) else {
        return read;
    };
    let tasks: Vec<&Task> = state.facts.values().filter_map(task::of).collect();
    let waiting: Vec<Id> = (tasks.iter())
        .filter(|found| task::to(found) == at && task::position(found) == Position::Waiting)
        .map(|found| task::id(found).clone())
        .collect();
    let served = state.heads.get(at).map_or(&[][..], Vec::as_slice);
    let waiting: Vec<&str> = (seat::in_order(&waiting, served).into_iter())
        .map(|(_, id)| id.0.as_str())
        .collect();
    let sent: Vec<Value> = (seat::sent(tasks, at).into_iter())
        .map(|found| {
            json!({
                "id": task::id(found).0,
                "to": text(task::to(found)),
                "position": position(task::position(found)),
                "opened_at": task::envelope(found).lifetime.started.0,
            })
        })
        .collect();
    read.insert("waiting".to_owned(), json!(waiting));
    read.insert("held".to_owned(), json!([]));
    read.insert("sent".to_owned(), Value::Array(sent));
    Built::Answered(Value::Object(read))
}
