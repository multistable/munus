// SPDX-License-Identifier: Apache-2.0
//! The names an output holds: every one a schema of the tree gives a text answers, every place of
//! every output has a text, and each place's pointer names it in every leaf it lists.

use serde_json::{Map, Value};
use wire::{Code, OutputPlace, Reason};

use super::{Walk, answered, entry_in, named, walk};

/// A name a schema holds, as this test finds it.
#[derive(Clone, Debug)]
struct Found {
    /// The name.
    name: String,
    /// Whether the schema gives it a text there.
    text: bool,
    /// Whether the shape it stands in always holds, or only under a condition.
    holds: Holds,
    /// Whether it is a key of an object there, or a member of a closed list.
    key: bool,
    /// Its pointer into the schema.
    at: String,
}

/// Whether a shape always holds, or only under a condition: under `then` or `else`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    /// It holds always.
    Always,
    /// It holds only under a condition.
    Conditionally,
}

/// Returns every name of the registry's own lists: each reason's, then each code's.
fn registry() -> (Vec<&'static str>, Vec<&'static str>) {
    let reasons = Reason::ALL.iter().map(|reason| reason.name()).collect();
    let codes = Code::ALL.iter().map(|code| code.name()).collect();
    (reasons, codes)
}

/// Returns whether a closed list of `members` is one of the registry's own: every reason, or
/// every code, in any order.
fn the_registry_s(members: &[&str]) -> bool {
    let (reasons, codes) = registry();
    let every = |names: &[&str]| {
        names.len() == members.len() && names.iter().all(|name| members.contains(name))
    };
    every(&reasons) || every(&codes)
}

/// Returns the names that `schema` holds, walked here on its own: each object's keys and each
/// member of a closed list, an `enum`'s or a choice of constants', but the registry's own lists,
/// with whether each has a text there: its own description or, for a key whose value is a `$ref`
/// alone, its target's. It walks `then` and `else` too, marking what it finds there, and never
/// `if`, `not` or `propertyNames`, which hold a condition's values and no place.
fn described(schema: &Map<String, Value>) -> Vec<Found> {
    let mut found = Vec::new();
    let root = Value::Object(schema.clone());
    gather(schema, &root, "", Holds::Always, &mut found);
    found
}

/// Returns each member of the closed lists the schema `map`, at `at`, holds, an `enum`'s or a
/// choice of constants', but the registry's own lists: with whether it has a text, and its pointer.
fn listed(map: &Map<String, Value>, at: &str) -> Vec<(String, bool, String)> {
    let mut listed = Vec::new();
    if let Some(Value::Array(members)) = map.get("enum") {
        let members: Vec<&str> = members.iter().filter_map(Value::as_str).collect();
        if !the_registry_s(&members) {
            for (index, member) in members.iter().enumerate() {
                listed.push(((*member).to_owned(), false, format!("{at}/enum/{index}")));
            }
        }
    }
    for choice in ["oneOf", "anyOf"] {
        let Some(Value::Array(items)) = map.get(choice) else {
            continue;
        };
        let constants: Vec<(usize, &str, bool)> = (items.iter().enumerate())
            .filter_map(|(index, item)| {
                let member = item.get("const")?.as_str()?;
                Some((index, member, item.get("description").is_some()))
            })
            .collect();
        let members: Vec<&str> = constants.iter().map(|(_, member, _)| *member).collect();
        if !the_registry_s(&members) {
            for (index, member, text) in constants {
                listed.push((member.to_owned(), text, format!("{at}/{choice}/{index}")));
            }
        }
    }
    listed
}

/// Adds to `found` each name under `node` of the schema `root`, at the pointer `at`, a shape that
/// `holds` as given.
fn gather(root: &Map<String, Value>, node: &Value, at: &str, holds: Holds, found: &mut Vec<Found>) {
    let mut push = |name: &str, text: bool, key: bool, at: String| {
        let name = name.to_owned();
        found.push(Found {
            name,
            text,
            holds,
            key,
            at,
        });
    };
    match node {
        Value::Object(map) => {
            for (member, text, at) in listed(map, at) {
                push(&member, text, false, at);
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
                    push(key, text, true, format!("{at}/properties/{}", escaped(key)));
                }
            }
            for (keyword, value) in map {
                let values = ["if", "not", "propertyNames", "enum", "const", "examples"];
                if values.contains(&keyword.as_str()) || keyword == "default" {
                    continue;
                }
                let holds = if keyword == "then" || keyword == "else" {
                    Holds::Conditionally
                } else {
                    holds
                };
                let at = format!("{at}/{}", escaped(keyword));
                if keyword == "properties" || keyword == "$defs" {
                    for (name, child) in value.as_object().into_iter().flatten() {
                        gather(
                            root,
                            child,
                            &format!("{at}/{}", escaped(name)),
                            holds,
                            found,
                        );
                    }
                } else {
                    gather(root, value, &at, holds, found);
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                gather(root, item, &format!("{at}/{index}"), holds, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Each schema of the program's tree, with the path of the leaf whose result it is, or none for
/// the output's schema.
type Schemas = Vec<(Option<String>, Map<String, Value>)>;

/// Returns `key` as a part of a JSON Pointer, as RFC 6901 writes it.
fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Returns the program's tree and every schema of it: the output's, then each leaf's result, with
/// the leaf's path.
fn schemas() -> (crate::Tree, Schemas) {
    let tree = crate::tree().unwrap();
    let output: Value = serde_json::from_str(wire::OUTPUT_SCHEMA).unwrap();
    let mut schemas = vec![(None, output.as_object().unwrap().clone())];
    schemas.extend((tree.commands().iter()).map(|command| {
        let leaf = command.leaf();
        (
            Some(leaf.path.as_str().to_owned()),
            leaf.result.clone().unwrap(),
        )
    }));
    (tree, schemas)
}

/// Returns each key a reason's details or its `also` carry.
fn detail_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for reason in Reason::ALL {
        let entry = wire::ReasonEntry::from(*reason);
        keys.extend(
            (entry.details().iter().chain(entry.also())).map(|(key, _)| key.as_str().to_owned()),
        );
    }
    keys
}

/// Every name that a schema of the program's tree gives a text, as a key or as a member, but in the
/// registry's own lists, answers `describe output <name>` as itself; and so does every name that
/// a shape holding only under a condition gives a text, unless it is a key of a reason's details.
///
/// Scenario: the program's tree; the names its schemas hold, walked by this test's own recursion
/// over the output's schema and each leaf's result, `then` and `else` included; each key that a
/// reason's details or its `also` carry; and `describe output` asked for each.
///
/// Expected behavior:
/// - each name with a text at a place that holds always is among the walk's names, and its entry
///   names it with at least one place, as does each key of a reason's details;
/// - each name with a text under `then` or `else` is among the walk's names or is a key of a
///   reason's details, so that no condition holds a name the walk never meets.
#[test]
fn every_name_a_schema_of_the_tree_gives_a_text_answers_as_itself() {
    let (tree, schemas) = schemas();
    let found: Vec<Found> = (schemas.iter())
        .flat_map(|(_, schema)| described(schema))
        .collect();
    let details = detail_keys();
    let mut expected: Vec<String> = (found.iter())
        .filter(|one| one.text && one.holds == Holds::Always)
        .map(|one| one.name.clone())
        .collect();
    expected.extend(details.iter().cloned());
    let conditional: Vec<&Found> = (found.iter())
        .filter(|one| one.text && one.holds == Holds::Conditionally)
        .collect();
    let met = walk(&tree).unwrap();
    let names = named(met.clone());

    for name in &expected {
        assert!(
            names.contains(name),
            "`{name}` is not among the walk's names"
        );
        let (entry, _) = entry_in(&met, name).unwrap().unwrap();
        assert_eq!(entry.name(), name);
        assert!(!entry.places().is_empty(), "`{name}`");
    }
    for one in conditional {
        assert!(
            names.contains(&one.name) || details.contains(&one.name),
            "`{}`, which a condition holds, is not among the walk's names",
            one.name
        );
    }
}

/// A name that is a reason's or a code's and also stands at an output's own place is answered
/// there, and a name the registry's lists alone hold is not an output's.
///
/// Scenario: the program's tree; the names its schemas hold outside the registry's own lists and
/// outside a shape that holds only under a condition that are a reason's or a code's, found by
/// this test's own recursion, with whether a place gives each a text; and `describe output` asked
/// for each, and for `unknown_name`, which only the list of reasons holds.
///
/// Expected behavior:
/// - those names are, in order, `burst`, `closed`, `gated`, `hops`, `rate`, `refused`, `share`,
///   `taken` and `unsure`;
/// - each has a text at every place it stands, and each is answered;
/// - each of its places, by its pointer and its leaf, or the output's schema, is among its
///   entry's places, so that no place of a name is lost while another answers it;
/// - `unknown_name` is not answered.
#[test]
fn a_reason_s_or_a_code_s_name_that_an_output_holds_is_answered_where_it_stands() {
    let (tree, schemas) = schemas();
    let (reasons, codes) = registry();
    let found: Vec<(Option<String>, Found)> = (schemas.iter())
        .flat_map(|(leaf, schema)| described(schema).into_iter().map(|one| (leaf.clone(), one)))
        .filter(|(_, one)| one.holds == Holds::Always)
        .filter(|(_, one)| {
            reasons.contains(&one.name.as_str()) || codes.contains(&one.name.as_str())
        })
        .collect();
    let mut both: Vec<&str> = found.iter().map(|(_, one)| one.name.as_str()).collect();
    both.sort_unstable();
    both.dedup();
    let told = |name: &str| (found.iter()).any(|(_, one)| one.name == name && one.text);
    let met = walk(&tree).unwrap();

    let expected = [
        "burst", "closed", "gated", "hops", "rate", "refused", "share", "taken", "unsure",
    ];
    assert_eq!(both, expected);
    let untold: Vec<&str> = expected.into_iter().filter(|name| !told(name)).collect();
    assert_eq!(untold, Vec::<&str>::new());
    for name in expected {
        assert!(entry_in(&met, name).unwrap().is_some(), "`{name}`");
    }
    for (leaf, one) in &found {
        let (entry, _) = entry_in(&met, &one.name).unwrap().unwrap();
        let held = entry.places().iter().any(|place| {
            let (placed, key) = match place {
                OutputPlace::Key(placed) => (placed, true),
                OutputPlace::Member(placed) => (placed, false),
                OutputPlace::Unknown(..) | _ => return false,
            };
            let leaves: Vec<&str> = placed.leaves().iter().map(wire::Path::as_str).collect();
            key == one.key
                && placed.pointer().map(wire::Text::as_str) == Some(one.at.as_str())
                && leaf
                    .as_deref()
                    .map_or(leaves.is_empty(), |leaf| leaves.contains(&leaf))
        });
        let leaf = leaf.as_deref().unwrap_or("the output's schema");
        assert!(
            held,
            "`{}` at `{}` in {leaf} is not among its places",
            one.name, one.at
        );
    }
    assert!(entry_in(&met, "unknown_name").unwrap().is_none());
}

/// Every place an output holds has a text, so that each name answers with what it means wherever
/// it stands: in the wire's own shapes, in each leaf's result, and in the registry's details.
///
/// Scenario: each schema the wire publishes, from the output's to the retry's, and each leaf's
/// result; each key of an object and each member of a closed list in them, but in the registry's
/// own lists and in a shape that holds only under a condition, which restates its places, walked
/// by this test's own recursion; and each key a reason's details or its `also` carry.
///
/// Expected behavior:
/// - each has a text: its own, or, for a key whose value is a `$ref` alone, its target's; the
///   failure names each place that has none, by its schema or leaf and its pointer.
#[test]
fn every_place_of_every_output_has_a_text() {
    let (_, results) = schemas();
    let published = [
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

    for schema in published {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let title = schema["title"].as_str().unwrap_or("a schema").to_owned();
        untold.extend(untold_in(&title, schema.as_object().unwrap()));
    }
    for (leaf, result) in results.iter().skip(1) {
        untold.extend(untold_in(leaf.as_deref().unwrap_or_default(), result));
    }
    for reason in Reason::ALL {
        let entry = wire::ReasonEntry::from(*reason);
        for (key, meaning) in entry.details().iter().chain(entry.also()) {
            if meaning.as_str().trim().is_empty() {
                untold.push(format!("`{}`: `{}`", reason.name(), key.as_str()));
            }
        }
    }

    assert_eq!(untold, Vec::<String>::new());
}

/// Returns each place of `schema`, named `title`, that always holds and has no text, by its name
/// and its pointer.
fn untold_in(title: &str, schema: &Map<String, Value>) -> Vec<String> {
    (described(schema).into_iter())
        .filter(|one| !one.text && one.holds == Holds::Always)
        .map(|one| format!("{title}: `{}` at `{}`", one.name, one.at))
        .collect()
}

/// A place that the walk meets with no text is a fault of the program, never a name left
/// unanswered.
///
/// Scenario: a result that holds the key `kept` with no text, walked as a leaf's.
///
/// Expected behavior:
/// - its places, as they are answered, are the wire's refusal of an empty text.
#[test]
fn a_place_with_no_text_is_the_program_s_fault() {
    let result = serde_json::json!({
        "type": "object",
        "properties": { "kept": { "type": "string" } }
    });
    let result = result.as_object().unwrap();
    let mut met = Vec::new();

    Walk::new(result, None).map(result, "", None, &mut met);

    let told = answered(met);
    assert!(
        matches!(told, Err(crate::Error::Wire(wire::Error::EmptyText))),
        "{told:?}"
    );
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
        Value::Object(command.leaf().result.clone().unwrap())
    };

    let met = walk(&tree).unwrap();
    for name in named(met.clone()) {
        let (entry, _) = entry_in(&met, &name).unwrap().unwrap();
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
