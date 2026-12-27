// SPDX-License-Identifier: Apache-2.0
//! The kernel's words as they travel: the examples of an act, an entry, a receipt and a field, the spelling of a field's value, and the compatibility rule on their schemas.

use munus_wire::{
    Act, ActName, ActOutcome, Author, Capacity, Entry, FactKind, Field, FieldType, MadeAs, Open,
    Receipt, Strength, WakeDecision,
};
use serde_json::{Value, json};

use crate::compat::breaks;
use crate::derived;
use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};

const ACT_VALID: &str = include_str!("../../fixtures/act/valid.ndjson");
const ACT_NEWER: &str = include_str!("../../fixtures/act/newer.json");
const ACT_INVALID: &str = include_str!("../../fixtures/act/invalid.json");
const ENTRY_VALID: &str = include_str!("../../fixtures/entry/valid.ndjson");
const ENTRY_NEWER: &str = include_str!("../../fixtures/entry/newer.json");
const ENTRY_INVALID: &str = include_str!("../../fixtures/entry/invalid.json");
const RECEIPT_VALID: &str = include_str!("../../fixtures/receipt/valid.ndjson");
const RECEIPT_NEWER: &str = include_str!("../../fixtures/receipt/newer.json");
const RECEIPT_INVALID: &str = include_str!("../../fixtures/receipt/invalid.json");
const FIELD_VALID: &str = include_str!("../../fixtures/field/valid.ndjson");
const FIELD_NEWER: &str = include_str!("../../fixtures/field/newer.json");
const FIELD_INVALID: &str = include_str!("../../fixtures/field/invalid.json");

written_by_the_library!(Act, Entry, Receipt, Field);

/// Returns the name of what `open` holds: its member's spelling, or the unknown text.
pub fn spelt<T: serde::Serialize>(open: &Open<T>) -> String {
    serde_json::to_value(open)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Every valid act is written back byte for byte, and each of its forms is there.
///
/// Scenario: the acts that every language reads as valid, one a line: an
/// `attend` that states nothing, a `rule` made as the scope's owner, a `send`
/// with its content, one that names a seat as its capacity and the generation
/// it read, a `witness` under a grant, a `take` under a capacity of a key this
/// version does not know, an act of a word this version does not know, whose
/// content is `null`, an `attend` made as a seat whose text is `owner`, two
/// made under a hold, one of them naming its incarnation, and a redrive, an
/// `assign` of a task, made as a seat under its hold at its incarnation;
/// each but the `rule` made as a seat (§7, §2, §1.1).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - what the acts are made as is, in order, a seat, the owner, and a seat for
///   each of the nine others, the seat `owner` among them;
/// - the lines hold a capacity of each form, a seat, a grant and one of a key
///   this version does not know;
/// - they hold a generation, a content, and an act of a word this version does
///   not know, kept as its text.
#[test]
fn every_valid_act_is_written_back_byte_for_byte_and_each_form_is_there() {
    let acts: Vec<Act> = written_back(ACT_VALID).unwrap();
    let made_as: Vec<&str> = acts
        .iter()
        .map(|act| match &act.made_as {
            MadeAs::Seat(_) => "seat",
            MadeAs::Owner => "owner",
            _ => "a form that this test does not name",
        })
        .collect();
    assert_eq!(
        made_as,
        [
            "seat", "owner", "seat", "seat", "seat", "seat", "seat", "seat", "seat", "seat", "seat"
        ]
    );
    let capacities: Vec<&str> = acts
        .iter()
        .filter_map(|act| match act.capacity.as_ref()? {
            Capacity::Seat(_) => Some("seat"),
            Capacity::Grant(_) => Some("grant"),
            Capacity::Unknown(..) => Some("unknown"),
            _ => Some("a capacity that this test does not name"),
        })
        .collect();
    assert_eq!(capacities, ["seat", "grant", "unknown"]);
    assert!(acts.iter().any(|act| act.generation.is_some()));
    assert!(acts.iter().any(|act| act.content.is_some()));
    assert!(
        acts.iter()
            .any(|act| matches!(&act.act, Open::Unknown(text) if text.as_str() == "a_later_act"))
    );
}

/// Every valid entry is written back byte for byte, and each of its forms is there.
///
/// Scenario: the entries that every language reads as valid, one a line: a
/// reaction of the plane, due when it was applied; a principal's send that was
/// admitted, with its content's digest; a gated send under a capacity, at the
/// largest generation and revision of 64 bits; the owner's `rule`, made with
/// no seat; one whose author, act, outcome and fact's kind are each a member
/// this version does not know; and a reaction whose author is an object of a
/// key this version does not know (§1.1).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the authors are, in order, the plane, a principal at a seat, one with a
///   capacity, the scope's owner, and a kind of author this version does not
///   know, by its text and then by its key, kept with its value;
/// - the outcomes are, in order, `applied`, `admitted`, `gated`, `admitted`,
///   the text `a_later_outcome` and `applied`;
/// - a generation and a revision of 18446744073709551615 are read as that
///   number;
/// - the lines hold a content's digest, a time it was due, and a fact of a kind
///   this version does not know.
#[test]
fn every_valid_entry_is_written_back_byte_for_byte_and_each_form_is_there() {
    let entries: Vec<Entry> = written_back(ENTRY_VALID).unwrap();
    let authors: Vec<&str> = entries
        .iter()
        .map(|entry| match &entry.author {
            Author::Plane => "plane",
            Author::Party { capacity, .. } if capacity.is_some() => "party in a capacity",
            Author::Party { .. } => "party",
            Author::Owner { .. } => "owner",
            Author::Unknown(_, None) => "unknown text",
            Author::Unknown(..) => "unknown key",
            _ => "an author that this test does not name",
        })
        .collect();
    assert_eq!(
        authors,
        [
            "plane",
            "party",
            "party in a capacity",
            "owner",
            "unknown text",
            "unknown key"
        ]
    );
    assert!(matches!(
        entries.last().map(|entry| &entry.author),
        Some(Author::Unknown(key, Some(value)))
            if key.as_str() == "a_later_author" && value["for"] == "agent/ana"
    ));
    let outcomes: Vec<String> = entries.iter().map(|entry| spelt(&entry.outcome)).collect();
    assert_eq!(
        outcomes,
        [
            "applied",
            "admitted",
            "gated",
            "admitted",
            "a_later_outcome",
            "applied"
        ]
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry.generation.get() == u64::MAX && entry.revision.get() == u64::MAX)
    );
    assert!(entries.iter().any(|entry| entry.content_digest.is_some()));
    assert!(entries.iter().any(|entry| entry.due.is_some()));
    assert!(
        entries.iter().flat_map(|entry| &entry.effects).any(
            |fact| matches!(&fact.kind, Open::Unknown(text) if text.as_str() == "a_later_kind")
        )
    );
}

/// Every valid receipt is written back byte for byte, and each of its outcomes and wakes is there.
///
/// Scenario: the receipts that every language reads as valid, one a line: an
/// admitted send that opened a task and was granted a wake; a write that
/// opened nothing and has no outcome; a gated send whose wake is decided at its
/// pass; a set whose wake was folded, with its reason; one whose outcome and
/// decision are members this version does not know; two acts that came too
/// late, one of a canceled task and one of a task whose ending this version does
/// not know; a take of a seat's; a plan's, with no outcome; two applies whose
/// plan's pass failed; and a send's that opened several copies, naming their
/// message alone, with no outcome, and the two addresses nobody holds (§13; §4.5; §4.7; §5).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the outcomes are, in order, `admitted`, none, `gated`, none, the text
///   `a_later_outcome`, and none seven times;
/// - the decisions on a wake are, in order, `granted`, none, `at_the_pass`,
///   `folded`, the text `a_later_decision`, and none seven times;
/// - one wake carries its reason.
#[test]
fn every_valid_receipt_is_written_back_byte_for_byte_and_each_form_is_there() {
    let receipts: Vec<Receipt> = written_back(RECEIPT_VALID).unwrap();
    let outcomes: Vec<String> = receipts
        .iter()
        .map(|receipt| receipt.outcome.as_ref().map_or_default(spelt))
        .collect();
    assert_eq!(
        outcomes,
        [
            "admitted",
            "",
            "gated",
            "",
            "a_later_outcome",
            "",
            "",
            "",
            "",
            "",
            "",
            ""
        ]
    );
    let decisions: Vec<String> = receipts
        .iter()
        .map(|receipt| {
            receipt
                .wake
                .as_ref()
                .map_or_default(|wake| spelt(&wake.decision))
        })
        .collect();
    assert_eq!(
        decisions,
        [
            "granted",
            "",
            "at_the_pass",
            "folded",
            "a_later_decision",
            "",
            "",
            "",
            "",
            "",
            "",
            ""
        ]
    );
    assert!(
        receipts
            .iter()
            .any(|receipt| receipt.wake.as_ref().is_some_and(|wake| wake.why.is_some()))
    );
}

/// Every valid receipt names one fact at most, and says, where it has one, the incarnation it
/// began, how its task had ended where it came too late, how its plan ended where its pass
/// failed, and the addresses nobody holds.
///
/// Scenario: the receipts that every language reads as valid, as above: among them two acts that
/// came too late, a take of a seat's, two applies whose plan's pass failed, one at a check that
/// carries no values and one at a lookup that names the nearest role, and a send's that opened
/// several copies (§13; §3.3; §4.5; §4.7; §5).
///
/// Expected behavior:
/// - the eighth alone carries its incarnation, 2;
/// - the sixth and the seventh alone are late, of a task `canceled` and of one
///   that ended in the text `a_later_ending`;
/// - the tenth and the eleventh alone say how a plan ended: `g3` at
///   `selection_cap` with no details, and `g4` at `undeclared`, its details
///   naming the nearest role, `agent`; neither opened anything;
/// - each names one fact at most, and the last its message, `m7`; and the last alone names
///   addresses nobody holds, `agent/cy` then `agent/bo`.
#[test]
fn every_valid_receipt_names_one_fact_at_most_and_says_what_else_became_of_its_act() {
    let receipts: Vec<Receipt> = written_back(RECEIPT_VALID).unwrap();
    let said: Vec<Option<u64>> = (receipts.iter())
        .map(|receipt| receipt.incarnation.as_ref().map(munus_wire::Natural::get))
        .collect();
    assert_eq!(
        said,
        [
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(2),
            None,
            None,
            None,
            None
        ]
    );
    let late: Vec<String> = receipts
        .iter()
        .map(|receipt| receipt.late.as_ref().map_or_default(spelt))
        .collect();
    assert_eq!(
        late,
        [
            "",
            "",
            "",
            "",
            "",
            "canceled",
            "a_later_ending",
            "",
            "",
            "",
            "",
            ""
        ]
    );
    let ended: Vec<Option<Value>> = (receipts.iter())
        .map(|receipt| (receipt.ended.as_ref()).map(|ended| serde_json::to_value(ended).unwrap()))
        .collect();
    let at_cap = json!({"gated": "g3", "ending": "selection_cap", "details": {}});
    let nearest = json!({"gated": "g4", "ending": "undeclared", "details": {"nearest": ["agent"]}});
    assert!(ended[..9].iter().all(Option::is_none), "{ended:?}");
    assert_eq!(ended[9..], [Some(at_cap), Some(nearest), None]);
    assert!((receipts[9..11].iter()).all(|receipt| receipt.opened.is_empty()));
    assert!(receipts.iter().all(|receipt| receipt.opened.len() <= 1));
    let last = receipts.last().map(|receipt| &receipt.opened[..]);
    let message = munus_wire::Fact::new(FactKind::Message, munus_wire::Text::new("m7").unwrap());
    assert_eq!(last, Some(&[message][..]));
    let unheld = receipts.iter().flat_map(|receipt| &receipt.unheld);
    assert!(
        unheld
            .map(munus_wire::Text::as_str)
            .eq(["agent/cy", "agent/bo"])
    );
    assert!((receipts[..11].iter()).all(|receipt| receipt.unheld.is_empty()));
}

/// Every valid field is written back byte for byte, and each type is there.
///
/// Scenario: the fields that every language reads as valid, one a line: one of
/// each type of the closed list, `number` with a unit and `value` with a list
/// and a strength; a strength and a type this version does not know (§6.6).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the types are, in order, `number`, `value`, `timestamp`, `text`, `value`
///   and the text `a_later_type`;
/// - the strengths are, in order, none, `required`, none, none, the text
///   `a_later_strength` and none.
#[test]
fn every_valid_field_is_written_back_byte_for_byte_and_each_type_is_there() {
    let fields: Vec<Field> = written_back(FIELD_VALID).unwrap();
    let types: Vec<String> = fields
        .iter()
        .map(|field| spelt(&field.field_type))
        .collect();
    assert_eq!(
        types,
        [
            "number",
            "value",
            "timestamp",
            "text",
            "value",
            "a_later_type"
        ]
    );
    let strengths: Vec<String> = fields
        .iter()
        .map(|field| field.strength.as_ref().map_or_default(spelt))
        .collect();
    assert_eq!(strengths, ["", "required", "", "", "a_later_strength", ""]);
}

/// Every act, entry, receipt and field that a later version wrote is written back without what it added.
///
/// Scenario: for each of the four shapes, its lines that carry a field that a
/// later version added, each with the line that this version writes back:
/// two acts, two entries, one of them with a field added inside its author, a
/// receipt and a field. What varies is the shape.
///
/// Expected behavior:
/// - each line differs from its line written back, is read, and is written back
///   as that line, which is itself written back byte for byte, as many for each
///   shape as it holds: 2, 2, 1 and 1.
#[test]
fn every_newer_value_of_the_kernel_s_words_is_written_back_without_what_it_added() {
    assert_eq!(newer_written_back::<Act>(ACT_NEWER), Ok(2));
    assert_eq!(newer_written_back::<Entry>(ENTRY_NEWER), Ok(2));
    assert_eq!(newer_written_back::<Receipt>(RECEIPT_NEWER), Ok(1));
    assert_eq!(newer_written_back::<Field>(FIELD_NEWER), Ok(1));
}

/// Every invalid act, entry, receipt and field is refused, in the words that its example states.
///
/// Scenario: for each of the four shapes, the examples that every language must
/// refuse, each with `because`, a sentence that says why, and `rust`, what this
/// crate's reader says: among them a number of 64 bits given as a JSON number,
/// a whole number past ±9007199254740991 in what an act or an entry states or
/// in a content, a digest that is not SHA-256's in lower case, a member spelt
/// in capitals, an optional field given as `null`, and an act that does not
/// say what it is made as, or says it in a form that is neither a seat nor the
/// owner: the plane's, the owner spelt `Owner` or ` owner`, and an object of no
/// key, of two or of one seat given twice among them; and an entry whose author
/// is a principal's fields bare, as version 1 wrote it, the owner with no
/// principal, or an object of two keys. What varies is the shape.
///
/// Expected behavior:
/// - each example has a `because` that ends with a full stop;
/// - each is refused, and the reader's words, without the place in the line,
///   are its `rust`, as many for each shape as it holds: 28, 14, 8 and 4.
#[test]
fn every_invalid_value_of_the_kernel_s_words_is_refused_for_its_reason() {
    assert_eq!(refused::<Act>(ACT_INVALID), Ok(28));
    assert_eq!(refused::<Entry>(ENTRY_INVALID), Ok(14));
    assert_eq!(refused::<Receipt>(RECEIPT_INVALID), Ok(8));
    assert_eq!(refused::<Field>(FIELD_INVALID), Ok(4));
}

/// What an act is made as is a closed choice, on the wire as in code: a seat, or the scope's owner.
///
/// Scenario: an `attend` made as `agent/bo`, a `rule` made as the owner, and an
/// `attend` made as a seat whose text is `owner`; the `attend` with `as` left
/// out, and given as the plane, as a bare seat, as an object of the key
/// `grant`, as `null`, as `Owner`, as ` owner`, as an object of no key, as a
/// seat beside another key, as a seat beside a grant and as one seat given
/// twice; and the schema that the act's type derives, once as it is and once
/// with a third form of `as`, the text `plane`, added (§2, §1.1).
///
/// Expected behavior:
/// - the first two are read as made as the seat and as the owner, and written
///   back as they came;
/// - the third is read as made as the seat `owner`, never as the owner, and
///   its digest is not the digest of the same `attend` made as the owner;
/// - each of the eleven others is refused, in words that name the two forms;
/// - the schema of `as` is `oneOf` an object of the one key `seat` and the text
///   `owner`, with no member for the unknown;
/// - the third form breaks a client written against the schema.
#[test]
fn what_an_act_is_made_as_is_a_closed_choice_of_a_seat_or_the_owner() {
    let seat = r#"{"id":"a1","act":"attend","as":{"seat":"agent/bo"},"declared":[]}"#;
    let owner = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent"]}"#;
    let agent = MadeAs::Seat(munus_wire::Text::new("agent/bo").unwrap());
    for (line, made_as) in [(seat, agent), (owner, MadeAs::Owner)] {
        let act: Act = serde_json::from_str(line).unwrap();
        assert_eq!(act.made_as, made_as);
        assert_eq!(serde_json::to_string(&act).unwrap(), line);
    }
    let named = r#"{"id":"a1","act":"attend","as":{"seat":"owner"},"declared":[]}"#;
    let named: Act = serde_json::from_str(named).unwrap();
    let owner_seat = MadeAs::Seat(munus_wire::Text::new("owner").unwrap());
    assert_eq!(named.made_as, owner_seat);
    let mut as_owner = named.clone();
    as_owner.made_as = MadeAs::Owner;
    assert_ne!(named.digest().unwrap(), as_owner.digest().unwrap());
    let forms = r#"`{"seat":"<role>/<key>"}` or `"owner"`"#;
    let given = [
        "",
        r#""as":"plane","#,
        r#""as":"agent/bo","#,
        r#""as":{"grant":"g1"},"#,
        r#""as":null,"#,
        r#""as":"Owner","#,
        r#""as":" owner","#,
        r#""as":{},"#,
        r#""as":{"seat":"agent/bo","x":1},"#,
        r#""as":{"seat":"agent/bo","grant":"g1"},"#,
        r#""as":{"seat":"agent/bo","seat":"agent/cy"},"#,
    ];
    for given in given {
        let line = format!(r#"{{"id":"a1","act":"attend",{given}"declared":[]}}"#);
        let refused = serde_json::from_str::<Act>(&line).unwrap_err().to_string();
        assert!(refused.contains(forms), "{refused}");
    }
    let schema = derived::schema("act").unwrap();
    assert_eq!(
        schema["$defs"]["MadeAs"]["oneOf"],
        json!([
            {
                "type": "object",
                "properties": {
                    "seat": {
                        "type": "string",
                        "minLength": 1,
                        "description": "An agent's seat that the principal attends, the seat it acts as (§2)."
                    }
                },
                "required": ["seat"],
                "additionalProperties": false
            },
            {
                "type": "string",
                "const": "owner",
                "description": "The holder of a scope's `owner` seat, acting with no seat (§1.1, §12)."
            }
        ])
    );
    let plane = shape_breaks("act", |schema| {
        let forms = schema["$defs"]["MadeAs"]["oneOf"].as_array_mut().unwrap();
        forms.push(json!({ "type": "string", "const": "plane" }));
    });
    assert!(plane.is_some_and(|breaks| !breaks.is_empty()));
}

/// No act the wire reads has an id beginning `charter:`, the server's own, so that the plane can
/// trust a `rule` made under one to be its start's.
///
/// Scenario: the owner's `rule` of `agent` under the id `charter:a`, under `Charter:a`, and under
/// `own-charter:a`; and an `attend` under `charter:`.
///
/// Expected behavior:
/// - the first and the last are refused, in words that name `charter:`;
/// - the second and the third are read.
#[test]
fn no_act_the_wire_reads_has_an_id_beginning_as_a_charter_s() {
    let line = |id: &str, act: &str| {
        format!(r#"{{"id":"{id}","act":"{act}","as":"owner","declared":["agent"]}}"#)
    };
    let read = |id: &str, act: &str| serde_json::from_str::<Act>(&line(id, act));

    let refused = [read("charter:a", "rule"), read("charter:", "attend")];
    let taken = [read("Charter:a", "rule"), read("own-charter:a", "rule")];

    for refused in refused {
        let words = refused.unwrap_err().to_string();
        assert!(words.contains("`charter:`"), "{words}");
    }
    assert!(taken.iter().all(Result::is_ok), "{taken:?}");
}

/// Each member of each sum of the kernel's words is spelt as a name, and read back as itself.
///
/// Scenario: every member of `ActName`, `ActOutcome`, `FactKind`,
/// `WakeDecision`, `FieldType` and `Strength`, each written, then read as the
/// open sum; and a word of the specification that holds a space, `take back`
/// (§8.2). What varies is the member.
///
/// Expected behavior:
/// - each member is written as a text spelt as a name, and read back as the
///   same known member;
/// - the sums hold 37, 3, 17, 4, 4 and 3 members;
/// - `take back` is written `take_back`.
#[test]
fn each_member_of_each_sum_is_spelt_as_a_name_and_read_back_as_itself() {
    fn each<T>(all: &[T]) -> usize
    where
        T: serde::Serialize + Clone + PartialEq + std::fmt::Debug,
        Open<T>: serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        for member in all {
            let text = serde_json::to_value(member).unwrap();
            assert!(
                munus_wire::Name::new(text.as_str().unwrap()).is_ok(),
                "{text}"
            );
            let read: Open<T> = serde_json::from_value(text).unwrap();
            assert_eq!(read, Open::Known(member.clone()));
        }
        all.len()
    }
    let counts = [
        each(ActName::ALL),
        each(ActOutcome::ALL),
        each(FactKind::ALL),
        each(WakeDecision::ALL),
        each(FieldType::ALL),
        each(Strength::ALL),
    ];
    assert_eq!(counts, [37, 3, 17, 4, 4, 3]);
    assert_eq!(
        serde_json::to_value(ActName::TakeBack).unwrap(),
        json!("take_back")
    );
}

/// A field's value is spelt as its type says, and a number is a whole number of 64 bits.
///
/// Scenario: a table of texts given as the value of a field of each type of
/// the closed list (§6.6): numbers at the bounds of 64 bits and past them, with
/// a fraction, a leading zero, `-0`, a sign `+` and an exponent; timestamps in
/// seconds, with a leading zero and below zero; values and texts, empty or not.
/// What varies is the type and the text.
///
/// Expected behavior:
/// - each text is admitted, or not, as the table says beside it.
#[test]
fn a_field_s_value_is_spelt_as_its_type_says() {
    let cases = [
        (FieldType::Number, "0", true),
        (FieldType::Number, "-25000", true),
        (FieldType::Number, "9223372036854775807", true),
        (FieldType::Number, "-9223372036854775808", true),
        (FieldType::Number, "9223372036854775808", false),
        (FieldType::Number, "19.99", false),
        (FieldType::Number, "007", false),
        (FieldType::Number, "-0", false),
        (FieldType::Number, "+5", false),
        (FieldType::Number, "1e3", false),
        (FieldType::Number, "", false),
        (FieldType::Number, "-", false),
        (FieldType::Timestamp, "1209600", true),
        (FieldType::Timestamp, "0", true),
        (FieldType::Timestamp, "01", false),
        (FieldType::Timestamp, "-1", false),
        (FieldType::Value, "steel", true),
        (FieldType::Value, "", false),
        (FieldType::Text, "A quote, please.", true),
        (FieldType::Text, "", false),
    ];
    for (field_type, text, admitted) in cases {
        assert_eq!(field_type.admits(text), admitted, "{field_type:?} {text:?}");
    }
}

/// Returns what `breaks` finds between the schema that the shape `name`'s type derives and that schema with one change, or `None` for a name that is no shape.
pub fn shape_breaks(name: &str, change: impl FnOnce(&mut Value)) -> Option<Vec<String>> {
    let old = derived::schema(name)?;
    let mut new = old.clone();
    change(&mut new);
    Some(breaks(&old, &new))
}

/// A schema of the kernel's words changes only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types of an act, an entry, a receipt and a
/// field derive, each held by the crate's one compatibility test against
/// itself after one change: the act's `generation`, a number of 64 bits as a
/// string, made a JSON integer; the entry gains a required field `chain`; the
/// receipt's sum of decisions loses `folded`; the field's sum of types, open on
/// the wire, gains `date`.
///
/// Expected behavior:
/// - the act breaks once, at `generation`, whose `type` changed from `"string"`
///   to `"integer"`;
/// - the entry breaks once, as `chain` is made required;
/// - the receipt breaks once, at `wake.decision`, as `folded` is taken out of
///   the sum;
/// - the field does not break.
#[test]
fn a_schema_of_the_kernel_s_words_changes_only_as_an_older_client_reads() {
    assert_eq!(
        shape_breaks("act", |schema| {
            schema["properties"]["generation"]["type"] = json!("integer");
        }),
        Some(vec![
            "the shape.generation: `type` changed from `\"string\"` to `\"integer\"`.".to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("entry", |schema| {
            schema["properties"]["chain"] = json!({ "type": "array" });
            schema["required"]
                .as_array_mut()
                .unwrap()
                .push(json!("chain"));
        }),
        Some(vec![
            "the shape: the field `chain` is made required, so a value that an older client holds without it is refused.".to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("receipt", |schema| {
            schema["$defs"]["WakeDecision"]["oneOf"]
                .as_array_mut()
                .unwrap()
                .remove(1);
        }),
        Some(vec![
            "the shape.wake.decision: the member `\"folded\"` is taken out of the sum.".to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("field", |schema| {
            let members = schema["$defs"]["FieldType"]["oneOf"]
                .as_array_mut()
                .unwrap();
            members.push(json!({ "type": "string", "const": "date" }));
        }),
        Some(Vec::new())
    );
}
