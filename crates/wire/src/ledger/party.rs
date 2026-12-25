// SPDX-License-Identifier: Apache-2.0
//! Who made an act or a read: what it is made as, the capacity it was made in, and an entry's author.

// jscpd:ignore-start: a sum read as an object of one key needs the imports that `Description` needs
use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::expect::{self, Kind, Plain};
// jscpd:ignore-end
use crate::{Name, Text, Unknown};

/// The two forms of what an act or a read is made as, as a reader names them when it refuses another.
pub(crate) const FORMS: &str = r#"`{"seat":"<role>/<key>"}` or `"owner"`"#;

/// What a reader says of an object that is not the one key `seat`: the two forms, as [`FORMS`] writes them.
const ONE_KEY: &str = r#"what it is made as is `{"seat":"<role>/<key>"}` or `"owner"`, and a seat is an object of the one key `seat`"#;

/// What an act or a read is made as (§2, §8.3): an agent's seat that its principal attends, or no seat, for the scope's owner (§1.1).
///
/// On the wire it is the act's or the read's `as`: an object of one key, `seat`, whose
/// value is the seat, or the text `owner`. The choice is closed on the wire as
/// it is in code: a reader refuses any other form, and names the two, so that
/// nothing is read as the owner's that did not say so. The plane is never what
/// an act is made as.
///
/// # Examples
///
/// ```
/// use munus_wire::{MadeAs, Text};
///
/// let made_as: MadeAs = serde_json::from_str(r#"{"seat":"agent/bo"}"#)?;
/// assert_eq!(made_as, MadeAs::Seat(Text::new("agent/bo")?));
/// assert_eq!(serde_json::to_string(&MadeAs::Owner)?, r#""owner""#);
/// assert!(serde_json::from_str::<MadeAs>(r#""plane""#).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MadeAs {
    /// An agent's seat that the act's principal attends (§2).
    Seat(Text),
    /// No seat: the scope's owner, named when the space is made (§1.1).
    Owner,
}

impl MadeAs {
    /// The key of a seat.
    pub const SEAT: &'static str = "seat";
    /// The text of the scope's owner.
    pub const OWNER: &'static str = "owner";
}

impl Serialize for MadeAs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Seat(seat) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry(Self::SEAT, seat)?;
                map.end()
            }
            Self::Owner => serializer.serialize_str(Self::OWNER),
        }
    }
}

impl<'de> Deserialize<'de> for MadeAs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(MadeAsForms, &[Kind::Text, Kind::Object]))
    }
}

/// Reads what an act or a read is made as: the text `owner`, or an object of the one key `seat`; and refuses any other form.
struct MadeAsForms;

impl<'de> Visitor<'de> for MadeAsForms {
    type Value = MadeAs;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{self}")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<MadeAs, E> {
        if text == MadeAs::OWNER {
            Ok(MadeAs::Owner)
        } else {
            Err(expect::refuse(&self, &expect::quoted(text)))
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<MadeAs, A::Error> {
        crate::open::one_key(access, ONE_KEY, |key, access| {
            if key == MadeAs::SEAT {
                Ok(MadeAs::Seat(access.next_value()?))
            } else {
                let came = format!("an object of the key `{key}`");
                Err(expect::refuse(&Self, &came))
            }
        })
    }
}

/// Names what the reader expects: the two forms.
impl fmt::Display for MadeAsForms {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "what it is made as, {FORMS}")
    }
}

impl JsonSchema for MadeAs {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("MadeAs")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let seat = crate::open::described(
            generator.subschema_for::<Text>(),
            Some("An agent's seat that the principal attends, the seat it acts as (§2)."),
        );
        json_schema!({
            "description": "What an act or a read is made as: an object of one key, `seat`, whose value is an agent's seat that its principal attends, or the text `owner`, for the scope's owner; no other form.",
            "oneOf": [
                {
                    "type": "object",
                    "properties": { Self::SEAT: seat },
                    "required": [Self::SEAT],
                    "additionalProperties": false
                },
                {
                    "type": "string",
                    "const": Self::OWNER,
                    "description": "The holder of a scope's `owner` seat, acting with no seat (§1.1, §12)."
                }
            ]
        })
    }
}

/// What an act is made in beside the seat it is made as: another seat that seat holds, or a grant made to it (§2).
///
/// On the wire it is an object of one key, `seat` or `grant`, whose value is
/// the seat or the grant. A later version may add a key: this one keeps a key
/// it does not know, as an [`Unknown<Capacity>`], with its value as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{Capacity, Text};
///
/// let capacity: Capacity = serde_json::from_str(r#"{"seat":"lock/r"}"#)?;
/// assert_eq!(capacity, Capacity::Seat(Text::new("lock/r")?));
/// assert_eq!(serde_json::to_string(&Capacity::Grant(Text::new("g1")?))?, r#"{"grant":"g1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Capacity {
    /// A seat that the seat acted as holds.
    Seat(Text),
    /// A grant made to the seat acted as.
    Grant(Text),
    /// A capacity that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Capacity {
    /// The key of a seat.
    pub const SEAT: &'static str = "seat";
    /// The key of a grant.
    pub const GRANT: &'static str = "grant";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[Self::SEAT, Self::GRANT];
}

impl Serialize for Capacity {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Self::Seat(seat) => map.serialize_entry(Self::SEAT, seat)?,
            Self::Grant(grant) => map.serialize_entry(Self::GRANT, grant)?,
            Self::Unknown(key, value) => map.serialize_entry(key, value)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Capacity {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(Capacities, &[Kind::Object]))
    }
}

/// Reads a capacity: an object of one key.
struct Capacities;

impl<'de> Visitor<'de> for Capacities {
    type Value = Capacity;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a capacity, which is a JSON object of one key")
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Capacity, A::Error> {
        let one = "a capacity holds one key, `seat` or `grant`";
        crate::open::one_key(access, one, |key, access| {
            Ok(match key.as_str() {
                Capacity::SEAT => Capacity::Seat(access.next_value()?),
                Capacity::GRANT => Capacity::Grant(access.next_value()?),
                _ => {
                    let name = Unknown::read(key).map_err(A::Error::custom)?;
                    Capacity::Unknown(name, access.next_value()?)
                }
            })
        })
    }
}

impl JsonSchema for Capacity {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Capacity")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let text = generator.subschema_for::<Text>();
        let text = |meaning| crate::open::described(text.clone(), Some(meaning));
        crate::open::keyed_schema(
            "What an act is made in beside the seat it is made as: an object of one key, `seat` or `grant`.",
            vec![
                (
                    Self::SEAT,
                    text("Another seat that the seat acted as holds, named as the seat (§2)."),
                ),
                (
                    Self::GRANT,
                    text(
                        "A grant made to the seat acted as: a power or a read grade passed on to it (§2, §10).",
                    ),
                ),
            ],
            Self::KEYS,
        )
    }
}

/// Who made an entry (§1.1, `author`): a principal at the agent's seat it acted as, with the capacity it named; the scope's owner, acting with no seat; or the plane, for a reaction of the plane.
///
/// On the wire a principal at a seat is an object of the one key `party`,
/// whose value holds the principal, the seat and the capacity; the owner an
/// object of the one key `owner`, whose value holds the principal; and the
/// plane the text `plane`. A later version may add another kind of author, as
/// an object of one key or as a text spelt as a [`Name`]: this one keeps it, as
/// an [`Unknown<Author>`], with the value under its key where it came as one.
///
/// # Examples
///
/// ```
/// use munus_wire::{Author, Text};
///
/// assert_eq!(serde_json::to_string(&Author::Plane)?, r#""plane""#);
/// let party: Author = serde_json::from_str(r#"{"party":{"principal":"bo","seat":"agent/bo"}}"#)?;
/// assert_eq!(party, Author::Party { principal: Text::new("bo")?, seat: Text::new("agent/bo")?, capacity: None });
/// let owner = Author::Owner { principal: Text::new("owner")? };
/// assert_eq!(serde_json::to_string(&owner)?, r#"{"owner":{"principal":"owner"}}"#);
/// assert!(serde_json::from_str::<Author>(r#"{"principal":"bo","seat":"agent/bo"}"#).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Author {
    /// The plane, for a reaction of the plane (§8.2).
    Plane,
    /// A principal, acting as an agent's seat (§2).
    Party {
        /// The principal, by its opaque name.
        principal: Text,
        /// The agent's seat it acted as.
        seat: Text,
        /// The capacity it named, where it named one.
        capacity: Option<Capacity>,
    },
    /// The scope's owner, a principal named when the space is made, acting with no seat (§1.1).
    Owner {
        /// The principal, by its opaque name.
        principal: Text,
    },
    /// A kind of author that this version does not know: its text, or its key with the value under it.
    Unknown(Unknown<Self>, Option<Value>),
}

impl Author {
    /// The text of the plane.
    pub const PLANE: &'static str = "plane";
    /// The key of a principal at a seat.
    pub const PARTY: &'static str = "party";
    /// The key of the scope's owner.
    pub const OWNER: &'static str = "owner";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[Self::PARTY, Self::OWNER];
}

/// A principal at a seat, as it travels under `party`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Party")]
struct Party {
    /// The principal, by its opaque name.
    principal: Text,
    /// The agent's seat it acted as.
    seat: Text,
    /// The capacity it named, where it named one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Capacity")]
    capacity: Option<Capacity>,
}

/// The scope's owner, as it travels under `owner`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Owner")]
struct Owner {
    /// The principal, by its opaque name.
    principal: Text,
}

impl Serialize for Author {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Plane => serializer.serialize_str(Self::PLANE),
            Self::Party {
                principal,
                seat,
                capacity,
            } => {
                let party = Party {
                    principal: principal.clone(),
                    seat: seat.clone(),
                    capacity: capacity.clone(),
                };
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry(Self::PARTY, &party)?;
                map.end()
            }
            Self::Owner { principal } => {
                let owner = Owner {
                    principal: principal.clone(),
                };
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry(Self::OWNER, &owner)?;
                map.end()
            }
            Self::Unknown(text, None) => text.serialize(serializer),
            Self::Unknown(key, Some(value)) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry(key, value)?;
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Author {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(Authors, &[Kind::Text, Kind::Object]))
    }
}

/// Reads an author: the text `plane`, the text of a kind this version does not know, or an object of one key.
struct Authors;

impl<'de> Visitor<'de> for Authors {
    type Value = Author;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an author, which is the text \"plane\" or a JSON object of one key")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Author, E> {
        if text == Author::PLANE {
            Ok(Author::Plane)
        } else {
            Unknown::read(text.to_owned())
                .map(|text| Author::Unknown(text, None))
                .map_err(E::custom)
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Author, A::Error> {
        let one = "an author holds one key, `party` or `owner`";
        crate::open::one_key(access, one, |key, access| {
            Ok(match key.as_str() {
                Author::PARTY => {
                    let party: Party = access.next_value()?;
                    Author::Party {
                        principal: party.principal,
                        seat: party.seat,
                        capacity: party.capacity,
                    }
                }
                Author::OWNER => Author::Owner {
                    principal: access.next_value::<Owner>()?.principal,
                },
                _ => {
                    let name = Unknown::read(key).map_err(A::Error::custom)?;
                    Author::Unknown(name, Some(access.next_value()?))
                }
            })
        })
    }
}

impl JsonSchema for Author {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Author")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let keyed = crate::open::keyed_schema(
            "A principal at a seat, under `party`, or the scope's owner, under `owner`: an object of one key.",
            vec![
                (Self::PARTY, generator.subschema_for::<Party>()),
                (Self::OWNER, generator.subschema_for::<Owner>()),
            ],
            Self::KEYS,
        );
        json_schema!({
            "description": "Who made an entry: the text `plane`; or an object of one key, `party`, a principal, the seat it acted as and the capacity it named, or `owner`, the scope's owner by its principal.",
            "anyOf": [
                {
                    "type": "string",
                    "const": Self::PLANE,
                    "description": "The plane, which is a party: its reactions enter admission as acts of the plane (§2)."
                },
                keyed,
                { "type": "string", "pattern": Name::PATTERN }
            ]
        })
    }
}
