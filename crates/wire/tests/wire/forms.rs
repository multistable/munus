// SPDX-License-Identifier: Apache-2.0
//! The forms of what an act states that the plane reads, `ACT_FORMS`, the text of `fixtures/act/forms.json`, which every language reads: for each act, its form in words, examples of it, and examples of forms the plane does not read, each with `because`.
//!
//! Every example, of a form the plane reads or not, is an act that this crate
//! reads, since the wire carries any `declared`: which form the plane reads is
//! its own, and the description of `declared` says it.

use munus_wire::{ACT_FORMS, Act, Digest, Natural, Open, Plan};
use serde::Deserialize;
use serde_json::Value;

/// The form of one act's `declared`: its word, the form in words, its examples, and those of forms the plane does not read.
#[derive(Deserialize)]
struct ActForm {
    act: String,
    form: String,
    valid: Vec<String>,
    invalid: Vec<Unread>,
}

/// An example of a form the plane does not read, and why.
#[derive(Deserialize)]
struct Unread {
    example: String,
    because: String,
}

/// Returns the word of the act `line` carries, where it is read and written back byte for byte.
fn word(line: &str) -> Option<String> {
    let act: Act = serde_json::from_str(line).ok()?;
    let written = serde_json::to_string(&act).ok()?;
    match (written == line, &act.act) {
        (true, Open::Known(word)) => serde_json::to_value(word).ok()?.as_str().map(str::to_owned),
        (true, Open::Unknown(_)) | (false, _) => None,
    }
}

/// Says whether `declared`, of an act of the word `word`, is in the forms every act shares: its
/// values, each a text, then its pairs, each a name and its value, in the order of the names and
/// each name once; a fact named by its kind and its id, as a text; a time as a whole number in a
/// string. A `send` may state first, in place of its seat, the list of a selection's seats, each a
/// text.
fn in_the_shared_forms(word: &str, declared: &[Value]) -> bool {
    let declared = match declared {
        [Value::Array(seats), rest @ ..]
            if word == "send" && seats.iter().all(Value::is_string) =>
        {
            rest
        }
        _ => declared,
    };
    let first_pair = (declared.iter())
        .position(Value::is_array)
        .unwrap_or(declared.len());
    let (values, pairs) = declared.split_at(first_pair);
    let named: Option<Vec<&str>> = pairs.iter().map(|pair| held(word, pair)).collect();
    values.iter().all(Value::is_string)
        && named.is_some_and(|names| names.is_sorted_by(|before, after| before < after))
}

/// Returns the name of `pair`, stated by an act of the word `word`, where it is a list of a name and
/// a value in its name's form: a fact's id, under `task` or `hold`, a text; the pair of a fact's
/// kind and its id, two texts, under `about` or `parent`; a time, under `deadline`, `expires` or
/// `reply_by`, a whole number in a string; a plan's digest under an `apply`'s `plan`; and `true`
/// under `joins` and any other `plan`.
fn held<'p>(word: &str, pair: &'p Value) -> Option<&'p str> {
    let [Value::String(name), value] = pair.as_array()?.as_slice() else {
        return None;
    };
    let in_form = match name.as_str() {
        "task" | "hold" => value.is_string(),
        "about" | "parent" => matches!(
            value.as_array().map(Vec::as_slice),
            Some([Value::String(_), Value::String(_)])
        ),
        "plan" if word == "apply" => value
            .as_str()
            .is_some_and(|digest| Digest::<Plan>::new(digest).is_ok()),
        "joins" | "plan" => *value == Value::Bool(true),
        "deadline" | "expires" | "reply_by" => {
            serde_json::from_value::<Natural>(value.clone()).is_ok()
        }
        _ => true,
    };
    in_form.then_some(name.as_str())
}

/// Every example of an act's form, read or not by the plane, is an act the wire reads and writes
/// back byte for byte, of the act it is a form of.
///
/// Scenario: the forms that every language reads, one for each act the plane reads from the wire
/// (§7), each with its form in words, examples of it, and examples of forms the plane does not
/// read, each with `because`.
///
/// Expected behavior:
/// - the forms are of eleven acts, in order: `rule`, `take`, `send`, `apply`, `answer`, `attend`,
///   `cancel`, `release`, `report`, `refuse` and `assign`;
/// - each states its form in words, and has an example of it and one of a form the plane does not
///   read;
/// - every example is read, and written back by the JSON library byte for byte, as an act of the
///   word its form is of;
/// - each `because` ends with a full stop.
#[test]
fn every_example_of_an_act_s_form_is_an_act_the_wire_reads_and_writes_back() {
    let forms: Vec<ActForm> = serde_json::from_str(ACT_FORMS).unwrap();

    let acts: Vec<&str> = forms.iter().map(|form| form.act.as_str()).collect();
    assert_eq!(
        acts,
        [
            "rule", "take", "send", "apply", "answer", "attend", "cancel", "release", "report",
            "refuse", "assign"
        ]
    );
    for form in &forms {
        assert!(
            !form.form.is_empty() && !form.valid.is_empty() && !form.invalid.is_empty(),
            "{}",
            form.act
        );
        let examples = (form.valid.iter()).chain(form.invalid.iter().map(|unread| &unread.example));
        for example in examples {
            assert_eq!(
                word(example).as_deref(),
                Some(form.act.as_str()),
                "{example}"
            );
        }
        for unread in &form.invalid {
            assert!(unread.because.ends_with('.'), "{}", unread.example);
        }
    }
}

/// Every example of a form the plane reads states its values, then its pairs in the order of their
/// names, a fact as its kind and its id, and a time as a whole number in a string.
///
/// Scenario: each example of a form the plane reads, of the eleven acts of the forms that every
/// language reads (§1.1).
///
/// Expected behavior:
/// - each states each value, a text, before its pairs, and a `send` may state first, in place of
///   its seat, the list of a selection's seats, each a text;
/// - each pair is a list of a name and its value, the names in their order, each once;
/// - the value of a pair `task` or `hold`, a fact named by its kind, is its id as a text;
/// - the value of a pair `deadline`, `expires` or `reply_by`, a time, is a whole number written as
///   a string;
/// - the value of the pair `about` or `parent` is a fact's kind and its id; of `joins`, `true`; and
///   of `plan`, a plan's digest for an `apply`, and `true` for a `send`.
#[test]
fn every_example_of_a_form_the_plane_reads_states_its_values_then_its_pairs_by_name() {
    let forms: Vec<ActForm> = serde_json::from_str(ACT_FORMS).unwrap();
    for form in forms {
        for example in &form.valid {
            let act: Act = serde_json::from_str(example).unwrap();
            assert!(in_the_shared_forms(&form.act, &act.declared), "{example}");
        }
    }
}

/// Each act that names a task, and never a hold, has an example that names a hold in its place.
///
/// Scenario: the forms that every language reads. A `take`, an `answer`, a `cancel`, a `report`, a
/// `refuse` and an `assign` each name a task as the pair `task`; a `release` names a task or a hold.
///
/// Expected behavior:
/// - the acts whose examples name a task and never a hold are those six;
/// - each has an example of a form the plane does not read whose pair `hold` is there and whose
///   pair `task` is not.
#[test]
fn each_act_that_names_a_task_alone_has_an_example_that_names_a_hold_in_its_place() {
    let forms: Vec<ActForm> = serde_json::from_str(ACT_FORMS).unwrap();
    let mut of_a_task = Vec::new();

    for form in &forms {
        let names = |line: &str, kind: &str| {
            let act: Act = serde_json::from_str(line).unwrap();
            act.declared
                .iter()
                .filter_map(|pair| held(&form.act, pair))
                .any(|name| name == kind)
        };
        let valid = |kind: &str| form.valid.iter().any(|line| names(line, kind));
        if valid("task") && !valid("hold") {
            of_a_task.push(form.act.as_str());
            let swapped = (form.invalid.iter())
                .any(|unread| names(&unread.example, "hold") && !names(&unread.example, "task"));
            assert!(swapped, "{}", form.act);
        }
    }
    assert_eq!(
        of_a_task,
        ["take", "answer", "cancel", "report", "refuse", "assign"]
    );
}

/// The act's published schema names each line of §6.7 that an owner sets, the wire's one list,
/// and no line that no owner sets yet.
///
/// Scenario: the description of an act's `declared` in `ACT_SCHEMA`, and `LINES` and
/// `UNENFORCED_LINES`.
///
/// Expected behavior:
/// - the description lists, in backticks, each line of `LINES`, in its order, as `or` ends the
///   list;
/// - it names no line of `UNENFORCED_LINES`.
#[test]
fn the_act_s_schema_names_the_lines_an_owner_sets_and_none_else() {
    let schema: Value = serde_json::from_str(munus_wire::ACT_SCHEMA).unwrap();
    let described = schema["properties"]["declared"]["description"]
        .as_str()
        .unwrap();
    let names: Vec<String> = munus_wire::LINES
        .iter()
        .map(|(line, _)| format!("`{line}`"))
        .collect();
    let (last, before) = names.split_last().unwrap();
    let listed = format!("{} or {last}", before.join(", "));
    assert!(described.contains(&listed), "{described}");
    for line in munus_wire::UNENFORCED_LINES {
        assert!(!described.contains(&format!("`{line}`")), "{line}");
    }
}
