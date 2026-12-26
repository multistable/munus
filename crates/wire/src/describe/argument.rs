// SPDX-License-Identifier: Apache-2.0
//! An argument of a leaf: what the leaf's `parameters` declare of it, in the few members that a
//! caller needs to give it.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::SeqAccessDeserializer;
use serde::de::{Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::expect::{self, Kind, Plain};
use crate::{Error, Open, Text};

/// An argument of a leaf: its name, what it means, whether a call must give it, what it takes and its default.
///
/// It is made from the leaf's `parameters` alone ([`Leaf::declare`](crate::Leaf::declare)), so the
/// two never say different things. What it takes is a type, or a list of two where it takes either;
/// or, where it takes one of a closed list, the list.
///
/// # Examples
///
/// ```
/// use munus_wire::Argument;
///
/// let line = r#"{"name":"clock","description":"What the server takes its time from.","required":false,"enum":["system","held"],"default":"system"}"#;
/// let clock: Argument = serde_json::from_str(line)?;
/// assert_eq!((clock.name(), clock.required()), ("clock", false));
/// assert_eq!(clock.description(), "What the server takes its time from.");
/// assert_eq!(clock.members().len(), 2);
/// assert!(clock.types().is_empty());
/// assert_eq!(clock.default().and_then(|value| value.as_str()), Some("system"));
/// assert_eq!(serde_json::to_string(&clock)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Argument {
    /// The argument's name: its key in `args`, as `parameters` names it. The template shows how a line writes it.
    name: Text,
    /// What the argument means, word for word as `parameters` describes it.
    description: Text,
    /// Whether a call must give the argument.
    required: bool,
    /// The argument's type, or a list of two where it takes either. Absent where `enum` lists what it takes.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Types")]
    types: Option<Types>,
    /// The closed list of what the argument takes. Absent where it has a `type`.
    #[serde(rename = "enum", default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<Text>")]
    members: Option<Vec<Text>>,
    /// The default that the argument's `parameters` declare; for some arguments a variable, a file of settings or the profile may give another. Absent where they declare none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Value")]
    default: Option<Value>,
}

/// How an argument's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Argument")]
struct ArgumentFields {
    /// The argument's name.
    name: Text,
    /// What it means.
    description: Text,
    /// Whether a call must give it.
    #[serde(deserialize_with = "expect::truth")]
    required: bool,
    /// Its type, where it has one, never `null`.
    #[serde(rename = "type", default, deserialize_with = "expect::present")]
    types: Option<Types>,
    /// The closed list it takes one of, where it has one, never `null`.
    #[serde(rename = "enum", default, deserialize_with = "listed")]
    members: Option<Vec<Text>>,
    /// Its default, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    default: Option<Value>,
}

expect::own_object!(
    Argument,
    fields ArgumentFields,
    "an argument of a leaf, which is a JSON object"
);

/// Reads a field that, when it is present, holds a list of texts and is never `null`.
fn listed<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<Text>>, D::Error> {
    expect::list(deserializer).map(Some)
}

/// A type of argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ArgumentType {
    /// A text.
    String,
    /// A whole number.
    Integer,
    /// A flag, which takes no value on a line.
    Boolean,
    /// A list of texts.
    Array,
}

crate::open::read_open!(ArgumentType);

impl ArgumentType {
    /// Returns the type's name, as `parameters` declares it.
    const fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Array => "array",
        }
    }
}

/// The type of an argument, or those it takes either of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum Types {
    /// The one type it takes.
    One(Open<ArgumentType>),
    /// The types it takes either of.
    Either(Vec<Open<ArgumentType>>),
}

impl JsonSchema for Types {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("ArgumentTypes")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let one = generator.subschema_for::<Open<ArgumentType>>();
        json_schema!({ "anyOf": [one, { "type": "array", "items": one }] })
    }
}

impl<'de> Deserialize<'de> for Types {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(ReadTypes, &[Kind::Text, Kind::List]))
    }
}

/// Reads a type, or a list of types.
struct ReadTypes;

impl<'de> Visitor<'de> for ReadTypes {
    type Value = Types;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a type or a list of types")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Types, E> {
        crate::open::read(serde::de::value::StrDeserializer::new(text)).map(Types::One)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, access: A) -> Result<Types, A::Error> {
        Vec::deserialize(SeqAccessDeserializer::new(access))
            .map(Types::Either)
            .map_err(A::Error::custom)
    }
}

impl Argument {
    /// Returns each argument that `parameters`, the JSON Schema of a leaf's parameters, declares,
    /// in their order: a closed list where it declares one, and otherwise its type, or that of
    /// each form it may take.
    ///
    /// # Errors
    ///
    /// [`Error::NotDescribed`] when a parameter has no text as its `description`, and
    /// [`Error::EmptyText`] when that, or its name, holds no character.
    pub(super) fn declared(parameters: &Map<String, Value>) -> Result<Vec<Self>, Error> {
        let required = |name: &str| {
            (parameters.get("required").and_then(Value::as_array))
                .is_some_and(|required| required.iter().any(|asked| asked == name))
        };
        let properties = parameters.get("properties").and_then(Value::as_object);
        (properties.into_iter().flatten())
            .map(|(name, schema)| {
                let described = schema.get("description").and_then(Value::as_str);
                let members: Option<Vec<Text>> = read(schema.get("enum"));
                Ok(Self {
                    name: Text::new(name)?,
                    description: Text::new(described.ok_or(Error::NotDescribed)?)?,
                    required: required(name),
                    types: members.is_none().then(|| types(schema)).flatten(),
                    members,
                    default: schema.get("default").cloned(),
                })
            })
            .collect()
    }

    /// Returns the argument's name: its key in `args`, as the leaf's `parameters` name it.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns what the argument means, word for word as the leaf's `parameters` describe it.
    #[must_use]
    pub fn description(&self) -> &str {
        self.description.as_str()
    }

    /// Returns whether a call must give the argument.
    #[must_use]
    pub const fn required(&self) -> bool {
        self.required
    }

    /// Returns the name of the argument's type, or of each it takes either of; none where it takes
    /// one of a closed list. One this version does not know is given as it came.
    ///
    /// # Examples
    ///
    /// ```
    /// let line = r#"{"name":"to","description":"Who the message is to.","required":false,"type":["string","array"]}"#;
    /// let to: munus_wire::Argument = serde_json::from_str(line)?;
    /// assert_eq!(to.types(), ["string", "array"]);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn types(&self) -> Vec<&str> {
        let types = match &self.types {
            None => &[],
            Some(Types::One(one)) => std::slice::from_ref(one),
            Some(Types::Either(either)) => either.as_slice(),
        };
        (types.iter())
            .map(|one| match one {
                Open::Known(one) => one.name(),
                Open::Unknown(later) => later.as_str(),
            })
            .collect()
    }

    /// Returns the closed list of what the argument takes; none where it takes any value of its
    /// type.
    #[must_use]
    pub fn members(&self) -> &[Text] {
        self.members.as_deref().unwrap_or_default()
    }

    /// Returns what the argument is where a call does not give it, where it has a default.
    #[must_use]
    pub const fn default(&self) -> Option<&Value> {
        self.default.as_ref()
    }
}

/// Returns `declared` read as a `T`, where it is one.
fn read<T: serde::de::DeserializeOwned>(declared: Option<&Value>) -> Option<T> {
    declared.and_then(|declared| T::deserialize(declared).ok())
}

/// Returns the type that `schema` declares, or that of each form its `anyOf` lists.
fn types(schema: &Value) -> Option<Types> {
    read(schema.get("type")).or_else(|| {
        let forms = schema.get("anyOf")?.as_array()?;
        let each: Option<Vec<_>> = forms.iter().map(|form| read(form.get("type"))).collect();
        each.map(Types::Either)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::Argument;
    use crate::Error;

    /// Returns the arguments that `properties` declare, `asked` of them required, as JSON, or why
    /// they declare none.
    fn declared(properties: Value, asked: &[&str]) -> Result<Value, Error> {
        let mut parameters = Map::new();
        parameters.insert("properties".to_owned(), properties);
        parameters.insert("required".to_owned(), json!(asked));
        Argument::declared(&parameters).map(|made| json!(made))
    }

    /// Each argument is made from what the parameters declare of it, and says what it takes in one
    /// way.
    ///
    /// Scenario: parameters that declare a required text; a whole number with a default; a flag; a
    /// list; one of a closed list, of a type and with a default; a text or a list; and one that
    /// declares neither a type nor a list; each with a description.
    ///
    /// Expected behavior:
    /// - the arguments, in the parameters' order, are asserted whole: each holds its name, its
    ///   description, whether it is required, and its `type` or its `enum`, never both, with its
    ///   `default` where it has one;
    /// - the text or list has a list of the two types;
    /// - the last holds its name, its description and whether it is required alone.
    #[test]
    fn each_argument_is_made_from_what_the_parameters_declare() {
        let made = declared(
            json!({
                "text": { "description": "What it says.", "type": "string", "minLength": 1 },
                "port": { "description": "The port.", "type": "integer", "default": 7117 },
                "plan": { "description": "Plans it.", "type": "boolean" },
                "eligible": { "description": "Who may.", "type": "array", "items": { "type": "string" } },
                "clock": { "description": "Its time.", "type": "string", "enum": ["system", "held"], "default": "system" },
                "to": { "description": "Who to.", "anyOf": [{ "type": "string" }, { "type": "array" }] },
                "odd": { "description": "Declares nothing of what it takes." }
            }),
            &["text"],
        )
        .unwrap();

        assert_eq!(
            made,
            json!([
                { "name": "text", "description": "What it says.", "required": true, "type": "string" },
                { "name": "port", "description": "The port.", "required": false, "type": "integer", "default": 7117 },
                { "name": "plan", "description": "Plans it.", "required": false, "type": "boolean" },
                { "name": "eligible", "description": "Who may.", "required": false, "type": "array" },
                {
                    "name": "clock",
                    "description": "Its time.",
                    "required": false,
                    "enum": ["system", "held"],
                    "default": "system"
                },
                { "name": "to", "description": "Who to.", "required": false, "type": ["string", "array"] },
                { "name": "odd", "description": "Declares nothing of what it takes.", "required": false }
            ])
        );
        assert_eq!(Argument::declared(&Map::new()), Ok(Vec::new()));
    }

    /// A parameter that says nothing of itself makes no argument, and is said.
    ///
    /// Scenario: parameters of one text, `name`: with no description, with a number for one, and
    /// with an empty one; and of a text with no name.
    ///
    /// Expected behavior:
    /// - the first two are refused `NotDescribed`, and the other two `EmptyText`.
    #[test]
    fn a_parameter_with_no_description_makes_no_argument() {
        let refused = |properties: Value| declared(properties, &[]).unwrap_err();
        let none = refused(json!({ "name": { "type": "string" } }));
        let number = refused(json!({ "name": { "description": 7, "type": "string" } }));
        let empty = refused(json!({ "name": { "description": "", "type": "string" } }));
        let unnamed = refused(json!({ "": { "description": "A name.", "type": "string" } }));

        assert_eq!([none, number], [Error::NotDescribed; 2]);
        assert_eq!([empty, unnamed], [Error::EmptyText; 2]);
    }

    /// A type that a later version adds is kept as it came, alone or in a list.
    ///
    /// Scenario: an argument of the type `number`, which this version does not name, and one of a
    /// text or a `number`.
    ///
    /// Expected behavior:
    /// - each is read, gives its types' names, and is written back byte for byte.
    #[test]
    fn a_later_type_is_kept_as_it_came() {
        for (line, types) in [
            (
                r#"{"name":"share","description":"How much.","required":true,"type":"number"}"#,
                vec!["number"],
            ),
            (
                r#"{"name":"share","description":"How much.","required":true,"type":["string","number"]}"#,
                vec!["string", "number"],
            ),
        ] {
            let read: Argument = serde_json::from_str(line).unwrap();
            assert_eq!(read.types(), types);
            assert_eq!(serde_json::to_string(&read).unwrap(), line);
        }
    }
}
