// SPDX-License-Identifier: Apache-2.0
//! The examples on the pages of munus's A2A extensions, `docs/a2a/<name>/v1.md`: each value under
//! an extension's address, and the params of each declaration on a card, held to the schema the generator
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

/// Puts in `found` each address of ours in `value`, at any depth, with its value and whether it
/// sits in a `request` (a `metadata` beside a `message`), an `answer`, or a card's declaration
/// (`params`): each key of a `metadata`, and a declaration's `uri` with its `params`.
fn ours(value: &Value, found: &mut Vec<(String, Value, &'static str)>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::Object(metadata)) = object.get("metadata") {
                let keys = metadata.iter().filter(|(key, _)| key.starts_with(BASE));
                let side = if object.contains_key("message") {
                    "request"
                } else {
                    "answer"
                };
                found.extend(keys.map(|(key, told)| (key.clone(), told.clone(), side)));
            }
            if let (Some(Value::String(uri)), Some(params)) =
                (object.get("uri"), object.get("params"))
            {
                found.push((uri.clone(), params.clone(), "params"));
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

/// Returns the file of the schema a value of `name` on the `side` it sits is held to: send's
/// three apart, else the extension's one.
fn file(name: &str, side: &str) -> String {
    if name == "send" {
        format!("send/v1.{side}.json")
    } else {
        format!("{name}/v1.json")
    }
}

/// Returns each wrong of `value` against the schema published at `file`, its formats checked.
fn wrongs(file: &str, value: &Value) -> Result<Vec<String>, Box<dyn Error>> {
    let schema = std::fs::read_to_string(pages().join(file))?;
    let schema = serde_json::from_str(&schema)?;
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)?;
    Ok(validator
        .iter_errors(value)
        .map(|e| e.to_string())
        .collect())
}

/// Each page's examples hold a value of its own extension, every value of every example names a
/// page, and each holds to that page's schema; a value made wrong does not.
///
/// Scenario: the two pages under `docs/a2a/`, their examples read out of them, send's request's
/// held to its request's schema and the rest of send's to its answer's; then custody's first
/// value with its position a number, and with its deadline no RFC 3339 time, and a bare
/// decision held as send's answer.
///
/// Expected behavior:
/// - each page has an example under its own address;
/// - each address in an example names a page of ours, and its value has no wrong;
/// - each value made wrong has one, its time checked as a format.
#[test]
fn each_example_on_an_extension_s_page_holds_to_its_schema() -> Result<(), Box<dyn Error>> {
    let names = ["custody", "send"];
    let mut custody = None;
    for name in names {
        let page = std::fs::read_to_string(pages().join(name).join("v1.md"))?;
        let mut found = Vec::new();
        for block in blocks(&page)? {
            ours(&block, &mut found);
        }
        assert!(
            found.iter().any(|(key, _, _)| named(key) == Some(name)),
            "{name} has no example"
        );
        for (key, value, side) in found {
            let of = named(&key).filter(|of| names.contains(of));
            let of = of.unwrap_or_else(|| panic!("{key}, on {name}'s page, names no page"));
            let held = wrongs(&file(of, side), &value)?;
            assert_eq!(held, Vec::<String>::new(), "{key}: {value}");
            if of == "custody" {
                custody.get_or_insert(value);
            }
        }
    }
    let custody = custody.ok_or("custody has no example")?;
    let mut position = custody.clone();
    position["position"] = Value::from(3);
    let mut time = custody;
    time["deadline"] = Value::from("09:00 on the 17th");
    let decision = serde_json::json!({ "decision": "granted" });
    for (file, wrong) in [
        ("custody/v1.json", position),
        ("custody/v1.json", time),
        ("send/v1.answer.json", decision),
    ] {
        assert_ne!(
            wrongs(file, &wrong)?,
            Vec::<String>::new(),
            "{file}: {wrong}"
        );
    }
    Ok(())
}
