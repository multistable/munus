// SPDX-License-Identifier: Apache-2.0
//! Who can clear a refusal, as the client gives it from the problem the server answered: the
//! member its line carries, a later one as its text, and where it carries none or what is no
//! member's name, a known reason's own; each read from the wire's examples of a problem, which
//! every client reads.

use munus_client::Class;
use serde_json::Value;
use wire::{Name, Open, Reason};

use crate::given::{once, read, space};
use crate::scripted::{Scripted, Step};

/// The wire's valid problems, one to a line.
const VALID: &str = include_str!("../../../../wire/fixtures/problem/valid.ndjson");

/// The wire's problems as a later version writes them, each with the line this version writes back.
const NEWER: &str = include_str!("../../../../wire/fixtures/problem/newer.json");

/// Returns each problem of the wire's examples, the valid ones and the newer ones, as written.
fn problems() -> Vec<String> {
    let newer: Vec<Value> = serde_json::from_str(NEWER).unwrap_or_default();
    let newer = (newer.iter())
        .filter_map(|case| case.get("example").and_then(Value::as_str))
        .map(str::to_owned);
    VALID.lines().map(str::to_owned).chain(newer).collect()
}

/// Returns who can clear the refusal `line` writes, by the one rule every reader keeps: the member
/// it carries as a member's name, a later one as its text; where it carries none, or anything else
/// as `answers`, its reason's own if this version knows the reason, else none.
fn member(line: &Value) -> Option<String> {
    let carried = line.get("answers").and_then(Value::as_str);
    if let Some(carried) = carried.filter(|carried| Name::new(carried).is_ok()) {
        return Some(carried.to_owned());
    }
    let reason = line.get("reason").and_then(Value::as_str)?;
    (Reason::ALL.iter())
        .find(|known| known.name() == reason)
        .map(|known| known.answers().name().to_owned())
}

/// Returns who can clear the refusal of a read that a server answered with `line`, as the
/// client's failure gives it, and whether that failure was a refusal at all.
fn answered(line: &Value) -> (bool, Option<String>) {
    let status = line.get("status").and_then(Value::as_u64).unwrap_or(409);
    let status = u16::try_from(status).unwrap_or(409);
    let server = Scripted::start(vec![Step::Answer(status, line.to_string())]);
    let Err(failure) = once(server.address()).read(&space(), &read()) else {
        return (false, None);
    };
    let member = failure.answers().map(|member| match member {
        Open::Known(known) => known.name().to_owned(),
        Open::Unknown(text) => text.as_str().to_owned(),
    });
    (matches!(failure.class(), Class::Refused(_)), member)
}

/// Each problem of the wire's examples is a refusal that gives who can clear it, as every reader
/// does.
///
/// Scenario: a scripted server that answers a read with each problem of the wire's examples at
/// its status, the valid ones and those a later version writes: among them `pair` carrying
/// `owner`, `pair` carrying a member this version does not know, `pair` carrying an object and
/// `Owner`, neither a member's name, and a reason it does not know carrying none; the client
/// makes the read once.
///
/// Expected behavior:
/// - each read fails as a refusal, never as another class for its member;
/// - its member is the one the line carries, a later one as its text; `pair`'s own, `caller`,
///   for the object and `Owner`; none for the unknown reason that carries none.
#[test]
fn each_problem_of_the_wire_s_examples_gives_the_member_its_line_carries() {
    let problems = problems();
    assert_eq!(problems.len(), 12);
    let mut members = Vec::new();
    for line in &problems {
        let line: Value = serde_json::from_str(line).unwrap();
        let (refused, member) = answered(&line);
        assert!(refused, "{line}");
        assert_eq!(member, self::member(&line), "{line}");
        members.push(member);
    }
    assert!(members.contains(&Some("owner".to_owned())));
    assert!(members.contains(&Some("a_later_member".to_owned())));
    assert!(members.contains(&None));
}

/// A known reason whose problem carries no member gives its own, as an older server writes it.
///
/// Scenario: the wire's problem of `pair`, its member taken away, and that problem made one of
/// `internal_error`, which the operator clears, at 500; a scripted server answers a read with each.
///
/// Expected behavior:
/// - each is a refusal that gives its reason's member: `caller`, then `operator`.
#[test]
fn a_known_reason_whose_problem_carries_no_member_gives_its_own() {
    let mut pair: Value = serde_json::from_str(VALID.lines().next().unwrap()).unwrap();
    pair.as_object_mut().unwrap().remove("answers");
    let mut fault = pair.clone();
    fault["type"] = Value::from("https://w3id.org/munus/reasons/internal_error");
    fault["reason"] = Value::from("internal_error");
    fault["code"] = Value::from("generic");
    fault["status"] = Value::from(500);

    assert_eq!(answered(&pair), (true, Some("caller".to_owned())));
    assert_eq!(answered(&fault), (true, Some("operator".to_owned())));
}
