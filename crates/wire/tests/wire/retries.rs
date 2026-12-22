// SPDX-License-Identifier: Apache-2.0
//! An act's literal retry as every client keeps it: its examples, valid, newer and invalid, and the compatibility rule on its schema.

use munus_wire::Retry;
use serde_json::json;

use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::shape_breaks;

const RETRY_VALID: &str = include_str!("../../fixtures/retry/valid.ndjson");
const RETRY_NEWER: &str = include_str!("../../fixtures/retry/newer.json");
const RETRY_INVALID: &str = include_str!("../../fixtures/retry/invalid.json");

written_by_the_library!(Retry);

/// Every valid retry is written back byte for byte, whatever its body holds.
///
/// Scenario: the retries that every client reads as valid, one a line: one with a principal and
/// one without; one whose act's content holds a letter outside ASCII, a quote, a backslash, a
/// control character, a newline, a line separator (U+2028), a character outside the basic plane
/// and DEL; and one whose body has a newline and a tab between its tokens.
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the principals are `ana`, none, `ana` and none, and each body is the act of its id.
#[test]
fn every_valid_retry_is_written_back_byte_for_byte_whatever_its_body_holds() {
    let retries: Vec<Retry> = written_back(RETRY_VALID).unwrap();

    let principals: Vec<Option<&str>> = (retries.iter())
        .map(|retry| retry.principal.as_ref().map(munus_wire::Text::as_str))
        .collect();
    assert_eq!(principals, [Some("ana"), None, Some("ana"), None]);
    assert!(
        retries[2]
            .body
            .as_str()
            .contains("é \\\" \\\\ \\u0001 \\n \u{2028} \u{1F600} \u{7f}"),
        "{:?}",
        retries[2]
    );
}

/// A retry a client kept before this version, or one a later version wrote, is written back in the one shape, and an invalid one is refused for its reason.
///
/// Scenario: a retry as the Python client of an earlier release wrote it, six fields with
/// `digest`, spaces after each `,` and `:`, and every character past ASCII escaped; one as the
/// TypeScript client wrote it, with `principal` `null` and a `digest`; one with a field that this
/// version does not know; and the retries that every client must refuse: a list, each of the
/// four required fields missing, a server of no text, an empty space, a principal of no text, a
/// body that is an object, a body that is no JSON, a body that is a list, a body with no id, a
/// body of an id alone, and a body of another id.
///
/// Expected behavior:
/// - each newer line is written back as its line written back: three;
/// - each invalid example is refused for its reason: fourteen.
#[test]
fn a_retry_kept_before_is_written_back_in_the_one_shape_and_an_invalid_one_refused() {
    assert_eq!(newer_written_back::<Retry>(RETRY_NEWER), Ok(3));
    assert_eq!(refused::<Retry>(RETRY_INVALID), Ok(14));
}

/// A retry's `Debug` names its act and leaves the act's bytes out.
///
/// Scenario: the first valid retry, whose body holds the act whole, shown by `Debug`.
///
/// Expected behavior:
/// - it names the server, the principal, the space and the id, and holds nothing of the body.
#[test]
fn a_retry_s_debug_names_its_act_and_leaves_its_bytes_out() {
    let retries: Vec<Retry> = written_back(RETRY_VALID).unwrap();

    let shown = format!("{:?}", retries[0]);

    assert!(shown.contains("127.0.0.1:7117") && shown.contains("ana") && shown.contains("a1"));
    assert!(!shown.contains("attend"), "{shown}");
}

/// A retry's schema changes only in a way that an older client can read (OUT-003).
///
/// Scenario: the schema the type derives, held by the crate's one compatibility test against
/// itself after one change: `body` no longer required; and an optional field added.
///
/// Expected behavior:
/// - the first breaks once, naming `body`;
/// - the added field does not break.
#[test]
fn a_retry_s_schema_changes_only_as_an_older_client_reads() {
    let optional = shape_breaks("retry", |schema| {
        schema["required"] = json!(["server", "space", "id"]);
    })
    .unwrap();
    let added = shape_breaks("retry", |schema| {
        schema["properties"]["kept_at"] = json!({ "type": "string" });
    })
    .unwrap();

    assert_eq!(optional.len(), 1, "{optional:?}");
    assert!(optional[0].contains("`body`"), "{optional:?}");
    assert_eq!(added, Vec::<String>::new());
}
