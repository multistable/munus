// SPDX-License-Identifier: Apache-2.0
//! The body of a call, read strictly: into its route's shape by the wire's reader, which ignores a
//! field it does not know, and then held to the fields the shape's published schema names, so that
//! no part of a body is dropped unseen.
//!
//! The wire's reader comes first, so that a body that is not the shape is refused in its words. The
//! walk then compares each object of the body with the schema's: a key that is no field there is
//! refused by its name. It looks into nothing whose schema names no fields, as an act's `declared`
//! and `content`, and into no member that a later version added to a sum open on the wire, as an
//! act's capacity or a signal of a key this version does not know: the machine answers those.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{Deserialize as _, Deserializer, Visitor};
use serde::de::{DeserializeOwned, DeserializeSeed, Error as _, IgnoredAny, MapAccess, SeqAccess};
use serde_json::Value;
use wire::{Act, Advance, Read, Signal};

use crate::refused::Refused;

/// The fields of each shape a call's body is read into, taken from the published schemas once, as
/// the server is made.
#[derive(Debug)]
pub(crate) struct Known {
    /// An act's.
    act: Place,
    /// A signal's.
    signal: Place,
    /// A read's, which a wait sends too.
    read: Place,
    /// A move of the held clock's.
    advance: Place,
}

impl Known {
    /// Returns the fields the published schemas name; nothing where one is no schema this reads: a
    /// test holds that each of them is.
    pub(crate) fn published() -> Option<Self> {
        Some(Self {
            act: Place::published(wire::ACT_SCHEMA)?,
            signal: Place::published(wire::SIGNAL_SCHEMA)?,
            read: Place::published(wire::READ_SCHEMA)?,
            advance: Place::published(wire::ADVANCE_SCHEMA)?,
        })
    }

    /// Returns the act that `body` is.
    ///
    /// # Errors
    ///
    /// As [`shaped`].
    pub(crate) fn act(&self, body: &[u8]) -> Result<Act, Refused> {
        shaped(body, &self.act)
    }

    /// Returns the signal that `body` is.
    ///
    /// # Errors
    ///
    /// As [`shaped`].
    pub(crate) fn signal(&self, body: &[u8]) -> Result<Signal, Refused> {
        shaped(body, &self.signal)
    }

    /// Returns the read that `body` is.
    ///
    /// # Errors
    ///
    /// As [`shaped`].
    pub(crate) fn read(&self, body: &[u8]) -> Result<Read, Refused> {
        shaped(body, &self.read)
    }

    /// Returns the move of the held clock that `body` is.
    ///
    /// # Errors
    ///
    /// As [`shaped`].
    pub(crate) fn advance(&self, body: &[u8]) -> Result<Advance, Refused> {
        shaped(body, &self.advance)
    }
}

/// Returns `body` as the wire's reader reads it into a shape, every field of it one of `place`'s.
///
/// # Errors
///
/// `malformed`, with what the reader said, where the body is not JSON or not the shape; and naming
/// the field, where it holds one that the shape does not have.
fn shaped<T: DeserializeOwned>(body: &[u8], place: &Place) -> Result<T, Refused> {
    let malformed = |said: serde_json::Error| Refused::Malformed(said.to_string());
    let shape = serde_json::from_slice(body).map_err(malformed)?;
    let mut again = serde_json::Deserializer::from_slice(body);
    place.deserialize(&mut again).map_err(malformed)?;
    Ok(shape)
}

/// What may stand at one place of a body, as its shape's schema says.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    /// Anything: a text, a number, or a value whose fields are its author's own.
    Free,
    /// An object, each of whose keys is one of these fields, with what may stand at each.
    Fields(BTreeMap<String, Self>),
    /// An object of one key that names a member of a sum open on the wire: one of these, or one
    /// that a later version added, whose value is free.
    Member(BTreeMap<String, Self>),
    /// A list, with what may stand at each of its items.
    List(Box<Self>),
}

impl Place {
    /// Returns what may stand where a shape does whose published schema is `text`; nothing where
    /// it is no schema this reads.
    fn published(text: &str) -> Option<Self> {
        let schema: Value = serde_json::from_str(text).ok()?;
        Self::of(&schema, &schema)
    }

    /// Returns what may stand where `schema`, a part of the schema `whole`, does; nothing where it
    /// refers to a part that `whole` does not hold.
    ///
    /// A choice between forms is an object of the fields of all its forms, as no two of the wire's
    /// name one field; and a member of an open sum where one of them bounds a key's name alone,
    /// which is how the wire publishes the form for a member it does not know.
    fn of(schema: &Value, whole: &Value) -> Option<Self> {
        if let Some(part) = schema.get("$ref").and_then(Value::as_str) {
            return Self::of(whole.pointer(part.strip_prefix('#')?)?, whole);
        }
        if let Some(fields) = schema.get("properties").and_then(Value::as_object) {
            let fields = fields
                .iter()
                .map(|(field, schema)| Some((field.clone(), Self::of(schema, whole)?)));
            return fields.collect::<Option<_>>().map(Self::Fields);
        }
        if schema.get("propertyNames").is_some() {
            return Some(Self::Member(BTreeMap::new()));
        }
        if let Some(items) = schema.get("items") {
            return Some(Self::List(Box::new(Self::of(items, whole)?)));
        }
        let forms = ["oneOf", "anyOf"]
            .into_iter()
            .filter_map(|choice| schema.get(choice)?.as_array())
            .flatten();
        let (mut every, mut open) = (BTreeMap::new(), false);
        for form in forms {
            match Self::of(form, whole)? {
                Self::Fields(fields) => every.extend(fields),
                Self::Member(members) => {
                    every.extend(members);
                    open = true;
                }
                Self::Free | Self::List(_) => {}
            }
        }
        Some(match (open, every.is_empty()) {
            (true, _) => Self::Member(every),
            (false, true) => Self::Free,
            (false, false) => Self::Fields(every),
        })
    }
}

/// Reads what stands at a place of a body the wire's reader took, keeping none of it, and refuses
/// the first field that the place does not have.
impl<'de> DeserializeSeed<'de> for &Place {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        match self {
            Place::Free => IgnoredAny::deserialize(deserializer).map(|_| ()),
            Place::Fields(_) | Place::Member(_) | Place::List(_) => {
                deserializer.deserialize_any(self)
            }
        }
    }
}

impl<'de> Visitor<'de> for &Place {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a value of the route's shape")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<(), A::Error> {
        while let Some(key) = object.next_key::<String>()? {
            let place = match self {
                Place::Fields(fields) => fields
                    .get(&key)
                    .ok_or_else(|| A::Error::custom(format!("unknown field `{key}`")))?,
                Place::Member(members) => members.get(&key).unwrap_or(&Place::Free),
                Place::Free | Place::List(_) => &Place::Free,
            };
            object.next_value_seed(place)?;
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<(), A::Error> {
        let place = match self {
            Place::List(item) => item,
            Place::Free | Place::Fields(_) | Place::Member(_) => &Place::Free,
        };
        while list.next_element_seed(place)?.is_some() {}
        Ok(())
    }

    /// Takes a text where a form of a choice is one, as `"owner"` is of what an act is made as.
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{Known, Place};

    /// Every published schema of a body is one that its fields are read from.
    ///
    /// Scenario: the schemas of an act, a signal, a read and a move of the clock, as the wire
    /// publishes them.
    ///
    /// Expected behavior:
    /// - the fields of all four are read;
    /// - an act's `declared` is a list of anything, and its `content` is anything.
    #[test]
    fn every_published_schema_of_a_body_is_read() {
        let known = Known::published().unwrap();

        let Place::Fields(act) = known.act else {
            panic!("an act is an object of its fields");
        };
        assert_eq!(act["declared"], Place::List(Box::new(Place::Free)));
        assert_eq!(act["content"], Place::Free);
    }

    /// A choice is open where one of its forms is any one key, and is else held to the fields of
    /// its forms; a schema that refers to nothing is not read.
    ///
    /// Scenario: a choice between an object of `seat` and the text `owner`; the same with an
    /// object of any one key beside them; one between a part named by reference and `null`; and a
    /// reference to a part that is not there.
    ///
    /// Expected behavior:
    /// - the first is an object of the field `seat`, and the second the member `seat` of an open
    ///   sum;
    /// - the third is an object of the part's field;
    /// - the last is no schema this reads.
    #[test]
    fn a_choice_is_open_only_where_a_form_of_it_is_any_one_key() {
        let seat = json!({ "properties": { "seat": { "type": "string" } } });
        let owner = json!({ "type": "string", "const": "owner" });
        let any = json!({ "propertyNames": { "pattern": "^[a-z]+$" } });
        let of = |schema| Place::of(&schema, &schema);
        let one = |field: &str| BTreeMap::from([(field.to_owned(), Place::Free)]);

        let closed = of(json!({ "oneOf": [seat, owner] }));
        let open = of(json!({ "anyOf": [{ "oneOf": [seat, owner] }, any] }));
        let part = of(
            json!({ "anyOf": [{ "$ref": "#/$defs/Seat" }, { "type": "null" }], "$defs": { "Seat": seat } }),
        );
        let nothing = of(json!({ "$ref": "#/$defs/Seat" }));

        assert_eq!(closed, Some(Place::Fields(one("seat"))));
        assert_eq!(open, Some(Place::Member(one("seat"))));
        assert_eq!(part, Some(Place::Fields(one("seat"))));
        assert_eq!(nothing, None);
    }
}
