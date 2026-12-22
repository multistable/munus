// SPDX-License-Identifier: Apache-2.0
//! The read of a registration's door: it enters the published shapes as an addition that a client
//! written before it reads, and says §13's fields of a door and what waits behind it.

use munus_wire::{DoorSeen, DoorState, Open, Seen, Thing};
use serde_json::json;

use super::SEEN_VALID;
use crate::compat::breaks;
use crate::derived;
use crate::fixtures::written_back;

/// Returns the doors among the valid lines of what is seen, in their order, or why a line is not
/// read.
fn doors() -> Result<Vec<DoorSeen>, String> {
    let seen: Vec<Seen> = written_back(SEEN_VALID)?;
    let doors = seen.into_iter().filter_map(|seen| {
        let Seen::Door(door) = seen else {
            return None;
        };
        Some(door)
    });
    Ok(doors.collect())
}

/// The read of a registration's door enters the published shapes as no break, and a client of the
/// version before reads it as a thing it does not know.
///
/// Scenario: the schemas of a read and of what is seen, each against itself with the member
/// `door` taken out and its key left out of the catch-all, as a client of the version before it
/// reads them; and the line `{"door":"hold-3"}`, a thing read by this version (§8.4; §13, the read
/// `{door}`).
///
/// Expected behavior:
/// - neither breaks, and the catch-all of the version before admits the key `door`;
/// - this version reads the line as the door of `hold-3`, and writes it back as it came.
#[test]
fn the_read_of_a_door_enters_what_is_read_and_what_is_seen_as_no_break() {
    let without_door = |name: &str, sum: &[&str]| {
        let derived = derived::schema(name).unwrap();
        let mut before = derived.clone();
        let at = sum.iter().fold(&mut before, |value, key| &mut value[*key]);
        let members = at["anyOf"][0]["oneOf"].as_array_mut().unwrap();
        members.retain(|member| member["required"] != json!(["door"]));
        let known = at["anyOf"][1]["propertyNames"]["not"]["enum"]
            .as_array_mut()
            .unwrap();
        known.retain(|key| key != "door");
        let left = at["anyOf"][1]["propertyNames"]["not"]["enum"].clone();
        (breaks(&before, &derived), left)
    };
    let line = r#"{"door":"hold-3"}"#;

    let (read, read_left) = without_door("read", &["$defs", "Thing"]);
    let (seen, seen_left) = without_door("seen", &[]);
    let thing: Thing = serde_json::from_str(line).unwrap();

    assert_eq!((read, seen), (Vec::<String>::new(), Vec::<String>::new()));
    for left in [&read_left, &seen_left] {
        assert!(!left.as_array().unwrap().contains(&json!("door")));
    }
    assert!(matches!(&thing, Thing::Door(id) if id.as_str() == "hold-3"));
    assert_eq!(serde_json::to_string(&thing).unwrap(), line);
}

/// A door seen says §13's four fields, then what waits behind it; where nothing waits and no key
/// waits to be tried again, it leaves out how long and when.
///
/// Scenario: the two valid doors seen: one unreached, its hand of `task-41` at attempt 20
/// outstanding, three tasks behind it, the oldest open an hour, its next attempt due at
/// 1800050400; and one present with no hand and nothing behind it (§8.4, rules 2, 4, 8 and 9;
/// §13, the read `{door}`).
///
/// Expected behavior:
/// - the first is `unreached`, with one hand, `task-41` at attempt 20, a wait of 30, no push, 3
///   waiting, the oldest 3600 seconds, attempt 20 and its next at 1800050400;
/// - the second is `present`, with no hand, nothing waiting, attempt 0, and neither an oldest nor
///   a next.
#[test]
fn a_door_seen_says_its_four_fields_then_what_waits_behind_it() {
    let doors = doors().unwrap();
    let [unreached, present] = doors.as_slice() else {
        panic!("two doors are seen: {doors:?}");
    };
    let hands: Vec<(&str, u64)> = (unreached.outstanding.iter())
        .map(|(task, attempt)| (task.as_str(), attempt.get()))
        .collect();
    let behind = |door: &DoorSeen| {
        (
            door.waiting.get(),
            door.oldest.as_ref().map(munus_wire::Natural::get),
            door.attempt.get(),
            door.next.as_ref().map(munus_wire::Natural::get),
        )
    };

    assert_eq!(unreached.state, Open::Known(DoorState::Unreached));
    assert_eq!(hands, [("task-41", 20)]);
    assert_eq!((unreached.wait.get(), unreached.push), (30, false));
    assert_eq!(behind(unreached), (3, Some(3600), 20, Some(1_800_050_400)));
    assert_eq!(present.state, Open::Known(DoorState::Present));
    assert_eq!(present.outstanding, []);
    assert_eq!(behind(present), (0, None, 0, None));
}
