// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::hand`, and of a door and a card of its
//! `shape::seats`: what the plane keeps of a door between its calls, and the door's and the card's
//! signals.

use kernel::shape::ledger::Bookmark;
use kernel::shape::seats::Seat;
use kernel::shape::{hand, seats};
use serde_json::Value;

use super::Spelling;

fields!(hand::Hands {
    outstanding,
    unreached,
    changes,
    queue
});

/// A key in a door's queue is spelled as a list, not an object: its task, its key's space, role
/// and point, the generation and the revision of the entry that made it, that entry's effect, and
/// since when it is queued, in that order. A door over many keys holds one for each, and every act
/// at the door reads and writes them all, so they are spelled in the form that costs a read least.
impl super::Spelling for hand::Queued {
    fn put(&self) -> Value {
        let Self {
            task,
            key: Seat { space, role, point },
            made: Bookmark {
                generation,
                revision,
            },
            effect,
            since,
        } = self;
        Value::Array(vec![
            task.put(),
            space.put(),
            role.put(),
            point.put(),
            generation.put(),
            revision.put(),
            effect.put(),
            since.put(),
        ])
    }

    fn get(value: &Value) -> Result<Self, super::Unread> {
        let [
            task,
            space,
            role,
            point,
            generation,
            revision,
            effect,
            since,
        ] = super::items::<8>(value, "Queued")?;
        Ok(Self {
            task: Spelling::get(task)?,
            key: Seat {
                space: Spelling::get(space)?,
                role: Spelling::get(role)?,
                point: Spelling::get(point)?,
            },
            made: Bookmark {
                generation: Spelling::get(generation)?,
                revision: Spelling::get(revision)?,
            },
            effect: Spelling::get(effect)?,
            since: Spelling::get(since)?,
        })
    }
}
fields!(hand::Outstanding {
    id,
    at,
    task,
    key,
    door,
    attempt,
    carries,
    counts_until
});
fields!(hand::Ended {
    id,
    task,
    key,
    door,
    attempt,
    carries,
    ended,
    reply
});
cases!(hand::Carries { Bell, Push });
cases!(hand::Reply {
    Taken,
    Refused,
    Gone
});
fields!(seats::Door {
    registration,
    address,
    carries,
    wait,
    at_once
});
fields!(seats::Card {
    repeat_safe,
    shared_state,
    wait,
    waking
});
cases!(seats::Waking {
    Not,
    WhenAsked,
    OnArrival
});
