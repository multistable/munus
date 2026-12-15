// SPDX-License-Identifier: Apache-2.0
//! What a message says, as A2A's parts (A2A 1.0, §4.1.6). munus carries any value of JSON and
//! interprets none, so each kind of value has one form here: a text is one part of text; an object
//! of the one key `parts`, a list of A2A's own parts, is those parts; and any other value is one
//! part of data.

use a2a::Part;
use serde_json::Value;
use wire::Content;

/// The one key of a content that is A2A's own parts.
const PARTS: &str = "parts";

/// Returns the parts of `content`, what a message says; one of an empty text where it says nothing,
/// since A2A's messages and artifacts hold one part at least.
pub(crate) fn parts(content: Option<&Content>) -> Vec<Part> {
    let Some(value) = content.map(Content::value) else {
        return vec![Part::text("")];
    };
    if let Value::String(text) = value {
        return vec![Part::text(text.as_str())];
    }
    own(value).unwrap_or_else(|| vec![Part::data(value.clone())])
}

/// Returns the parts that `value` is, where it is A2A's own: an object of `parts` alone, a list of
/// one or more, each of which A2A's types read and write back as the same value. A part they would
/// change, such as one of two contents, of which they keep one, is no part here: the whole value is
/// then given as data, and nothing said is lost.
fn own(value: &Value) -> Option<Vec<Part>> {
    let object = value.as_object().filter(|object| object.len() == 1)?;
    let listed = (object.get(PARTS)?.as_array()).filter(|listed| !listed.is_empty())?;
    (listed.iter())
        .map(|value| {
            let part: Part = serde_json::from_value(value.clone()).ok()?;
            (serde_json::to_value(&part).ok()? == *value).then_some(part)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use wire::Content;

    use super::parts;

    /// Returns the parts of `value`, as A2A writes them.
    fn written(value: &Value) -> Value {
        serde_json::to_value(parts(Some(&Content::new(value.clone())))).unwrap_or_default()
    }

    /// Each value a message may carry is said in parts, and none of it is lost.
    ///
    /// Scenario: a text, an empty one, and no content; A2A's own parts of each kind, with a file's
    /// name, a media type and metadata; then values that are none of A2A's own: a number, a list,
    /// `null`, an object, `parts` beside another key, an empty list of parts, a part of no content,
    /// one of two contents, one with a field A2A's parts do not have, and one whose bytes are no
    /// base64.
    ///
    /// Expected behavior:
    /// - a text is one part of text, and no content one of an empty text;
    /// - A2A's own parts come back as they were;
    /// - each other value is one part of data that holds it whole.
    #[test]
    fn a_content_becomes_parts_and_none_of_it_is_lost() {
        let own = json!([
            { "text": "Adds.", "mediaType": "text/plain" },
            { "raw": "aGk=", "filename": "hi.txt" },
            { "url": "https://files.example/a.png", "mediaType": "image/png" },
            { "data": { "sum": 4 }, "metadata": { "unit": "m" } }
        ]);
        let others = [
            json!(4),
            json!([1, 2]),
            Value::Null,
            json!({ "sum": 4 }),
            json!({ "parts": [{ "text": "a" }], "note": "b" }),
            json!({ "parts": [] }),
            json!({ "parts": [{ "filename": "a" }] }),
            json!({ "parts": [{ "text": "a", "url": "https://files.example/a" }] }),
            json!({ "parts": [{ "text": "a", "later": 1 }] }),
            json!({ "parts": [{ "raw": "a_-" }] }),
        ];

        assert_eq!(written(&json!("4")), json!([{ "text": "4" }]));
        assert_eq!(written(&json!("")), json!([{ "text": "" }]));
        let nothing = serde_json::to_value(parts(None)).unwrap_or_default();
        assert_eq!(nothing, json!([{ "text": "" }]));
        assert_eq!(written(&json!({ "parts": own })), own);
        for value in others {
            assert_eq!(written(&value), json!([{ "data": value }]), "{value}");
        }
    }
}
