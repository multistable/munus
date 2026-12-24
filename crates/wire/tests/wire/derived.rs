// SPDX-License-Identifier: Apache-2.0
//! Each published shape, by its name, with the JSON Schema derived from its type; and the registry, as data.
//!
//! The example `schemas` includes this file too, so that the tests and the
//! command that rewrites the committed files derive them in one way.

use munus_wire::{
    Act, Advance, Advanced, Bell, Call, Called, Code, CodeEntry, Description, Entry, Field, Health,
    Output, Problem, Read, Reason, ReasonEntry, Receipt, Retry, Rung, Seen, Signal, Signalled,
    Waited,
};
use schemars::generate::SchemaSettings;
use schemars::transform::transform_subschemas;
use schemars::{JsonSchema, Schema};
use serde_json::{Value, json};

/// The published shapes, each by its name and the major version of its committed file, `schemas/<name>.v<major>.json`: 1, but for a shape that a decided break raised.
pub const NAMES: [(&str, u32); 20] = [
    ("output", 1),
    ("description", 1),
    ("act", 2),
    ("entry", 2),
    ("receipt", 1),
    ("field", 1),
    ("problem", 1),
    ("signal", 1),
    ("signalled", 1),
    ("read", 1),
    ("seen", 1),
    ("waited", 1),
    ("advance", 1),
    ("advanced", 1),
    ("bell", 1),
    ("rung", 1),
    ("call", 1),
    ("called", 1),
    ("retry", 1),
    ("health", 1),
];

/// Returns the name of the committed file of the shape `name` at its major version `major`.
pub fn file(name: &str, major: u32) -> String {
    format!("{name}.v{major}.json")
}

/// Returns the schema derived from the type of the shape named `name`, or
/// `None` for a name that is not among [`NAMES`].
pub fn schema(name: &str) -> Option<Value> {
    match name {
        "output" => Some(derive::<Output>()),
        "description" => Some(derive::<Description>()),
        "act" => Some(derive::<Act>()),
        "entry" => Some(derive::<Entry>()),
        "receipt" => Some(derive::<Receipt>()),
        "field" => Some(derive::<Field>()),
        "problem" => Some(derive::<Problem>()),
        "signal" => Some(derive::<Signal>()),
        "signalled" => Some(derive::<Signalled>()),
        "read" => Some(derive::<Read>()),
        "seen" => Some(derive::<Seen>()),
        "waited" => Some(derive::<Waited>()),
        "advance" => Some(derive::<Advance>()),
        "advanced" => Some(derive::<Advanced>()),
        "bell" => Some(derive::<Bell>()),
        "rung" => Some(derive::<Rung>()),
        "call" => Some(derive::<Call>()),
        "called" => Some(derive::<Called>()),
        "retry" => Some(derive::<Retry>()),
        "health" => Some(derive::<Health>()),
        _ => None,
    }
}

/// Returns the registry as data: every code with its exit class, and every
/// reason with its code, texts and the keys of its details, in the shapes that
/// `describe` gives them.
pub fn registry() -> Value {
    let codes: Vec<CodeEntry> = Code::ALL.into_iter().map(CodeEntry::from).collect();
    let reasons: Vec<ReasonEntry> = Reason::ALL.iter().copied().map(ReasonEntry::from).collect();
    json!({ "codes": codes, "reasons": reasons })
}

/// Returns the text of a committed file: indented by two spaces, with a
/// newline at the end.
pub fn text(value: &Value) -> Result<String, serde_json::Error> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    Ok(text)
}

/// Returns the schema of `T` under the 2020-12 draft, each description cut to its first paragraph.
fn derive<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .with_transform(first_paragraph)
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// Cuts the description of `schema` and of each schema inside it to its first
/// paragraph, on one line: the rest of a type's documentation is its Rust
/// examples, which a reader of the schema in another language does not run.
fn first_paragraph(schema: &mut Schema) {
    if let Some(Value::String(description)) = schema.get_mut("description") {
        let first = description
            .split_once("\n\n")
            .map_or(description.as_str(), |(first, _)| first);
        *description = first.replace('\n', " ");
    }
    transform_subschemas(&mut first_paragraph, schema);
}
