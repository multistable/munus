// SPDX-License-Identifier: Apache-2.0
//! The published schemas: each the one its type derives, and each change a reader of it could not
//! read refused by the wire's own rules for its released schemas, which the edge's generator
//! judges a change by.

use std::path::Path;

use serde_json::{Value, json};

use crate::compat;

/// A change made to a schema.
type Change = fn(&mut Value);

/// Returns the schema `docs/a2a/<name>/v1.json` publishes.
fn published(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../docs/a2a");
    let path = path.join(name).join("v1.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Each published schema is the one its type derives, and none names an `$id`.
///
/// Scenario: the four schemas the crate derives, and the four files.
///
/// Expected behavior:
/// - each file is its schema, and holds no `$id`.
#[test]
fn each_published_schema_is_the_one_its_type_derives() {
    for (name, schema) in munus_api_a2a::schemas() {
        assert_eq!(published(name), schema, "{name}");
        assert_eq!(schema.get("$id"), None, "{name}");
    }
}

/// A change to a published schema that a reader of it could not read is refused, and the schema
/// as it is breaks nothing.
///
/// Scenario: each schema against itself; then send's answer without its `wake`, send with a
/// `type` at its root, send without its answer among its `anyOf`, custody's deadline without its
/// format, and provenance no longer requiring its seat.
///
/// Expected behavior:
/// - each schema against itself: no break;
/// - each change: at least one break.
#[test]
fn a_change_a_reader_could_not_read_is_refused() {
    for (name, schema) in munus_api_a2a::schemas() {
        assert_eq!(
            compat::breaks(&schema, &schema),
            Vec::<String>::new(),
            "{name}"
        );
    }
    let breaks_of = |name: &str, change: Change| {
        let released = published(name);
        let mut now = released.clone();
        change(&mut now);
        compat::breaks(&released, &now)
    };
    let changes: [(&str, &str, Change); 5] = [
        ("send", "wake removed", |send| {
            send["$defs"]["SendAnswer"]["properties"]
                .as_object_mut()
                .unwrap()
                .remove("wake");
        }),
        ("send", "a type at its root", |send| {
            send["type"] = json!("object");
        }),
        ("send", "its answer left out", |send| {
            send["anyOf"].as_array_mut().unwrap().pop();
        }),
        ("custody", "the deadline's format", |custody| {
            custody["properties"]["deadline"]
                .as_object_mut()
                .unwrap()
                .remove("format");
        }),
        ("provenance", "the seat not required", |provenance| {
            provenance["required"] = json!([]);
        }),
    ];
    for (name, what, change) in changes {
        assert!(!breaks_of(name, change).is_empty(), "{name}: {what}");
    }
}
