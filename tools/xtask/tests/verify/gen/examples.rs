// SPDX-License-Identifier: Apache-2.0
//! The examples on the pages of munus's A2A extensions, `docs/a2a/<name>/v1.md`: each value under
//! an extension's address, and each card's capabilities params, held to the schema the generator
//! publishes beside its page, so that a public example is true by test.

use std::error::Error;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The base of every extension's address.
const BASE: &str = "https://w3id.org/munus/a2a/";

/// The folder of the pages.
fn pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/a2a")
}

/// Returns each JSON example of the page `text`, a block fenced as `json`.
fn blocks(text: &str) -> Result<Vec<Value>, serde_json::Error> {
    (text.split("```json\n").skip(1))
        .map(|rest| serde_json::from_str(rest.split("```").next().unwrap_or_default()))
        .collect()
}

/// Puts in `found` each address of ours in `value`, at any depth, with its value: each key of a
/// `metadata`, and a declaration's `uri` with its `params`.
fn ours(value: &Value, found: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::Object(metadata)) = object.get("metadata") {
                let keys = metadata.iter().filter(|(key, _)| key.starts_with(BASE));
                found.extend(keys.map(|(key, told)| (key.clone(), told.clone())));
            }
            if let (Some(Value::String(uri)), Some(params)) =
                (object.get("uri"), object.get("params"))
            {
                found.push((uri.clone(), params.clone()));
            }
            object.values().for_each(|inner| ours(inner, found));
        }
        Value::Array(items) => items.iter().for_each(|item| ours(item, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns the name of the extension `address` names, where it is one of ours, version 1.
fn named(address: &str) -> Option<&str> {
    address.strip_prefix(BASE)?.strip_suffix("/v1")
}

/// Returns each wrong of `value` against `name`'s published schema.
fn wrongs(name: &str, value: &Value) -> Result<Vec<String>, Box<dyn Error>> {
    let schema = std::fs::read_to_string(pages().join(name).join("v1.json"))?;
    let validator = jsonschema::validator_for(&serde_json::from_str(&schema)?)?;
    Ok(validator
        .iter_errors(value)
        .map(|e| e.to_string())
        .collect())
}

/// Each page's examples hold a value of its own extension, every value of every example names a
/// page, and each holds to that page's schema; a value made wrong does not.
///
/// Scenario: the four pages under `docs/a2a/`, their examples read out of them; then custody's
/// first value with its position a number.
///
/// Expected behavior:
/// - each page has an example under its own address;
/// - each address in an example names a page of ours, and its value has no wrong;
/// - the value made wrong has one.
#[test]
fn each_example_on_an_extension_s_page_holds_to_its_schema() -> Result<(), Box<dyn Error>> {
    let names = ["custody", "send", "provenance", "capabilities"];
    let mut custody = None;
    for name in names {
        let page = std::fs::read_to_string(pages().join(name).join("v1.md"))?;
        let mut found = Vec::new();
        for block in blocks(&page)? {
            ours(&block, &mut found);
        }
        assert!(
            found.iter().any(|(key, _)| named(key) == Some(name)),
            "{name} has no example"
        );
        for (key, value) in found {
            let of = named(&key).filter(|of| names.contains(of));
            let of = of.unwrap_or_else(|| panic!("{key}, on {name}'s page, names no page"));
            assert_eq!(wrongs(of, &value)?, Vec::<String>::new(), "{key}: {value}");
            if of == "custody" {
                custody.get_or_insert(value);
            }
        }
    }
    let mut wrong = custody.ok_or("custody has no example")?;
    wrong["position"] = Value::from(3);
    assert_ne!(wrongs("custody", &wrong)?, Vec::<String>::new());
    Ok(())
}
