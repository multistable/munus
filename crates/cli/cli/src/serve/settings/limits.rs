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

/// What each line of [`LINES`] bounds, in its order, in the words of §6.7's table: the text each
/// line's value gives in a result's schema, before its form and its default, which the wire alone
/// gives ([`LINE_DEFAULTS`]), so that no text writes a default a second time.
const BOUNDS: &[(&str, &str)] = &[
    (
        "hops",
        "How deep a chain of sends may go, by the parent of each send: a task's depth is its parent's and one more, and a send whose task would be deeper than the line is refused",
    ),
    (
        "repeats",
        "The window within which a message is refused that says the same about the same thing as one sent from the same seat to the same address, while that one is still unattended",
    ),
    (
        "rate",
        "The messages one principal says in the line's window, one of two lines on that count beside `burst`: each act that leaves a message but an `answer`, once for each party it reaches; past the line the act is refused",
    ),
    (
        "burst",
        "The messages one principal says in the line's window, one of two lines on that count beside `rate`: each act that leaves a message but an `answer`, once for each party it reaches; past the line the act is refused",
    ),
    (
        "limit for a pair",
        "The exchanges between two parties, the seat an act is made as and the party it is sent to, in either direction; an answer never counts, and past the line a send is refused",
    ),
    (
        "unattended",
        "How many tasks one address may have unattended, counting each task that a send opens there; past it, or a principal's share of it, a new task is `gated`",
    ),
    (
        "gated",
        "How many tasks one address may have gated, counting each task that a send opens there; past it, or a principal's share of it, the send is refused whole",
    ),
    (
        "share",
        "A principal's share of each cap of open tasks: the part of it that its sends may fill",
    ),
    (
        "selections",
        "How many seats one selection may name; past it the send is refused whole",
    ),
    (
        "wakes",
        "How often a sleeping agent is started, counted over the 24 hours before the decision",
    ),
    (
        "fold",
        "How close together arrivals fold into one wake: a wake asked less than the fold after one granted at that address is `folded` into it",
    ),
    (
        "wakes share",
        "A principal's share of the wakes, counted as its send was",
    ),
];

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
        .map(|((line, form), (_, default))| match default {
            Some(default) => format!("`{line}`, {}, by default `{default}`", form.words()),
            None => format!("`{line}`, {}", form.words()),
        })
        .collect();
    format!(
        "a table from a line of §6.7 to its value: {}; each number in at most nine digits, with no `0` before another, a length and a window a number of `s`, `m`, `h` or `d`, at least one",
        lines.join("; ")
    )
}

/// The one span of digits a text of [`BOUNDS`] holds: the time wakes are counted over, which is
/// §6.7's and no line's value.
#[cfg(test)]
const COUNTED_OVER: &str = "24 hours";

/// Returns the schema of `charter.limits`: each line an owner sets, at a value in its form, with
/// what the line bounds, then its form and its default.
pub(super) fn schema() -> Value {
    let properties: Map<String, Value> = (LINES.iter().zip(LINE_DEFAULTS))
        .map(|((line, form), (_, default))| {
            let bounds = BOUNDS.iter().find(|(name, _)| name == line);
            let value = match default {
                Some(default) => format!("{}, by default `{default}`", form.words()),
                None => form.words().to_owned(),
            };
            let about = match bounds {
                Some((_, bounds)) => format!("{bounds} (§6.7); its value is {value}."),
                None => value,
            };
            let text = json!({ "type": "string", "pattern": form.pattern(), "description": about });
            let value = if *form == LineForm::Count {
                json!({ "anyOf": [text, { "type": "integer", "minimum": 0, "maximum": LARGEST }], "description": about })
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

    use super::{BOUNDS, COUNTED_OVER, listed, refusal};

    /// Each line an owner sets says what it bounds: the table of what each bounds names the
    /// wire's lines, each once, in their order, and writes no number of its own, since a line's
    /// default is the wire's to give.
    ///
    /// Scenario: the table's names and texts, and the names of `munus_wire::LINES`.
    ///
    /// Expected behavior:
    /// - the two are the same names in the same order;
    /// - no text holds a digit, but `wakes`', in the time wakes are counted over.
    #[test]
    fn each_line_says_what_it_bounds_in_the_wire_s_order() {
        let bounds: Vec<&str> = BOUNDS.iter().map(|(name, _)| *name).collect();
        let lines: Vec<&str> = wire::LINES.iter().map(|(name, _)| *name).collect();

        assert_eq!(bounds, lines);
        for (name, text) in BOUNDS {
            let text = match *name {
                "wakes" => text.replace(COUNTED_OVER, ""),
                _ => (*text).to_owned(),
            };
            assert!(
                !text.chars().any(|one| one.is_ascii_digit()),
                "{name}: {text}"
            );
        }
    }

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
