// SPDX-License-Identifier: Apache-2.0
//! The lines of §6.7 the settings set, `charter.limits`: a table from a line's name to its value,
//! held to the wire's one list of the lines an owner sets and the form of each one's value
//! (`wire::LINES`), so that `munus config check` refuses what the start would: a name that is no
//! such line, with the nearest names, a line that nothing enforces yet, and a value of no form,
//! or of another form than its line's. A count may be written as an integer, and is held as its
//! text.

use serde_json::{Map, Value, json};
use wire::{
    LARGEST, LINE_DEFAULTS, LINES, LineForm, LineValue, UNENFORCED, UNENFORCED_LINES, line_form,
};

use crate::nearest::nearest;

/// Returns the value of a line as the settings hold it, a text, where `value` writes one in the
/// form of the line `name`, as [`refusal`] says where it does not.
fn held(name: &str, value: &Value) -> Option<String> {
    let form = line_form(name)?;
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Number(number) if form == LineForm::Count => number.as_u64()?.to_string(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            return None;
        }
    };
    (LineValue::read(&text)?.form() == form).then_some(text)
}

/// Returns `value` where it is a value of `charter.limits`, each line's value as its text: a
/// table of lines an owner sets, each at a value in its form.
pub(super) fn listed(value: &Value) -> Option<Value> {
    let table = value.as_object()?;
    let lines = (table.iter())
        .map(|(name, value)| Some((name.clone(), Value::from(held(name, value)?))))
        .collect::<Option<Map<String, Value>>>()?;
    Some(Value::Object(lines))
}

/// Returns what is wrong with `value`, as a value of `charter.limits`, in the words of a change,
/// where one line is named wrongly or valued so: the first in the order of the names.
#[must_use]
pub(super) fn refusal(value: &Value) -> Option<String> {
    let table = value.as_object()?;
    table.iter().find_map(|(name, value)| {
        if UNENFORCED_LINES.contains(&name.as_str()) {
            return Some(format!(
                "Remove `{name}` from `charter.limits`: it is {UNENFORCED}."
            ));
        }
        let Some(form) = line_form(name) else {
            let near = nearest(name, LINES.iter().map(|(line, _)| *line));
            return Some(if near.is_empty() {
                format!("Remove `{name}` from `charter.limits`: it is no line of §6.7 that an owner sets, which are {}.", names())
            } else {
                format!(
                    "Name a line of §6.7 in place of `{name}` in `charter.limits`; the nearest are `{}`.",
                    near.join("`, `")
                )
            });
        };
        held(name, value)
            .is_none()
            .then(|| format!("Give `{name}` of `charter.limits` {}.", form.words()))
    })
}

/// Returns each line an owner sets, each in backticks.
fn names() -> String {
    (LINES.iter())
        .map(|(line, _)| format!("`{line}`"))
        .collect::<Vec<String>>()
        .join(", ")
}

/// Returns what `charter.limits` takes, as a refusal's change says it.
pub(super) fn takes() -> String {
    let lines: Vec<String> = (LINES.iter().zip(LINE_DEFAULTS))
        .map(|((line, form), (_, default))| match (*line, default) {
            ("selections", Some(default)) => format!(
                "`{line}`, {}, by default `{default}`, which no send meets yet, since none names a selection",
                form.words()
            ),
            (_, Some(default)) => format!("`{line}`, {}, by default `{default}`", form.words()),
            (_, None) => format!("`{line}`, {}", form.words()),
        })
        .collect();
    format!(
        "a table from a line of §6.7 to its value: {}; each number in at most nine digits, with no `0` before another, a length and a window a number of `s`, `m`, `h` or `d`, at least one",
        lines.join("; ")
    )
}

/// Returns the schema of `charter.limits`: each line an owner sets, at a value in its form.
pub(super) fn schema() -> Value {
    let properties: Map<String, Value> = (LINES.iter())
        .map(|(line, form)| {
            let text =
                json!({ "type": "string", "pattern": form.pattern(), "description": form.words() });
            let value = if *form == LineForm::Count {
                json!({ "anyOf": [text, { "type": "integer", "minimum": 0, "maximum": LARGEST }] })
            } else {
                text
            };
            ((*line).to_owned(), value)
        })
        .collect();
    json!({
        "type": "object",
        "properties": properties,
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{listed, refusal};

    /// A table of lines an owner sets, each in its form, is held, each value as its text.
    ///
    /// Scenario: a table of a count as an integer and as a text, a count in a window, a length
    /// and a share.
    ///
    /// Expected behavior:
    /// - the table is held, the integer as its text, each other value as it is written;
    /// - nothing is wrong with it.
    #[test]
    fn a_table_of_lines_in_their_forms_is_held_each_value_as_its_text() {
        let given = json!({ "hops": 6, "gated": "200", "limit for a pair": "200/24h", "fold": "5m", "share": "1/3" });
        let held = json!({ "hops": "6", "gated": "200", "limit for a pair": "200/24h", "fold": "5m", "share": "1/3" });
        assert_eq!(listed(&given), Some(held));
        assert_eq!(refusal(&given), None);
    }

    /// A misspelt name is refused with the nearest names, a line nothing enforces yet in those
    /// words, and a value of another form than its line's with the line's form.
    ///
    /// Scenario: `limit per pair`; `turns`; `limit for a pair` at `100`, a count; `rate` at the
    /// integer 60; and `share` at `3/2`.
    ///
    /// Expected behavior:
    /// - none is held;
    /// - the misspelt name is refused with the nearest, `limit for a pair`;
    /// - `turns` is refused as a line nothing enforces yet;
    /// - each value of another form is refused with its line's form, an integer being a count
    ///   alone.
    #[test]
    fn a_misspelt_name_an_unenforced_line_and_a_wrong_form_are_refused() {
        for (given, words) in [
            (
                json!({ "limit per pair": "100/24h" }),
                "the nearest are `limit for a pair`",
            ),
            (json!({ "turns": "2h" }), "a line that nothing enforces yet"),
            (
                json!({ "limit for a pair": "100" }),
                "a count in a window, as `20/24h`",
            ),
            (
                json!({ "rate": 60 }),
                "Give `rate` of `charter.limits` a count in a window",
            ),
            (json!({ "share": "3/2" }), "a share, as `1/2`"),
        ] {
            assert_eq!(listed(&given), None, "{given}");
            let change = refusal(&given).unwrap_or_default();
            assert!(change.contains(words), "{change}");
        }
    }
}
