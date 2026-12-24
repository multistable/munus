// SPDX-License-Identifier: Apache-2.0
//! The names an output holds: every one a schema of the tree gives a text answers, every place of
//! the wire's own shapes has a text, and each place's pointer names it in every leaf it lists.

use serde_json::{Map, Value};
use wire::{Code, OutputPlace, Reason};

use super::{entry, names};

/// Returns the names that `schema` gives a text, as a key or as a member, walked here on its own:
/// each object's keys and each constant, with its own description or, for a key whose value is a
/// `$ref` alone, its target's; never under a keyword that restates a condition.
fn described(schema: &Map<String, Value>) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    gather(schema, &Value::Object(schema.clone()), &mut found);
    found
}

/// Adds to `found` each name under `node` of the schema `root`, with whether it has a text.
fn gather(root: &Map<String, Value>, node: &Value, found: &mut Vec<(String, bool)>) {
    match node {
        Value::Object(map) => {
            if let Some(Value::String(member)) = map.get("const") {
                found.push((member.clone(), map.contains_key("description")));
            }
            if let Some(Value::Array(members)) = map.get("enum") {
                for member in members.iter().filter_map(Value::as_str) {
                    found.push((member.to_owned(), false));
                }
            }
            if let Some(Value::Object(properties)) = map.get("properties") {
                for (key, value) in properties {
                    let target = (value.get("$ref").and_then(Value::as_str))
                        .filter(|_| value.as_object().is_some_and(|value| value.len() == 1))
                        .and_then(|reference| {
                            Value::Object(root.clone())
                                .pointer(reference.trim_start_matches('#'))
                                .cloned()
                        });
                    let text = value.get("description").is_some()
                        || target.is_some_and(|target| target.get("description").is_some());
                    found.push((key.clone(), text));
                }
            }
            for (keyword, value) in map {
                let restated = ["if", "then", "else", "not", "propertyNames"];
                let values = ["enum", "const", "examples", "default", "required"];
                if restated.contains(&keyword.as_str()) || values.contains(&keyword.as_str()) {
                    continue;
                }
                if keyword == "properties" || keyword == "$defs" {
                    for child in value.as_object().into_iter().flat_map(Map::values) {
                        gather(root, child, found);
                    }
                } else {
                    gather(root, value, found);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                gather(root, item, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns whether `name` is a reason's or a code's.
fn registered(name: &str) -> bool {
    Reason::ALL.iter().any(|reason| reason.name() == name)
        || Code::ALL.iter().any(|code| code.name() == name)
}

/// Every name that a schema of the program's tree gives a text, as a key or as a member, but a
/// reason's or a code's, answers `describe output <name>` as itself.
///
/// Scenario: the program's tree; the names its schemas give a text, walked by this test's own
/// recursion over the output's schema and each leaf's result, with each reason's details and the
/// keys it also carries; and `describe output` asked for each.
///
/// Expected behavior:
/// - each is among the walk's names, and its entry names it, with at least one place;
/// - no reason's or code's name is among the walk's names.
#[test]
fn every_name_a_schema_of_the_tree_gives_a_text_answers_as_itself() {
    let tree = crate::tree().unwrap();
    let output: Value = serde_json::from_str(wire::OUTPUT_SCHEMA).unwrap();
    let mut schemas = vec![output.as_object().unwrap().clone()];
    schemas.extend(
        tree.commands()
            .iter()
            .map(|command| command.leaf().result.clone()),
    );
    let mut expected: Vec<String> = (schemas.iter())
        .flat_map(described)
        .filter(|(name, text)| *text && !registered(name))
        .map(|(name, _)| name)
        .collect();
    for reason in Reason::ALL {
        let entry = wire::ReasonEntry::from(*reason);
        let keys = entry.details().iter().chain(entry.also());
        expected.extend(
            keys.map(|(key, _)| key.as_str().to_owned())
                .filter(|key| !registered(key)),
        );
    }
    let names = names(&tree).unwrap();

    for name in &expected {
        assert!(
            names.contains(name),
            "`{name}` is not among the walk's names"
        );
        let (entry, _) = entry(&tree, name).unwrap().unwrap();
        assert_eq!(entry.name(), name);
        assert!(!entry.places().is_empty(), "`{name}`");
    }
    assert!(names.iter().all(|name| !registered(name)));
}

/// Every place in the wire's own shapes has a text, so that each name they hold answers with what
/// it means wherever a leaf returns one of them. A leaf's own inline result is not one of them:
/// its places are held to a text by the change that writes those texts.
///
/// Scenario: each schema the wire publishes, from the output's to the retry's; and each key of an
/// object and each member of a closed list in them, but a reason's or a code's, walked by this
/// test's own recursion.
///
/// Expected behavior:
/// - each has a text: its own, or, for a key whose value is a `$ref` alone, its target's.
#[test]
fn every_place_of_the_wire_s_own_shapes_has_a_text() {
    let schemas = [
        wire::OUTPUT_SCHEMA,
        wire::DESCRIPTION_SCHEMA,
        wire::ACT_SCHEMA,
        wire::ENTRY_SCHEMA,
        wire::RECEIPT_SCHEMA,
        wire::FIELD_SCHEMA,
        wire::PROBLEM_SCHEMA,
        wire::SIGNAL_SCHEMA,
        wire::SIGNALLED_SCHEMA,
        wire::READ_SCHEMA,
        wire::SEEN_SCHEMA,
        wire::WAITED_SCHEMA,
        wire::ADVANCE_SCHEMA,
        wire::ADVANCED_SCHEMA,
        wire::BELL_SCHEMA,
        wire::RUNG_SCHEMA,
        wire::HEALTH_SCHEMA,
        wire::CALL_SCHEMA,
        wire::CALLED_SCHEMA,
        wire::RETRY_SCHEMA,
    ];
    let mut untold = Vec::new();

    for schema in schemas {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let title = schema["title"].as_str().unwrap_or("a schema").to_owned();
        for (name, text) in described(schema.as_object().unwrap()) {
            if !text && !registered(&name) {
                untold.push(format!("{title}: `{name}`"));
            }
        }
    }

    assert_eq!(untold, Vec::<String>::new());
}

/// Each place's pointer names the place in every leaf it lists, or in the output's schema where it
/// lists none: a key of that name, or a member of that name.
///
/// Scenario: the program's tree; and each place of each name the walk answers, but a reason's key.
///
/// Expected behavior:
/// - the pointer resolves, in each leaf's result or in the output's schema;
/// - for a key, it ends in `/properties/<name>`, the pointer escaped as RFC 6901 writes it;
/// - for a member, the value it names is the member, or a constant that is.
#[test]
fn each_place_s_pointer_names_it_in_every_leaf_it_lists() {
    let tree = crate::tree().unwrap();
    let output: Value = serde_json::from_str(wire::OUTPUT_SCHEMA).unwrap();
    let result = |path: &str| {
        let command = tree.command(path).unwrap();
        Value::Object(command.leaf().result.clone())
    };

    for name in names(&tree).unwrap() {
        let (entry, _) = entry(&tree, &name).unwrap().unwrap();
        for place in entry.places() {
            let (placed, key) = match place {
                OutputPlace::Key(placed) => (placed, true),
                OutputPlace::Member(placed) => (placed, false),
                OutputPlace::Unknown(..) | _ => {
                    panic!("`{name}` stands at a place this version does not know")
                }
            };
            let Some(at) = placed.pointer() else {
                assert!(
                    placed.reason().is_some(),
                    "`{name}` has neither a pointer nor a reason"
                );
                continue;
            };
            let schemas: Vec<Value> = if placed.leaves().is_empty() {
                vec![output.clone()]
            } else {
                placed
                    .leaves()
                    .iter()
                    .map(|leaf| result(leaf.as_str()))
                    .collect()
            };
            for schema in schemas {
                let found = schema.pointer(at.as_str());
                assert!(found.is_some(), "`{name}` at `{at}` names nothing");
                if key {
                    let escaped = name.replace('~', "~0").replace('/', "~1");
                    assert!(
                        at.as_str().ends_with(&format!("/properties/{escaped}")),
                        "`{name}` at `{at}`"
                    );
                } else {
                    let found = found.unwrap();
                    let member = found
                        .as_str()
                        .or_else(|| found.get("const").and_then(Value::as_str));
                    assert_eq!(member, Some(name.as_str()), "`{name}` at `{at}`");
                }
            }
        }
    }
}
