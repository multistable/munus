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

/// Returns the declared result of the leaf at `path` of the program's tree, for a test that reads
/// what it says.
#[cfg(test)]
pub(crate) fn result(path: &str) -> Value {
    let tree = crate::tree().unwrap();
    Value::Object(tree.command(path).unwrap().leaf().result.clone())
}

/// Returns the constants of the closed list at `at` in the declared result of the leaf `leaf`, in
/// order, for a test that holds its values; it panics where `at` holds no choice, or where a
/// constant has no text.
#[cfg(test)]
pub(crate) fn constants(leaf: &str, at: &str) -> Vec<String> {
    let result = result(leaf);
    let list = result
        .pointer(&format!("{at}/oneOf"))
        .and_then(Value::as_array);
    let list = list.unwrap_or_else(|| panic!("{leaf} at `{at}` is no choice"));
    for member in list.iter().filter(|member| member.get("const").is_some()) {
        assert!(
            member.get("description").and_then(Value::as_str).is_some(),
            "{leaf} at `{at}`: {member}"
        );
    }
    (list.iter())
        .filter_map(|member| member.get("const").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}
