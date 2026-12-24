// SPDX-License-Identifier: Apache-2.0
//! What a schema says at each of its places: a text beside a shape ([`described`]), and a closed
//! list's words, each with its own ([`listed`]), so that `munus describe output <name>` answers
//! each name a result holds with the words the program already says it in; a key that restates a
//! setting takes the setting's own sentence (`crate::serve::settings::schema::restating`). It is
//! `describe`'s own, which each leaf calls to say what `describe output` tells of its result.

use serde_json::{Value, json};

/// A word of a closed list, with what it says there.
pub type Told = (&'static str, &'static str);

/// Returns `schema` with `text` as its description.
#[must_use]
pub fn described(mut schema: Value, text: &str) -> Value {
    if let Value::Object(fields) = &mut schema {
        fields.insert("description".to_owned(), Value::from(text));
    }
    schema
}

/// Returns the closed list of `words`, each a constant with its text, as JSON Schema writes a
/// choice of them.
#[must_use]
pub fn listed(words: &[Told]) -> Value {
    let members: Vec<Value> = (words.iter())
        .map(|(word, text)| json!({ "const": word, "description": text }))
        .collect();
    json!({ "type": "string", "oneOf": members })
}

/// Returns the words of `words`, in order.
#[must_use]
pub fn words(words: &[Told]) -> Vec<&'static str> {
    words.iter().map(|(word, _)| *word).collect()
}

#[cfg(test)]
pub(crate) mod tests;
