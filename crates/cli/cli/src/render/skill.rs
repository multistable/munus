// SPDX-License-Identifier: Apache-2.0
//! The one result the rendering writes as it is kept: a skill's, from `describe skill <name>`.

use serde_json::Value;

/// Returns the text of the skill that `value`, the field `key` of an output's `fields`, gives:
/// where it is the result of `describe`, and that result a skill's.
pub(super) fn text<'v>(
    fields: &serde_json::Map<String, Value>,
    key: &str,
    value: &'v Value,
) -> Option<&'v str> {
    let describes = fields.get("command").and_then(Value::as_str) == Some("describe");
    (key == "result" && describes)
        .then(|| value.pointer("/skill/text").and_then(Value::as_str))
        .flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};
    use wire::{Outcome, Output, Text};

    use crate::Colour;
    use crate::render::render;

    /// A skill's result is written as its text is kept, after the output's head, and its
    /// controls are still escaped.
    ///
    /// Scenario: a success of `describe` with the key `skill`, whose result is a skill whose text
    /// holds a heading, a line that ends in a tab and a blank line between them, and which offers
    /// no next action; rendered without colour.
    ///
    /// Expected behavior:
    /// - the rendering is asserted whole: `ok: true`, the command and `args`, then the text line
    ///   for line, unindented, its tab escaped, then `next: none`.
    #[test]
    fn a_skill_s_result_is_written_as_its_text_is_kept() {
        let mut args = Map::new();
        args.insert("key".to_owned(), json!("skill"));
        let text = "# A skill\n\nRun it.\t\n";
        let result =
            json!({ "skill": { "name": "a-skill", "description": "Does.", "text": text } });
        let skill = Output::new(
            Text::new("describe").unwrap(),
            Outcome::Result { args, result },
            Vec::new(),
        )
        .unwrap();

        assert_eq!(
            render(&skill, Colour::Off).unwrap(),
            "ok: true\ncommand: describe\nargs:\n  key: skill\n# A skill\n\nRun it.\\u{9}\nnext: none\n"
        );
    }
}
