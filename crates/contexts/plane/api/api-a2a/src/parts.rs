// SPDX-License-Identifier: Apache-2.0
//! What a message says, as A2A's parts (A2A 1.0, §4.1.6), both ways. munus carries any value of
//! JSON and interprets none, so each kind of value has one form here: a text is one part of text;
//! an object of the key `parts`, a list of A2A's own parts, and beside it, where the message gave
//! them, `referenceTaskIds`, `metadata` and `extensions`, is those parts and those three; and any
//! other value is one part of data. What a client sends is kept in the same forms ([`content`]):
//! one part of text alone, with nothing beside it, as its text; any other, as its parts and what
//! was beside them.

use std::collections::HashMap;

use a2a::Part;
use serde_json::{Map, Value};
use wire::{Content, Reason};

use crate::refused::Refused;

/// The key of a content's parts, as A2A's own.
const PARTS: &str = "parts";

/// The key of a content's references, the tasks its message refers to (§4.1.4).
const REFERENCES: &str = "referenceTaskIds";

/// The key of a message's own metadata (§4.1.4).
const METADATA: &str = "metadata";

/// The key of the extensions a message names (§4.1.4).
const EXTENSIONS: &str = "extensions";

/// The keys of a part's content, of which a part holds one (§4.1.6).
const CONTENTS: [&str; 4] = ["text", "raw", "url", "data"];

/// What a message says, as A2A writes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Said {
    /// Its parts, one at least.
    pub(crate) parts: Vec<Part>,
    /// The tasks it refers to, where it names any.
    pub(crate) references: Option<Vec<String>>,
    /// Its own metadata, where it gave any.
    pub(crate) metadata: Option<HashMap<String, Value>>,
    /// The extensions it names, where it named any.
    pub(crate) extensions: Option<Vec<String>>,
}

/// Returns the parts of `content`, what a message says; one of an empty text where it says nothing,
/// since A2A's messages and artifacts hold one part at least.
pub(crate) fn parts(content: Option<&Content>) -> Vec<Part> {
    said(content).parts
}

/// Returns what `content` says, as A2A writes a message: its parts, and the tasks it refers to.
pub(crate) fn said(content: Option<&Content>) -> Said {
    let Some(value) = content.map(Content::value) else {
        return Said::of(vec![Part::text("")]);
    };
    if let Value::String(text) = value {
        return Said::of(vec![Part::text(text.as_str())]);
    }
    own(value).unwrap_or_else(|| Said::of(vec![Part::data(value.clone())]))
}

impl Said {
    /// Returns what says `parts` and refers to nothing.
    fn of(parts: Vec<Part>) -> Self {
        Self {
            parts,
            references: None,
            metadata: None,
            extensions: None,
        }
    }
}

/// Returns what `value` says, where it is A2A's own: an object of `parts`, a list of one or more,
/// each of which A2A's types read and write back as the same value, and beside it, each where it is
/// given, `referenceTaskIds` and `extensions`, lists of texts, and `metadata`, an object. A part
/// they would change, such as one of two contents, of which they keep one, is no part here: the
/// whole value is then given as data, and nothing said is lost.
fn own(value: &Value) -> Option<Said> {
    let object = value.as_object()?;
    let listed = |key: &str| match object.get(key) {
        None => Some(None),
        Some(listed) => texts(listed).map(Some),
    };
    let (references, extensions) = (listed(REFERENCES)?, listed(EXTENSIONS)?);
    let metadata = match object.get(METADATA) {
        None => None,
        Some(Value::Object(metadata)) => Some(metadata.clone().into_iter().collect()),
        Some(_) => return None,
    };
    let beside = [
        references.is_some(),
        metadata.is_some(),
        extensions.is_some(),
    ];
    if object.len() != 1 + beside.into_iter().filter(|given| *given).count() {
        return None;
    }
    let listed = (object.get(PARTS)?.as_array()).filter(|listed| !listed.is_empty())?;
    let parts = (listed.iter())
        .map(|value| {
            let part: Part = serde_json::from_value(value.clone()).ok()?;
            (serde_json::to_value(&part).ok()? == *value).then_some(part)
        })
        .collect::<Option<Vec<Part>>>()?;
    Some(Said {
        parts,
        references,
        metadata,
        extensions,
    })
}

/// Returns the stored object `content` is, where it is A2A's own form: its `parts` and what is
/// beside them, as the message sent them, in the order it sent each key.
pub(crate) fn stored(content: Option<&Content>) -> Option<&Map<String, Value>> {
    let value = content?.value();
    own(value).and(value.as_object())
}

/// Puts on `written`, a message or an artifact as A2A's types wrote it, the `parts` and the
/// `metadata` of `stored`, the object it was kept as, where it holds them: A2A's types hold a
/// metadata as a map of no order, so that what they write of one changes its order from one write
/// to the next; what was kept is in the order the sender gave it, and the types read it as the same.
pub(crate) fn in_order(written: &mut Value, stored: &Map<String, Value>) {
    let Some(written) = written.as_object_mut() else {
        return;
    };
    for key in [PARTS, METADATA] {
        if let (Some(kept), Some(slot)) = (stored.get(key), written.get_mut(key)) {
            slot.clone_from(kept);
        }
    }
}

/// Returns the texts `listed` is, where it is a list of texts.
fn texts(listed: &Value) -> Option<Vec<String>> {
    (listed.as_array()?.iter())
        .map(|text| text.as_str().map(str::to_owned))
        .collect()
}

/// Returns what `message`, a message a client sent, says, as munus keeps it, and each media type
/// its parts name, in their order: its one part of text, where that is all it holds, as its text;
/// else an object of its parts and, where it names any, its references, which [`said`] gives back
/// as they came. A part is read before A2A's types read it, since they keep one content of a part
/// that has two and drop the other in silence, and read bytes that are no base64 of RFC 4648's
/// own alphabet, padded, as other bytes. What it says is then read as the wire's reader reads a
/// content ([`Content::read`]), as munus's HTTP API reads it before the machine does.
///
/// # Errors
///
/// [`Refused::InvalidParameters`] where it holds no part, a part holds no content or two, a text
/// that is no string, bytes that are no padded base64, or anything A2A's types would write back
/// otherwise, or its references are no list of texts; [`Refused::Munus`], `malformed`, with what
/// the reader says, where what it says holds a whole number of 64 bits past ±9007199254740991.
pub(crate) fn content(message: &Map<String, Value>) -> Result<(Content, Vec<String>), Refused> {
    let invalid =
        |field: &'static str, why: &str| Refused::InvalidParameters(field, why.to_owned());
    let listed = (message.get(PARTS).and_then(Value::as_array))
        .filter(|listed| !listed.is_empty())
        .ok_or_else(|| invalid("message.parts", "it is a list of one part or more"))?;
    let mut media = Vec::new();
    for part in listed {
        let object = part
            .as_object()
            .ok_or_else(|| invalid("message.parts", "each part is an object"))?;
        let held: Vec<&str> = CONTENTS
            .into_iter()
            .filter(|key| object.contains_key(*key))
            .collect();
        if held.len() != 1 {
            let why = "a part holds one of `text`, `raw`, `url` and `data`, and no other";
            return Err(invalid("message.parts", why));
        }
        if object.get("text").is_some_and(|text| !text.is_string()) {
            return Err(invalid("message.parts", "a part's `text` is a string"));
        }
        if object
            .get("raw")
            .is_some_and(|raw| !raw.as_str().is_some_and(padded))
        {
            let why = "a part's `raw` is base64 in RFC 4648's own alphabet, padded with `=`";
            return Err(invalid("message.parts", why));
        }
        let read: Option<Part> = serde_json::from_value(part.clone()).ok();
        if read
            .and_then(|read| serde_json::to_value(read).ok())
            .as_ref()
            != Some(part)
        {
            let why = "A2A's types would read a part otherwise: give each of its fields as A2A 1.0 names it, and no other";
            return Err(invalid("message.parts", why));
        }
        if let Some(named) = object.get("mediaType").and_then(Value::as_str) {
            media.push(named.to_owned());
        }
    }
    let mut beside = beside(message)?;
    let text = match listed.as_slice() {
        [only] if beside.is_empty() => (only.as_object())
            .filter(|only| only.len() == 1)
            .and_then(|only| only.get("text")),
        _ => None,
    };
    let value = text.cloned().unwrap_or_else(|| {
        beside.insert(PARTS.to_owned(), Value::Array(listed.clone()));
        Value::Object(beside)
    });
    let content =
        Content::read(value).map_err(|said| Refused::Munus(Reason::Malformed, Some(said)))?;
    Ok((content, media))
}

/// Returns what `message` gives beside its parts that munus keeps, by key: its references, the
/// extensions it names, and its own metadata, each where it gives it.
///
/// # Errors
///
/// [`Refused::InvalidParameters`] where its references or its extensions are no list of texts, or
/// its metadata no object.
fn beside(message: &Map<String, Value>) -> Result<Map<String, Value>, Refused> {
    let invalid =
        |field: &'static str, why: &str| Refused::InvalidParameters(field, why.to_owned());
    let mut beside = Map::new();
    let lists = [
        (
            REFERENCES,
            "message.referenceTaskIds",
            "it is a list of tasks' ids, each a text",
        ),
        (
            EXTENSIONS,
            "message.extensions",
            "it is a list of extensions' URIs, each a text",
        ),
    ];
    for (key, field, why) in lists {
        match message.get(key) {
            None | Some(Value::Null) => {}
            Some(listed) if texts(listed).is_some() => {
                beside.insert(key.to_owned(), listed.clone());
            }
            Some(_) => return Err(invalid(field, why)),
        }
    }
    match message.get(METADATA) {
        None | Some(Value::Null) => {}
        Some(metadata @ Value::Object(_)) => {
            beside.insert(METADATA.to_owned(), metadata.clone());
        }
        Some(_) => return Err(invalid("message.metadata", "it is an object")),
    }
    Ok(beside)
}

/// Returns whether `raw` is base64 in RFC 4648's own alphabet (§4), padded with `=` to a whole
/// number of four characters.
fn padded(raw: &str) -> bool {
    let body = raw.trim_end_matches('=');
    raw.len().is_multiple_of(4)
        && raw.len() - body.len() <= 2
        && body
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/')
}

/// Returns whether `media`, a part's media type, is one of `accepts`, an agent's card's: as it is,
/// as its type with any subtype, `<type>/*`, or as any, `*/*`, its parameters cut and its case
/// folded on both sides, as A2A's conformance kit matches one.
pub(crate) fn accepted(media: &str, accepts: &[String]) -> bool {
    let bare = |media: &str| {
        media
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
    };
    let media = bare(media);
    let kind = media.split('/').next().unwrap_or_default();
    let matching = [media.clone(), format!("{kind}/*"), "*/*".to_owned()];
    accepts
        .iter()
        .any(|accepted| matching.contains(&bare(accepted)))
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
