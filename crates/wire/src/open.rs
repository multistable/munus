// SPDX-License-Identifier: Apache-2.0
//! A sum that is closed in code and open on the wire.

use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::de::{DeserializeOwned, Error as _, MapAccess};
use serde::{Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

use crate::Name;

/// A member of a closed sum, or the text of a member that this version does not know.
///
/// The closed sum is `T`. A client that talks to a newer version of the plane
/// can meet a member that was added after it was built. It keeps that
/// member's text, does not fail on it, and writes it back exactly as it came.
/// The text is spelt as a member's name is: lower-case letters, digits and
/// underscores, starting with a letter. A text that names a member of `T` is
/// always read as [`Open::Known`], and only a read for `T` makes an
/// [`Unknown<T>`], so two values that are written alike are equal. The sums
/// open on the wire this way are [`Reason`](crate::Reason), [`Effect`](crate::Effect) and the kernel's words'
/// [`ActName`](crate::ActName), [`ActOutcome`](crate::ActOutcome),
/// [`FactKind`](crate::FactKind), [`WakeDecision`](crate::WakeDecision),
/// [`FieldType`](crate::FieldType), [`Strength`](crate::Strength),
/// [`Position`](crate::Position), [`Ending`](crate::Ending),
/// [`Detail`](crate::Detail) and [`Item`](crate::Item).
///
/// # Examples
///
/// ```
/// use munus_wire::{Effect, Open};
///
/// let known: Open<Effect> = serde_json::from_str(r#""read""#)?;
/// assert_eq!(known, Open::Known(Effect::Read));
///
/// let unknown: Open<Effect> = serde_json::from_str(r#""a_later_effect""#)?;
/// let Open::Unknown(text) = &unknown else {
///     return Err("the effect is one this version does not know".into());
/// };
/// assert_eq!(text.as_str(), "a_later_effect");
/// assert_eq!(serde_json::to_string(&unknown)?, r#""a_later_effect""#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Open<T> {
    /// A member of the closed sum.
    Known(T),
    /// The text of a member that this version does not know, as it came.
    Unknown(Unknown<T>),
}

/// The text of a member of the sum `T` that this version does not know, which only a read for `T` makes.
///
/// It names no member of `T`, and it enters no other sum: one read as a
/// reason cannot be set as an effect, nor as what a description holds for a
/// thing it does not know.
///
/// # Examples
///
/// ```
/// use munus_wire::{Open, Reason};
///
/// let read: Open<Reason> = serde_json::from_str(r#""a_later_reason""#)?;
/// if let Open::Unknown(text) = read {
///     assert_eq!(text.as_str(), "a_later_reason");
/// }
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// An unknown reason is no effect:
///
/// ```compile_fail,E0308
/// use munus_wire::{Effect, Open, Reason};
///
/// let read: Open<Reason> = serde_json::from_str(r#""read""#)?;
/// if let Open::Unknown(text) = read {
///     let effect: Open<Effect> = Open::Unknown(text);
/// }
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// Nor is it the key of a description:
///
/// ```compile_fail,E0308
/// use munus_wire::{Description, Open, Reason};
///
/// let read: Open<Reason> = serde_json::from_str(r#""leaf""#)?;
/// if let Open::Unknown(text) = read {
///     let described = Description::Unknown(text, serde_json::json!(5));
/// }
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// A description is not read as an open sum, so only a description's read makes its key:
///
/// ```compile_fail,E0277
/// let read: munus_wire::Open<munus_wire::Description> = serde_json::from_str(r#""leaf""#)?;
/// # Ok::<(), serde_json::Error>(())
/// ```
pub struct Unknown<T> {
    /// The text, as it came.
    text: String,
    /// The sum it was read for.
    sum: PhantomData<fn() -> T>,
}

impl<T> Unknown<T> {
    /// Returns the text as it came.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Effect, Open};
    ///
    /// let read: Open<Effect> = serde_json::from_str(r#""observe""#)?;
    /// if let Open::Unknown(text) = &read {
    ///     assert_eq!(text.as_str(), "observe");
    /// }
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the text as an unknown member of `T`, or why it is not spelt as one.
    ///
    /// Its caller has found that the text names no member of `T`.
    pub(crate) fn read(text: String) -> Result<Self, String> {
        match Name::new(&text) {
            Ok(_) => Ok(Self {
                text,
                sum: PhantomData,
            }),
            Err(error) => Err(error.to_string()),
        }
    }
}

impl<T> Clone for Unknown<T> {
    fn clone(&self) -> Self {
        Self {
            text: self.text.clone(),
            sum: PhantomData,
        }
    }
}

impl<T> fmt::Debug for Unknown<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Unknown").field(&self.text).finish()
    }
}

impl<T> PartialEq for Unknown<T> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<T> Eq for Unknown<T> {}

impl<T> Hash for Unknown<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl<T> Serialize for Unknown<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<T: Serialize> Serialize for Open<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Known(member) => member.serialize(serializer),
            Self::Unknown(text) => text.serialize(serializer),
        }
    }
}

/// Reads a member of the open sum `T`, or the text of one that this version does not know.
pub(crate) fn read<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Open<T>, D::Error> {
    let text = crate::expect::string(deserializer, "a member's name")?;
    match T::deserialize(StrDeserializer::<ValueError>::new(&text)) {
        Ok(member) => Ok(Open::Known(member)),
        Err(_) => Unknown::read(text)
            .map(Open::Unknown)
            .map_err(D::Error::custom),
    }
}

impl<T: JsonSchema> JsonSchema for Open<T> {
    fn schema_name() -> Cow<'static, str> {
        Cow::Owned(format!("Open{}", T::schema_name()))
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Owned(format!("wire::Open<{}>", T::schema_id()))
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A member, or the text of a member that this version does not know.",
            "anyOf": [
                generator.subschema_for::<T>(),
                { "type": "string", "pattern": Name::PATTERN },
            ]
        })
    }
}

/// Reads a sum that travels as an object of one key, which names its member:
/// `read` gives the member for the key, and `one` says what the object holds
/// when it holds no key, or more than one.
pub(crate) fn one_key<'de, A, T>(
    mut access: A,
    one: &'static str,
    read: impl FnOnce(String, &mut A) -> Result<T, A::Error>,
) -> Result<T, A::Error>
where
    A: MapAccess<'de>,
{
    let Some(key) = access.next_key::<String>()? else {
        return Err(A::Error::custom(one));
    };
    let member = read(key, &mut access)?;
    if access.next_key::<String>()?.is_some() {
        return Err(A::Error::custom(one));
    }
    Ok(member)
}

/// Returns the schema of a sum that travels as an object of one key: one of
/// the `members`, each under its key, or an object of one key that names none
/// of `keys`, the member for the unknown.
pub(crate) fn keyed_schema(
    description: &str,
    members: Vec<(&str, Schema)>,
    keys: &[&str],
) -> Schema {
    let tagged: Vec<Value> = members
        .into_iter()
        .map(|(key, schema)| {
            json!({
                "type": "object",
                "properties": { key: schema },
                "required": [key],
                "additionalProperties": false
            })
        })
        .collect();
    json_schema!({
        "description": description,
        "anyOf": [
            { "oneOf": tagged },
            {
                "type": "object",
                "minProperties": 1,
                "maxProperties": 1,
                "propertyNames": { "pattern": Name::PATTERN, "not": { "enum": keys } }
            }
        ]
    })
}

/// Returns `schema` with `text` as its description, where there is one: what a key of an object
/// means at that key, beside the shape it carries.
pub(crate) fn described(mut schema: Schema, text: Option<&str>) -> Schema {
    if let Some(text) = text {
        schema.insert("description".to_owned(), Value::from(text));
    }
    schema
}

/// Writes, reads and describes a sum that travels as an object of one key,
/// which names its member: `$sum` holds a member for each key, one of its
/// constants, carrying a value of the type given, and `Unknown`, which keeps a
/// key that this version does not know with its value as it came. `$reader`
/// names the reader it makes, `$what` what the reader expects, `$one` what the
/// object holds, and `$description` the schema's first sentence. A member's
/// `$text`, where it has one, says what its key means, where the shape it
/// carries says nothing of its own.
macro_rules! keyed_sum {
    (
        $sum:ident, $reader:ident, $what:literal, $one:literal, $description:literal,
        [$($member:ident($carried:ty) = $key:ident $(: $text:literal)?),+ $(,)?]
    ) => {
        impl serde::Serialize for $sum {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeMap as _;
                let mut map = serializer.serialize_map(Some(1))?;
                match self {
                    $(Self::$member(value) => map.serialize_entry(Self::$key, value)?,)+
                    Self::Unknown(key, value) => map.serialize_entry(key, value)?,
                }
                map.end()
            }
        }

        impl<'de> serde::Deserialize<'de> for $sum {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let reader = crate::expect::Plain::new($reader, &[crate::expect::Kind::Object]);
                deserializer.deserialize_any(reader)
            }
        }

        #[doc = concat!("Reads ", $what, ".")]
        struct $reader;

        impl<'de> serde::de::Visitor<'de> for $reader {
            type Value = $sum;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str($what)
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, access: A) -> Result<$sum, A::Error> {
                crate::open::one_key(access, $one, |key, access| {
                    Ok(match key.as_str() {
                        $($sum::$key => $sum::$member(access.next_value()?),)+
                        _ => {
                            let name = crate::Unknown::read(key)
                                .map_err(<A::Error as serde::de::Error>::custom)?;
                            $sum::Unknown(name, access.next_value()?)
                        }
                    })
                })
            }
        }

        impl schemars::JsonSchema for $sum {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($sum))
            }

            fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                let members = vec![$((
                    $sum::$key,
                    crate::open::described(generator.subschema_for::<$carried>(), None $(.or(Some($text)))?),
                ),)+];
                crate::open::keyed_schema($description, members, &$sum::KEYS)
            }
        }
    };
}

pub(crate) use keyed_sum;

/// Reads each sum named as an open one: a member, or the text of one that this version does not know.
macro_rules! read_open {
    ($($sum:ty),+ $(,)?) => {
        $(impl<'de> serde::Deserialize<'de> for crate::Open<$sum> {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                crate::open::read(deserializer)
            }
        })+
    };
}

pub(crate) use read_open;
