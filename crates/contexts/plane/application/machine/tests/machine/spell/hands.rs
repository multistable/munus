// SPDX-License-Identifier: Apache-2.0
//! A door's hands, what the plane keeps of a door between its calls (§8.4), read back whole with
//! its queue, each key of which is spelled as a list; and the hands of spelling 2, kept before a
//! door kept a queue, read with none.

use kernel::shape::hand::{Carries, Hands, Outstanding, Queued};
use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Time};
use kernel::shape::seats::Door;
use munus_machine::spell::door::{self, Row};
use serde_json::Value;

use super::values::{id, seat};

/// A door of one hand at once, with its hand outstanding to `t1` and two keys queued behind it.
fn busy() -> Hands {
    let queued = |task: &str, point: &str, revision: u64| Queued {
        task: id(task),
        key: seat("agent", point),
        made: Bookmark {
            generation: Generation(1),
            revision: Revision(revision),
        },
        effect: 0,
        since: Time(3),
    };
    Hands {
        outstanding: vec![Outstanding {
            id: id("hand-1"),
            at: Bookmark {
                generation: Generation(1),
                revision: Revision(9),
            },
            task: id("t1"),
            key: seat("agent", "run/k1"),
            door: Door {
                registration: id("h2"),
                address: Name("run".to_owned()),
                carries: Carries::Bell,
                wait: Time(30),
                at_once: 1,
            },
            attempt: 1,
            carries: Carries::Bell,
            counts_until: Time(33),
        }],
        unreached: false,
        changes: 0,
        queue: vec![queued("t2", "run/k2", 7), queued("t3", "run/k3", 8)],
    }
}

/// A door's hands read back whole from the row this build writes of them, its queue among them,
/// each key queued spelled as a list of its fields in the order the kernel declares them.
///
/// Scenario: the hands of a door of one hand at once, its hand outstanding to `t1` at
/// `agent/run/k1`, and `t2` at `agent/run/k2` and `t3` at `agent/run/k3` queued behind it (§8.4,
/// rules 2 and 4); written as the row of its registration, then read back.
///
/// Expected behavior:
/// - the row reads back as the same hands, of the same registration;
/// - its queue is written as two lists, each of task, space, role, point, generation, revision,
///   effect and since.
#[test]
fn a_door_s_hands_read_back_whole_with_its_queue() {
    let row = door::hands(&id("h2"), &busy());
    let read = door::read_row(&row.written);
    let written: Value = serde_json::from_slice(&row.written).unwrap_or_default();

    assert_eq!(read, Ok(Row::Hands(id("h2"), busy())));
    assert_eq!(
        written["hands"][1]["queue"].to_string(),
        r#"[["t2","work","agent","run/k2",1,7,0,3],["t3","work","agent","run/k3",1,8,0,3]]"#
    );
}

/// A door's hands of spelling 2, which held no queue, read under this build with an empty one.
///
/// Scenario: the row of the hands above as spelling 2 wrote it: of the number 2, with no `queue`
/// among its fields.
///
/// Expected behavior:
/// - the row reads back as the same hands with no key queued.
#[test]
fn a_door_s_hands_of_spelling_two_read_with_an_empty_queue() {
    let row = door::hands(&id("h2"), &busy());
    let mut then: Value = serde_json::from_slice(&row.written).unwrap_or_default();
    then["spelling"] = Value::from(2);
    if let Some(hands) = then["hands"][1].as_object_mut() {
        hands.remove("queue");
    }
    let read = door::read_row(then.to_string().as_bytes());

    assert_eq!(
        read,
        Ok(Row::Hands(
            id("h2"),
            Hands {
                queue: Vec::new(),
                ..busy()
            }
        ))
    );
}
