// SPDX-License-Identifier: Apache-2.0
//! The published schemas: each the one its type derives, and each change a reader of it could not
//! read refused by the wire's own rules for its released schemas, which the edge's generator
//! judges a change by.

use std::path::Path;

use serde_json::{Value, json};

use crate::compat;

/// A change made to a schema.
type Change = fn(&mut Value);

/// Returns the schema published at `file` under `docs/a2a/`.
fn published(file: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../docs/a2a");
    serde_json::from_str(&std::fs::read_to_string(path.join(file)).unwrap()).unwrap()
}

/// Each published schema is the one its type derives, names no `$id`, and names none of the
/// types it is derived from, so that renaming one breaks no reader.
///
/// Scenario: the five schemas the crate derives, and the five files.
///
/// Expected behavior:
/// - each file is its schema, with no `$id`;
/// - no schema holds the name of a type of the edge's.
#[test]
fn each_published_schema_is_the_one_its_type_derives() {
    let types = [
        "Custody",
        "SendAsks",
        "SendAnswer",
        "Decided",
        "Provenance",
        "Capabilities",
    ];
    for (file, schema) in munus_api_a2a::schemas() {
        assert_eq!(published(file), schema, "{file}");
        assert_eq!(schema.get("$id"), None, "{file}");
        let text = schema.to_string();
        assert!(
            types.iter().all(|name| !text.contains(name)),
            "{file}: {text}"
        );
    }
}

/// A change to a published schema that a reader of it could not read is refused, and the schema
/// as it is breaks nothing.
///
/// Scenario: each schema against itself; then send's answer without its `wake`, its decision no
/// longer required, send's request with its deadline a number, custody's deadline without its
/// format, and provenance no longer requiring its seat.
///
/// Expected behavior:
/// - each schema against itself: no break;
/// - each change: at least one break.
#[test]
fn a_change_a_reader_could_not_read_is_refused() {
    for (file, schema) in munus_api_a2a::schemas() {
        assert_eq!(
            compat::breaks(&schema, &schema),
            Vec::<String>::new(),
            "{file}"
        );
    }
    let breaks_of = |file: &str, change: Change| {
        let released = published(file);
        let mut now = released.clone();
        change(&mut now);
        compat::breaks(&released, &now)
    };
    let changes: [(&str, &str, Change); 5] = [
        ("send/v1.answer.json", "wake removed", |answer| {
            answer["properties"].as_object_mut().unwrap().remove("wake");
        }),
        (
            "send/v1.answer.json",
            "the decision not required",
            |answer| {
                answer["$defs"]["decision"]["required"] = json!([]);
            },
        ),
        ("send/v1.request.json", "the deadline a number", |request| {
            request["properties"]["deadline"]["type"] = json!("number");
        }),
        ("custody/v1.json", "the deadline's format", |custody| {
            custody["properties"]["deadline"]
                .as_object_mut()
                .unwrap()
                .remove("format");
        }),
        (
            "provenance/v1.json",
            "the seat not required",
            |provenance| {
                provenance["required"] = json!([]);
            },
        ),
    ];
    for (file, what, change) in changes {
        assert!(!breaks_of(file, change).is_empty(), "{file}: {what}");
    }
}
