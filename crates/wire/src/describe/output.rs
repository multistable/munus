// SPDX-License-Identifier: Apache-2.0
//! A name that an output holds, as `describe output <name>` gives it: each place it stands, as a
//! key or as a member of a closed list, in the output's schema, a leaf's result or a reason's
//! details, with what it means there.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Open, Path, Reason, Text, Unknown, expect};

/// A name that an output holds, as `describe output <name>` gives it: the name, and each place it
/// stands, in the order of the output's schema, then the leaves' results in the tree's order, then
/// the registry's details.
///
/// # Examples
///
/// ```
/// use munus_wire::{OutputEntry, OutputPlace, Placed, Text};
///
/// let at = Placed::new(Text::new("How it ended.")?).at(Text::new("/$defs/Ended/properties/ending")?);
/// let entry = OutputEntry::new(Text::new("ending")?, vec![OutputPlace::Key(at)]);
/// assert_eq!(
///     serde_json::to_string(&entry)?,
///     r#"{"name":"ending","places":[{"key":{"at":"/$defs/Ended/properties/ending","meaning":"How it ended."}}]}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct OutputEntry {
    /// The name, as the output holds it.
    name: Text,
    /// Each place the name stands, as a key or as a member of a closed list, with what it means there.
    places: Vec<OutputPlace>,
}

/// How an output's entry's fields are read.
#[derive(Deserialize)]
#[serde(remote = "OutputEntry")]
struct OutputEntryFields {
    /// The name.
    name: Text,
    /// Each place it stands.
    places: Vec<OutputPlace>,
}

expect::own_object!(
    OutputEntry,
    fields OutputEntryFields,
    "a name's entry, which is a JSON object"
);

impl OutputEntry {
    /// Returns the entry of `name`, standing at each of `places`.
    #[must_use]
    pub const fn new(name: Text, places: Vec<OutputPlace>) -> Self {
        Self { name, places }
    }

    /// Returns the name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns each place the name stands.
    #[must_use]
    pub fn places(&self) -> &[OutputPlace] {
        &self.places
    }
}

/// What a name is at one place: a key of an object, or a member of a closed list.
///
/// On the wire it is an object of one key, `key` or `member`, whose value is the place. A later
/// version may add a key: this one keeps a key it does not know, as an [`Unknown<OutputPlace>`], with
/// its value as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{OutputPlace, Placed, Text};
///
/// let place: OutputPlace = serde_json::from_str(r#"{"member":{"leaves":["read"],"at":"/$defs/Detail/oneOf/4","meaning":"A task refused with the reason `failed` (§4.5)."}}"#)?;
/// let OutputPlace::Member(placed) = &place else {
///     return Err("the place is a member".into());
/// };
/// assert_eq!(placed.leaves()[0].as_str(), "read");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputPlace {
    /// A key of an object.
    Key(Placed),
    /// A member of a closed list.
    Member(Placed),
    /// A place that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl OutputPlace {
    /// The key of a place where the name is a key.
    pub const KEY: &'static str = "key";
    /// The key of a place where the name is a member.
    pub const MEMBER: &'static str = "member";
    /// Every key that this version knows.
    pub const KEYS: &'static [&'static str] = &[Self::KEY, Self::MEMBER];

    /// Returns the place this version knows, or none for one it does not.
    #[must_use]
    pub const fn placed(&self) -> Option<&Placed> {
        match self {
            Self::Key(placed) | Self::Member(placed) => Some(placed),
            Self::Unknown(..) => None,
        }
    }
}

crate::open::keyed_sum!(
    OutputPlace,
    OutputPlaces,
    "a place, which is a JSON object of one key",
    "a place holds one key, `key` or `member`",
    "What a name is at one place: an object of one key, `key` or `member`, whose value is the place.",
    [
        Key(Placed) = KEY: "The name is a key of an object there.",
        Member(Placed) = MEMBER: "The name is a member of a closed list there.",
    ]
);

/// One place a name stands: the leaves whose results hold it, or the reason whose details carry
/// it; where in the schema it stands; and what it means there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Placed {
    /// The leaves whose results hold the place, by their paths, in the tree's order. Absent where it is the output's own or a reason's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leaves: Vec<Path>,
    /// The reason whose `details` or `also` carry the name as a key. Absent elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Reason>")]
    reason: Option<Open<Reason>>,
    /// Where it stands: a JSON Pointer (RFC 6901) into the output's schema, or into the result of each leaf it lists. Absent for a reason's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    at: Option<Text>,
    /// What the name means there, as the schema says it.
    meaning: Text,
}

/// How a place's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Placed")]
struct PlacedFields {
    /// The leaves, never empty where given.
    #[serde(default)]
    leaves: Vec<Path>,
    /// The reason, never `null`.
    #[serde(default, deserialize_with = "expect::present")]
    reason: Option<Open<Reason>>,
    /// The pointer, never `null`.
    #[serde(default, deserialize_with = "expect::present")]
    at: Option<Text>,
    /// What it means.
    meaning: Text,
}

expect::own_object!(Placed, fields PlacedFields, "where a name stands, which is a JSON object");

impl Placed {
    /// Returns the place that means `meaning`, of no leaf and no reason, at no pointer.
    #[must_use]
    pub const fn new(meaning: Text) -> Self {
        Self {
            leaves: Vec::new(),
            reason: None,
            at: None,
            meaning,
        }
    }

    /// Returns the place held by the results of `leaves`.
    #[must_use]
    pub fn of(self, leaves: Vec<Path>) -> Self {
        Self { leaves, ..self }
    }

    /// Returns the place as a key of `reason`'s details.
    #[must_use]
    pub fn carried_by(self, reason: Open<Reason>) -> Self {
        Self {
            reason: Some(reason),
            ..self
        }
    }

    /// Returns the place at the pointer `at`.
    #[must_use]
    pub fn at(self, at: Text) -> Self {
        Self {
            at: Some(at),
            ..self
        }
    }

    /// Returns the leaves whose results hold the place.
    #[must_use]
    pub fn leaves(&self) -> &[Path] {
        &self.leaves
    }

    /// Returns the reason whose details carry the name, where it is one's.
    #[must_use]
    pub const fn reason(&self) -> Option<&Open<Reason>> {
        self.reason.as_ref()
    }

    /// Returns the pointer, where it has one.
    #[must_use]
    pub const fn pointer(&self) -> Option<&Text> {
        self.at.as_ref()
    }

    /// Returns what the name means there.
    #[must_use]
    pub fn meaning(&self) -> &str {
        self.meaning.as_str()
    }
}
