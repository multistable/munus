// SPDX-License-Identifier: Apache-2.0
//! A plan's answer, and the read of a gated act with the plan it is: each enters the published
//! shapes as an addition that a client written before it reads, and each says what the other does
//! not.

use munus_wire::{Content, GatedSeen, GatedState, Open, Receipt, Seen, Selection};
use serde_json::json;

use super::SEEN_VALID;
use crate::compat::breaks;
use crate::derived;
use crate::fixtures::written_back;

/// The receipts that every language reads as valid.
const RECEIPT_VALID: &str = include_str!("../../../fixtures/receipt/valid.ndjson");

/// Returns the gated acts among the valid lines of what is seen, in their order, or why a line is
/// not read.
fn gated() -> Result<Vec<GatedSeen>, String> {
    let seen: Vec<Seen> = written_back(SEEN_VALID)?;
    let gated = seen.into_iter().filter_map(|seen| {
        let Seen::Gated(gated) = seen else {
            return None;
        };
        Some(gated)
    });
    Ok(gated.collect())
}

/// A plan's answer and the read of a gated act enter the published shapes as no break.
///
/// Scenario: the schema of a receipt against itself with the field `plan` taken out; the schemas
/// of a read and of what is seen, each against itself with the member `gated` taken out and its
/// key left out of the catch-all, as a client of the version before them reads them (§5, §13).
///
/// Expected behavior:
/// - none of the three breaks, so that a client of the version before reads a plan's receipt as a
///   receipt, and a gated act read as a thing it does not know.
#[test]
fn a_plan_s_answer_and_the_read_of_a_gated_act_enter_as_no_break() {
    let without_gated = |name: &str, sum: &[&str]| {
        let derived = derived::schema(name).unwrap();
        let mut before = derived.clone();
        let at = sum.iter().fold(&mut before, |value, key| &mut value[*key]);
        let members = at["anyOf"][0]["oneOf"].as_array_mut().unwrap();
        members.retain(|member| member["required"] != json!(["gated"]));
        let known = at["anyOf"][1]["propertyNames"]["not"]["enum"]
            .as_array_mut()
            .unwrap();
        known.retain(|key| key != "gated");
        breaks(&before, &derived)
    };
    let receipt = derived::schema("receipt").unwrap();
    let mut before = receipt.clone();
    before["properties"].as_object_mut().unwrap().remove("plan");

    let entered = [
        breaks(&before, &receipt),
        without_gated("read", &["$defs", "Thing"]),
        without_gated("seen", &[]),
    ];

    assert_eq!(entered, [const { Vec::<String>::new() }; 3]);
}

/// A plan's receipt says when it expires and not its form; a read of it says its form, whose digest
/// is the plan's, and states its expiry once, as the gated act's.
///
/// Scenario: the valid receipt of a plan, which opened its gated act and has no outcome; and the
/// first two valid gated acts seen: a plan that waits for its author's `apply`, with what it says,
/// and one whose state this version does not know (§5; §13, the reads `{receipt}` and `{gated}`).
///
/// Expected behavior:
/// - the receipt's plan has an expiry, 90000, and no form; it has no outcome, and opens one fact;
/// - the plan read has a form and no expiry of its own, and the gated act's expiry is the
///   receipt's;
/// - the form's digest is the plan's digest stated on both, and its seats' selection's digest the
///   selection stated;
/// - the plan read says `Pause new work until Monday.`;
/// - the second is kept with the text of its state, `a_later_state`, and waits for `approval`,
///   with neither a plan nor a text.
#[test]
fn a_plan_s_receipt_says_its_expiry_and_a_read_of_it_its_form() {
    let receipts: Vec<Receipt> = written_back(RECEIPT_VALID).unwrap();
    let receipt = receipts
        .iter()
        .find(|receipt| receipt.plan.is_some())
        .unwrap();
    let answered = receipt.plan.as_ref().unwrap();
    let seen = gated().unwrap();
    let read = seen[0].plan.as_ref().unwrap();
    let form = read.form.as_ref().unwrap();

    assert_eq!(
        answered.expires.as_ref().map(munus_wire::Natural::get),
        Some(90_000)
    );
    assert!(answered.form.is_none());
    assert!(receipt.outcome.is_none());
    assert_eq!(receipt.opened.len(), 1);
    assert!(read.expires.is_none());
    assert_eq!(Some(&seen[0].expires), answered.expires.as_ref());
    assert_eq!(form.digest().unwrap(), read.digest);
    assert_eq!(answered.digest, read.digest);
    assert_eq!(
        Selection::new(form.to.clone()).digest().unwrap(),
        read.selection
    );
    assert_eq!(seen[0].state, Open::Known(GatedState::Waiting));
    assert_eq!(
        seen[0].text,
        Some(Content::new(json!("Pause new work until Monday.")))
    );
    assert_eq!(seen.len(), 3);
    assert!(matches!(&seen[1].state, Open::Unknown(word) if word.as_str() == "a_later_state"));
    assert_eq!(seen[1].waits.as_str(), "approval");
    assert!(seen[1].plan.is_none() && seen[1].text.is_none());
}

/// A gated act that ended without passing, and not by its expiry, says the word its `end` states;
/// one that waits, or whose state this version does not know, says none; and the field enters the
/// published shape of what is seen as no break.
///
/// Scenario: the schema of what is seen against itself with `ending` taken out of a gated act's
/// fields, as a client of the version before it reads it; and the three valid gated acts seen: a
/// plan that waits, one whose state this version does not know, and a plan that ended at its pass
/// where the check `selection_cap` failed (§1.1, §5; §13, the read `{gated}`).
///
/// Expected behavior:
/// - taking `ending` out is no break, so that a client of the version before reads an ended plan
///   as a gated act;
/// - the plan that ended reads `ended`, waits for `apply` and says the ending `selection_cap`;
/// - the other two say no ending, and write none.
#[test]
fn a_gated_act_that_ended_at_its_pass_says_the_word_its_end_states() {
    let derived = derived::schema("seen").unwrap();
    let mut before = derived.clone();
    let fields = &mut before["$defs"]["GatedSeen"]["properties"];
    fields.as_object_mut().unwrap().remove("ending");
    let seen = gated().unwrap();
    let written: Vec<serde_json::Value> = (seen.iter())
        .map(|gated| serde_json::to_value(gated).unwrap())
        .collect();

    assert_eq!(breaks(&before, &derived), Vec::<String>::new());
    assert_eq!(seen[2].state, Open::Known(GatedState::Ended));
    assert_eq!(seen[2].waits.as_str(), "apply");
    let endings: Vec<Option<&str>> = (written.iter())
        .map(|gated| gated.get("ending").and_then(serde_json::Value::as_str))
        .collect();
    assert_eq!(endings, [None, None, Some("selection_cap")]);
}
