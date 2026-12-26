// SPDX-License-Identifier: Apache-2.0
//! Each committed schema against its type, and the committed registry against the registry.
//!
//! The staleness tests and the compatibility tests differ. After a change
//! that an older client can read, only the first fails, and the example
//! `schemas` rewrites the file. After a break both fail, and the example
//! refuses to rewrite it, so both keep failing. A file rewritten by hand after
//! a break is fresh, and the compatibility test cannot see the change once the
//! file holds it. The reasons' pages, written from the registry too, are `pages`',
//! and the type of the lists of keys that the sums' schemas are written with, `keys`'.

mod keys;
mod pages;

use munus_wire::{CodeEntry, Description, ReasonEntry};
use serde_json::Value;

use crate::{compat, derived, registry};

/// Each published shape's committed schema, by the name of its file.
const COMMITTED: [(&str, &str); 20] = [
    (
        "output.v1.json",
        include_str!("../../schemas/output.v1.json"),
    ),
    (
        "description.v2.json",
        include_str!("../../schemas/description.v2.json"),
    ),
    ("act.v2.json", include_str!("../../schemas/act.v2.json")),
    ("entry.v2.json", include_str!("../../schemas/entry.v2.json")),
    (
        "receipt.v1.json",
        include_str!("../../schemas/receipt.v1.json"),
    ),
    ("field.v1.json", include_str!("../../schemas/field.v1.json")),
    (
        "problem.v1.json",
        include_str!("../../schemas/problem.v1.json"),
    ),
    (
        "signal.v1.json",
        include_str!("../../schemas/signal.v1.json"),
    ),
    (
        "signalled.v1.json",
        include_str!("../../schemas/signalled.v1.json"),
    ),
    ("read.v1.json", include_str!("../../schemas/read.v1.json")),
    ("seen.v1.json", include_str!("../../schemas/seen.v1.json")),
    (
        "waited.v1.json",
        include_str!("../../schemas/waited.v1.json"),
    ),
    (
        "advance.v1.json",
        include_str!("../../schemas/advance.v1.json"),
    ),
    (
        "advanced.v1.json",
        include_str!("../../schemas/advanced.v1.json"),
    ),
    ("bell.v1.json", include_str!("../../schemas/bell.v1.json")),
    ("rung.v1.json", include_str!("../../schemas/rung.v1.json")),
    ("call.v1.json", include_str!("../../schemas/call.v1.json")),
    (
        "called.v1.json",
        include_str!("../../schemas/called.v1.json"),
    ),
    ("retry.v1.json", include_str!("../../schemas/retry.v1.json")),
    (
        "health.v1.json",
        include_str!("../../schemas/health.v1.json"),
    ),
];

/// The committed registry, version 1.
const REGISTRY: &str = include_str!("../../registry.v1.json");

/// Every published shape has one committed schema, and the crate gives it.
///
/// Scenario: the committed schemas, `schemas/<shape>.v<major>.json`, by the
/// name of their shape, beside the twenty published shapes, `output`,
/// `description`, `act`, `entry`, `receipt`, `field`, `problem`, `signal`,
/// `signalled`, `read`, `seen`, `waited`, `advance`, `advanced`, `bell`,
/// `rung`, `call`, `called`, `retry` and `health`, and the
/// crate's `OUTPUT_SCHEMA`, `DESCRIPTION_SCHEMA`, `ACT_SCHEMA`, `ENTRY_SCHEMA`,
/// `RECEIPT_SCHEMA`, `FIELD_SCHEMA`, `PROBLEM_SCHEMA`, `SIGNAL_SCHEMA`,
/// `SIGNALLED_SCHEMA`, `READ_SCHEMA`, `SEEN_SCHEMA`, `WAITED_SCHEMA`,
/// `ADVANCE_SCHEMA`, `ADVANCED_SCHEMA`, `BELL_SCHEMA`, `RUNG_SCHEMA`,
/// `CALL_SCHEMA`, `CALLED_SCHEMA`, `RETRY_SCHEMA` and `HEALTH_SCHEMA`.
///
/// Expected behavior:
/// - the committed schemas are the files of the published shapes, one each and
///   in order, each of major version 1 but the act's and the entry's, of 2;
/// - each of the crate's twenty constants is the committed text of its shape,
///   in that order.
#[test]
fn every_published_shape_has_one_committed_schema_which_the_crate_gives() {
    let committed: Vec<&str> = COMMITTED.iter().map(|(file, _)| *file).collect();
    let files: Vec<String> = derived::NAMES
        .iter()
        .map(|(name, major)| derived::file(name, *major))
        .collect();
    assert_eq!(committed, files);
    assert_eq!(
        committed,
        [
            "output.v1.json",
            "description.v2.json",
            "act.v2.json",
            "entry.v2.json",
            "receipt.v1.json",
            "field.v1.json",
            "problem.v1.json",
            "signal.v1.json",
            "signalled.v1.json",
            "read.v1.json",
            "seen.v1.json",
            "waited.v1.json",
            "advance.v1.json",
            "advanced.v1.json",
            "bell.v1.json",
            "rung.v1.json",
            "call.v1.json",
            "called.v1.json",
            "retry.v1.json",
            "health.v1.json",
        ]
    );
    let texts: Vec<&str> = COMMITTED.iter().map(|(_, text)| *text).collect();
    assert_eq!(
        [
            munus_wire::OUTPUT_SCHEMA,
            munus_wire::DESCRIPTION_SCHEMA,
            munus_wire::ACT_SCHEMA,
            munus_wire::ENTRY_SCHEMA,
            munus_wire::RECEIPT_SCHEMA,
            munus_wire::FIELD_SCHEMA,
            munus_wire::PROBLEM_SCHEMA,
            munus_wire::SIGNAL_SCHEMA,
            munus_wire::SIGNALLED_SCHEMA,
            munus_wire::READ_SCHEMA,
            munus_wire::SEEN_SCHEMA,
            munus_wire::WAITED_SCHEMA,
            munus_wire::ADVANCE_SCHEMA,
            munus_wire::ADVANCED_SCHEMA,
            munus_wire::BELL_SCHEMA,
            munus_wire::RUNG_SCHEMA,
            munus_wire::CALL_SCHEMA,
            munus_wire::CALLED_SCHEMA,
            munus_wire::RETRY_SCHEMA,
            munus_wire::HEALTH_SCHEMA,
        ],
        texts.as_slice()
    );
}

/// Each committed schema is the one its type derives.
///
/// Scenario: each committed schema, beside the schema that its type derives,
/// written as a committed file is.
///
/// Expected behavior:
/// - each committed file is the derived schema's text, byte for byte.
#[test]
fn each_committed_schema_is_the_one_its_type_derives() {
    for ((name, _), (file, committed)) in derived::NAMES.iter().zip(COMMITTED) {
        let text = derived::text(&derived::schema(name).unwrap()).unwrap();
        assert!(
            committed == text,
            "`crates/wire/schemas/{file}` is not the schema that its type derives. \
             Run `cargo run -p munus-wire --example schemas`, which rewrites it when an older client \
             can read the change and refuses otherwise."
        );
    }
}

/// A client written against each committed schema reads what its type describes.
///
/// Scenario: each committed schema as the older one, and the schema that its type
/// derives as the newer, under the rules of the compatibility test (OUT-003).
///
/// Expected behavior:
/// - the compatibility test finds no break for either shape.
#[test]
fn a_client_written_against_each_committed_schema_reads_what_its_type_describes() {
    for ((name, _), (file, committed)) in derived::NAMES.iter().zip(COMMITTED) {
        let committed = serde_json::from_str(committed).unwrap();
        let breaks = compat::breaks(&committed, &derived::schema(name).unwrap());
        assert!(
            breaks.is_empty(),
            "`{name}` breaks a client written against `crates/wire/schemas/{file}` (OUT-003): {breaks:#?}"
        );
    }
}

/// The committed registry is the registry.
///
/// Scenario: `registry.v1.json`, beside the registry as data, made from
/// `Code::ALL` and `Reason::ALL` and written as a committed file is.
///
/// Expected behavior:
/// - the committed file is the registry's text, byte for byte.
#[test]
fn the_committed_registry_is_the_registry() {
    let text = derived::text(&derived::registry()).unwrap();
    assert!(
        REGISTRY == text,
        "`crates/wire/registry.v1.json` is not the registry. Run `cargo run -p munus-wire --example schemas`, \
         which rewrites it when an older client can read the change and refuses otherwise."
    );
}

/// A client written against the committed registry reads the registry.
///
/// Scenario: `registry.v1.json` as the older registry, and the registry as data
/// as the newer, under the rules of the registry's compatibility test.
///
/// Expected behavior:
/// - the registry's compatibility test finds no break.
#[test]
fn a_client_written_against_the_committed_registry_reads_the_registry() {
    let committed = serde_json::from_str(REGISTRY).unwrap();
    let breaks = registry::registry_breaks(&committed, &derived::registry());
    assert!(
        breaks.is_empty(),
        "the registry breaks a client written against `crates/wire/registry.v1.json`: {breaks:#?}"
    );
}

/// Every entry of the committed registry is what `describe` gives, and is written
/// back as it is.
///
/// Scenario: each code and each reason of `registry.v1.json`, under the key that
/// names its kind, as `describe` returns it.
///
/// Expected behavior:
/// - the registry holds at least one code and at least one reason;
/// - each entry is read as a description, and written back byte for byte;
/// - the codes are read as entries of codes, as many as `Code::ALL`;
/// - the reasons are read as entries of reasons, as many as `Reason::ALL`.
#[test]
fn every_entry_of_the_committed_registry_is_what_describe_gives_and_is_written_back_as_it_is() {
    let registry: Value = serde_json::from_str(REGISTRY).unwrap();
    for (list, kind) in [("codes", "code"), ("reasons", "reason")] {
        let entries = registry[list].as_array().unwrap();
        assert!(!entries.is_empty(), "the registry has no {list}");
        for entry in entries {
            let line = serde_json::json!({ kind: entry }).to_string();
            let described: Description = serde_json::from_str(&line).unwrap();
            assert_eq!(serde_json::to_string(&described).unwrap(), line);
        }
    }
    let codes: Vec<CodeEntry> = serde_json::from_value(registry["codes"].clone()).unwrap();
    let reasons: Vec<ReasonEntry> = serde_json::from_value(registry["reasons"].clone()).unwrap();
    assert_eq!(codes.len(), munus_wire::Code::ALL.len());
    assert_eq!(reasons.len(), munus_wire::Reason::ALL.len());
}
