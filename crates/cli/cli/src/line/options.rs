// SPDX-License-Identifier: Apache-2.0
//! What a leaf declares of its arguments, and the checks the reader makes
//! against it, so that `missing_option` and `invalid_value` are made from the
//! declaration; a leaf's own code makes `invalid_value` only of values given
//! together that no keyword here declares, as `munus rule`'s `--eligible any`
//! beside a principal.
//!
//! An option is a `--name` of the leaf's template; it takes a value when the
//! template writes `<value>` after it in the same group (`--to <to>`,
//! `[--to <to>]`), and is a flag otherwise (`[--yes]`, `--yes [<words>]`). Its argument is
//! the property `name` of the leaf's `parameters`, a hyphen read as `_`. Every
//! other property is a positional argument, written `<name>`. Each argument
//! is checked against what its property declares of these: `type` (`string`,
//! `integer`, `boolean`), `enum`, `minLength`, `maxLength`, `minimum`,
//! `maximum`; and every name in `required` must be given. An option whose
//! property is of the type `array` is given once for each of its values, each
//! checked against the property's `items` by the keywords above; the list's own
//! `minItems`, `maxItems` and `uniqueItems` are not read, so a leaf declares
//! none. Any other option is given once.

use serde_json::{Map, Value};
use wire::Leaf;

use crate::bound::ARGUMENT;

/// An option that a leaf's template declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Declared {
    /// The option as it is written, such as `--copies`.
    pub(super) flag: String,
    /// The property of `parameters` that holds its argument.
    pub(super) property: String,
    /// Whether it takes a value, or is a flag.
    pub(super) takes: Takes,
}

/// Whether an option takes a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Takes {
    /// It is given alone, and its argument is `true`.
    Nothing,
    /// It is given with a value, as `--name value` or `--name=value`.
    Value,
}

/// Returns every option that `leaf`'s template declares, in its order.
pub(super) fn declared(leaf: &Leaf) -> Vec<Declared> {
    let tokens: Vec<String> = leaf
        .template
        .as_str()
        .split_whitespace()
        .map(|token| {
            token
                .trim_matches(|mark| mark == '[' || mark == ']')
                .to_owned()
        })
        .collect();
    let raw: Vec<&str> = leaf.template.as_str().split_whitespace().collect();
    tokens
        .iter()
        .zip(&raw)
        .zip(raw.iter().skip(1).map(Some).chain([None]))
        .filter(|((token, _), _)| token.starts_with("--") && token.len() > 2)
        .map(|((token, written), next)| Declared {
            flag: token.clone(),
            property: token.trim_start_matches('-').replace('-', "_"),
            takes: if !written.ends_with(']') && next.is_some_and(|next| next.starts_with('<')) {
                Takes::Value
            } else {
                Takes::Nothing
            },
        })
        .collect()
}

/// Returns the most characters a word of a line of `leaf` may hold: [`ARGUMENT`], or the
/// longest `maxLength` its parameters declare where that is more.
pub(super) fn widest(leaf: &Leaf) -> usize {
    properties(leaf)
        .into_iter()
        .flat_map(|properties| properties.values())
        .filter_map(|property| property.get("maxLength").and_then(Value::as_u64))
        .filter_map(|most| usize::try_from(most).ok())
        .fold(ARGUMENT, usize::max)
}

/// Returns how `property` is written in a refusal: as its option, or as `<property>`.
pub(super) fn spelt(leaf: &Leaf, property: &str) -> String {
    declared(leaf)
        .into_iter()
        .find(|option| option.property == property)
        .map_or_else(|| format!("<{property}>"), |option| option.flag)
}

/// Returns the declaration of `property` in `leaf`'s `parameters`.
fn schema<'l>(leaf: &'l Leaf, property: &str) -> Option<&'l Map<String, Value>> {
    properties(leaf)
        .and_then(|properties| properties.get(property))
        .and_then(Value::as_object)
}

/// Returns the declaration of each property in `leaf`'s `parameters`.
fn properties(leaf: &Leaf) -> Option<&Map<String, Value>> {
    let parameters = leaf.parameters.as_ref()?;
    parameters.get("properties").and_then(Value::as_object)
}

/// Returns whether `property` of `leaf` is a list, whose option is given once for each value.
pub(super) fn listed(leaf: &Leaf, property: &str) -> bool {
    kind(schema(leaf, property)) == Some("array")
}

/// Returns the type that `declared` names, where it names one.
fn kind(declared: Option<&Map<String, Value>>) -> Option<&str> {
    declared
        .and_then(|schema| schema.get("type"))
        .and_then(Value::as_str)
}

/// Returns what each value of a property declared `declared` meets: its `items` where it is a
/// list, and its own declaration otherwise.
fn each(declared: Option<&Map<String, Value>>) -> Option<&Map<String, Value>> {
    match kind(declared) {
        Some("array") => declared
            .and_then(|schema| schema.get("items"))
            .and_then(Value::as_object),
        _ => declared,
    }
}

/// Returns `given`, a value as the line wrote it, as the argument that `property` declares, or as
/// one of its values where it is a list.
///
/// # Errors
///
/// The sentence of what the property takes, when `given` is not of its type.
pub(super) fn typed(leaf: &Leaf, property: &str, given: &str) -> Result<Value, String> {
    let declared = each(schema(leaf, property));
    match declared
        .and_then(|schema| schema.get("type"))
        .and_then(Value::as_str)
    {
        Some("integer") => given
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| expected(declared)),
        Some(_) | None => Ok(Value::from(given)),
    }
}

/// What breaks a leaf's declaration in the arguments that a line gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Broken {
    /// The argument of the property is not what the property takes, which the sentence says.
    Value(String, String),
    /// The property is required, and no argument was given for it.
    Missing(String),
}

/// Returns the first argument of `args` that breaks what its property
/// declares, or else the first required property that has none.
pub(super) fn check(leaf: &Leaf, args: &Map<String, Value>) -> Option<Broken> {
    for (property, value) in args {
        let declared = schema(leaf, property);
        if !meets(declared, value) {
            return Some(Broken::Value(property.clone(), expected(declared)));
        }
    }
    let required = (leaf.parameters.as_ref())
        .and_then(|parameters| parameters.get("required"))
        .and_then(Value::as_array);
    required
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|property| !args.contains_key(*property))
        .map(|property| Broken::Missing(property.to_owned()))
}

/// Returns whether `value` meets `declared`, as far as the reader checks.
fn meets(declared: Option<&Map<String, Value>>, value: &Value) -> bool {
    let Some(declared) = declared else {
        return true;
    };
    if let (Some("array"), Value::Array(values)) = (kind(Some(declared)), value) {
        let items = each(Some(declared));
        return values.iter().all(|value| meets(items, value));
    }
    let number = |key: &str| declared.get(key).and_then(Value::as_i64);
    let size = |key: &str| declared.get(key).and_then(Value::as_u64);
    let in_enum = declared
        .get("enum")
        .and_then(Value::as_array)
        .is_none_or(|members| members.contains(value));
    let length = |text: &str| u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    let typed = match (declared.get("type").and_then(Value::as_str), value) {
        (Some("string") | None, Value::String(text)) => {
            size("minLength").is_none_or(|least| length(text) >= least)
                && size("maxLength").is_none_or(|most| length(text) <= most)
        }
        (Some("integer") | None, Value::Number(given)) => given.as_i64().is_some_and(|given| {
            number("minimum").is_none_or(|least| given >= least)
                && number("maximum").is_none_or(|most| given <= most)
        }),
        (Some("boolean"), Value::Bool(_)) => true,
        (Some("string" | "integer" | "boolean" | "array"), _) => false,
        (Some(_) | None, _) => true,
    };
    in_enum && typed
}

/// Returns the sentence of what `declared` takes, from its type, its range, its length or its members.
fn expected(declared: Option<&Map<String, Value>>) -> String {
    if kind(declared) == Some("array") {
        return format!(
            "{}, the option given once for each",
            expected(each(declared))
        );
    }
    let get = |key: &str| declared.and_then(|schema| schema.get(key));
    if let Some(members) = get("enum").and_then(Value::as_array) {
        let names: Vec<String> = members
            .iter()
            .map(|member| format!("`{}`", member.as_str().unwrap_or_default()))
            .collect();
        return format!("one of {}", names.join(", "));
    }
    let bound = |key: &str| get(key).map(Value::to_string);
    match get("type").and_then(Value::as_str) {
        Some("integer") => match (bound("minimum"), bound("maximum")) {
            (Some(least), Some(most)) => format!("a whole number from {least} to {most}"),
            (Some(least), None) => format!("a whole number of at least {least}"),
            (None, Some(most)) => format!("a whole number of at most {most}"),
            (None, None) => "a whole number".to_owned(),
        },
        Some("boolean") => "no value: the option is a flag".to_owned(),
        Some(_) | None => match (bound("minLength"), bound("maxLength")) {
            (Some(least), Some(most)) => format!("a text of {least} to {most} characters"),
            (None, Some(most)) => format!("a text of at most {most} characters"),
            (Some(least), None) => format!("a text of at least {least} characters"),
            (None, None) => "a text".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use wire::{Effect, Leaf, Path, Text};

    use super::super::tests::described;
    use super::{Broken, Declared, Takes, check, declared, listed, spelt, typed};

    /// Returns a leaf of `template`, whose `parameters` are `parameters`, described.
    fn leaf(template: &str, parameters: Value) -> Leaf {
        let text = |text: &str| Text::new(text).unwrap();
        let mut leaf = Leaf::new(
            Path::new("copy").unwrap(),
            text("Copies."),
            text(template),
            Effect::Act,
            std::num::NonZeroU32::MIN,
        );
        leaf.declare(described(parameters)).unwrap();
        leaf
    }

    /// Returns the arguments `args`, as an object.
    fn args(args: Value) -> Map<String, Value> {
        serde_json::from_value(args).unwrap()
    }

    /// A leaf's template declares each option, and whether it takes a value.
    ///
    /// Scenario: a leaf whose template is `munus copy <what> --copies <copies> [--dry-run]`:
    /// a positional argument, an option followed by its value in the same group, and an
    /// option alone in its brackets.
    ///
    /// Expected behavior:
    /// - the options declared are asserted whole, in the template's order: `--copies`, whose
    ///   property is `copies` and which takes a value, and `--dry-run`, whose property is
    ///   `dry_run` and which is a flag.
    #[test]
    fn the_template_declares_each_option_and_whether_it_takes_a_value() {
        let declared = declared(&leaf(
            "munus copy <what> --copies <copies> [--dry-run]",
            json!({}),
        ));
        assert_eq!(
            declared,
            [
                Declared {
                    flag: "--copies".to_owned(),
                    property: "copies".to_owned(),
                    takes: Takes::Value
                },
                Declared {
                    flag: "--dry-run".to_owned(),
                    property: "dry_run".to_owned(),
                    takes: Takes::Nothing
                },
            ]
        );
    }

    /// An argument is typed and checked against what its property declares.
    ///
    /// Scenario: a leaf of the template `munus copy <what> --copies <copies>`, whose
    /// `parameters` declare `what` a text of at most 3 characters and `copies` a required
    /// whole number from 1 to 10; values given for `copies` as the line writes them, and
    /// sets of arguments that keep, pass or leave out what is declared.
    ///
    /// Expected behavior:
    /// - `3` for `copies` is read as the number 3;
    /// - `three` for `copies` is not, and the sentence of what it takes is
    ///   `a whole number from 1 to 10`;
    /// - `copies` 3 and `what` `abc` break nothing;
    /// - `copies` 11 breaks `copies`, which takes `a whole number from 1 to 10`;
    /// - `what` `abcd` breaks `what`, which takes `a text of at most 3 characters`;
    /// - `what` alone leaves the required `copies` missing;
    /// - in a refusal `copies` is written as its option `--copies`, and `what` as `<what>`.
    #[test]
    fn an_argument_is_typed_and_checked_against_its_property() {
        let copy = leaf(
            "munus copy <what> --copies <copies>",
            json!({ "type": "object", "properties": {
                "what": { "type": "string", "maxLength": 3 },
                "copies": { "type": "integer", "minimum": 1, "maximum": 10 }
            }, "required": ["copies"] }),
        );
        assert_eq!(typed(&copy, "copies", "3"), Ok(json!(3)));
        assert_eq!(
            typed(&copy, "copies", "three"),
            Err("a whole number from 1 to 10".to_owned())
        );
        let broken =
            |property: &str, what: &str| Some(Broken::Value(property.to_owned(), what.to_owned()));
        assert_eq!(
            check(&copy, &args(json!({ "copies": 3, "what": "abc" }))),
            None
        );
        assert_eq!(
            check(&copy, &args(json!({ "copies": 11 }))),
            broken("copies", "a whole number from 1 to 10")
        );
        assert_eq!(
            check(&copy, &args(json!({ "copies": 1, "what": "abcd" }))),
            broken("what", "a text of at most 3 characters")
        );
        assert_eq!(
            check(&copy, &args(json!({ "what": "a" }))),
            Some(Broken::Missing("copies".to_owned()))
        );
        assert_eq!(
            (spelt(&copy, "copies"), spelt(&copy, "what")),
            ("--copies".to_owned(), "<what>".to_owned())
        );
    }

    /// A value is checked against the members of its property's `enum`, and those members
    /// are named in what it takes.
    ///
    /// Scenario: a leaf of the template `munus copy <key>`, whose `parameters` declare `key`
    /// as one of `leaf` and `word`; the arguments `key` `word`, and `key` `code`.
    ///
    /// Expected behavior:
    /// - `word` breaks nothing;
    /// - `code` breaks `key`, which takes `` one of `leaf`, `word` ``.
    #[test]
    fn a_member_of_an_enum_is_checked_and_named_in_what_it_takes() {
        let pick = leaf(
            "munus copy <key>",
            json!({ "properties": { "key": { "enum": ["leaf", "word"] } } }),
        );
        assert_eq!(check(&pick, &args(json!({ "key": "word" }))), None);
        let taken = Broken::Value("key".to_owned(), "one of `leaf`, `word`".to_owned());
        assert_eq!(check(&pick, &args(json!({ "key": "code" }))), Some(taken));
    }

    /// An option whose property is a list is given once for each value, each typed and checked
    /// against the list's `items`.
    ///
    /// Scenario: a leaf of the template `munus copy <what> [--to <to>]`, whose `parameters`
    /// declare `to` a list of texts of 1 to 3 characters and `what` a text; values given for
    /// `to` as the line writes them, and lists of them.
    ///
    /// Expected behavior:
    /// - `to` is a list, and `what` is not;
    /// - `ana` for `to` is read as the text `ana`, a value of the list;
    /// - `to` `["ana","bo"]` breaks nothing;
    /// - `to` `["ana","dora"]` breaks `to`, which takes `a text of 1 to 3 characters, the option
    ///   given once for each`, and so does `to` given as a text, not a list.
    #[test]
    fn a_list_s_option_is_given_once_for_each_value_each_checked_against_its_items() {
        let copy = leaf(
            "munus copy <what> [--to <to>]",
            json!({ "type": "object", "properties": {
                "what": { "type": "string" },
                "to": { "type": "array", "items": { "type": "string", "minLength": 1, "maxLength": 3 } }
            } }),
        );
        let broken = Some(Broken::Value(
            "to".to_owned(),
            "a text of 1 to 3 characters, the option given once for each".to_owned(),
        ));

        assert_eq!((listed(&copy, "to"), listed(&copy, "what")), (true, false));
        assert_eq!(typed(&copy, "to", "ana"), Ok(json!("ana")));
        assert_eq!(check(&copy, &args(json!({ "to": ["ana", "bo"] }))), None);
        assert_eq!(
            check(&copy, &args(json!({ "to": ["ana", "dora"] }))),
            broken
        );
        assert_eq!(check(&copy, &args(json!({ "to": "ana" }))), broken);
    }
}
